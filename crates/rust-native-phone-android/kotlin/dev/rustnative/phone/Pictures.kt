package dev.rustnative.phone

import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.os.Handler
import android.os.Looper
import android.util.LruCache
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import java.util.concurrent.Executors
import java.util.concurrent.Future
import kotlin.math.roundToInt

/**
 * Pictures from the web and from files. They load in the background, shrink to the size they
 * are shown at and stay in memory for the next time. Everything but the loading happens on the
 * main thread.
 */
internal object Pictures {
    private const val TIMEOUT = 30_000
    private const val AT_ONCE = 6
    private val MAIN = Handler(Looper.getMainLooper())
    private val LOADERS = Executors.newFixedThreadPool(AT_ONCE)
    private val LOADING = mutableMapOf<String, Loading>()
    private val KEPT = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 8).toInt()) {
        override fun sizeOf(name: String, picture: Bitmap): Int = picture.allocationByteCount
    }

    /** A picture on its way, and the elements that wait for it. */
    private class Loading {
        val waiting = mutableListOf<ImageElement>()
        lateinit var work: Future<*>
    }

    /** The space a picture gets, in pixels. A side the app didn't set is negative. */
    class Frame(
        private val width: Int,
        private val height: Int,
        private val screen: Int,
        private val cover: Boolean,
    ) {
        /** How much smaller a picture can get without looking worse. Never more than 1. */
        fun shrinks(across: Double, down: Double): Double {
            var factor = (if (width < 0) screen else width) / across
            if (height >= 0) {
                factor = if (cover) maxOf(factor, height / down) else minOf(factor, height / down)
            }
            return factor.coerceAtMost(1.0)
        }

        override fun toString(): String = "${width}x$height " + if (cover) "cover" else "contain"
    }

    fun kept(name: String): Bitmap? = KEPT.get(name)

    fun load(name: String, origin: Origin, frame: Frame, element: ImageElement) {
        val same = LOADING[name]
        if (same != null) {
            same.waiting.add(element)
            return
        }
        val loading = Loading()
        loading.waiting.add(element)
        LOADING[name] = loading
        loading.work = LOADERS.submit {
            val picture = decode(origin, frame)
            MAIN.post { finish(name, loading, picture) }
        }
    }

    /** Stop waiting. A picture that nobody waits for doesn't start to load. */
    fun forget(name: String, element: ImageElement) {
        val loading = LOADING[name] ?: return
        if (loading.waiting.remove(element) && loading.waiting.isEmpty()) {
            loading.work.cancel(false)
            LOADING.remove(name)
        }
    }

    private fun finish(name: String, loading: Loading, picture: Bitmap?) {
        if (picture != null) KEPT.put(name, picture)
        LOADING.remove(name, loading)
        for (element in loading.waiting) element.receive(picture)
    }

    /** Something that can take a while to open. */
    fun interface Origin {
        fun open(): ImageDecoder.Source
    }

    private fun decode(origin: Origin, frame: Frame): Bitmap? = try {
        decode(origin.open(), frame)
    } catch (_: IOException) {
        null
    } catch (_: RuntimeException) {
        null
    }

    fun download(address: String): ImageDecoder.Source {
        val connection = URL(address).openConnection() as HttpURLConnection
        connection.connectTimeout = TIMEOUT
        connection.readTimeout = TIMEOUT
        val status = connection.responseCode
        if (status / 100 != 2) {
            connection.disconnect()
            throw IOException("the server answered with status $status")
        }
        return ImageDecoder.createSource(ByteBuffer.wrap(Host.read(connection.inputStream)))
    }

    /**
     * Decode a picture at the size it is shown at. A photo from a camera would otherwise take
     * around 50 MB.
     */
    fun decode(source: ImageDecoder.Source, frame: Frame): Bitmap =
        ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
            val across = info.size.width
            val down = info.size.height
            val factor = frame.shrinks(across.toDouble(), down.toDouble())
            decoder.setTargetSize(
                (across * factor).roundToInt().coerceAtLeast(1),
                (down * factor).roundToInt().coerceAtLeast(1),
            )
        }
}

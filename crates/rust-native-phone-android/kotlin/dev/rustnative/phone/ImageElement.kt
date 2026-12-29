package dev.rustnative.phone

import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.widget.ImageView
import com.google.android.material.R
import java.io.File
import java.io.IOException
import org.json.JSONObject

/** A picture from the app's assets, the web or a file. */
internal class ImageElement(host: Host, id: Int) : ControlElement(host, id, "fixed") {
    private val image = ImageView(host.context()).apply { adjustViewBounds = true }

    /** What the view shows or waits for. */
    private var wanted = ""
    private var original: Bitmap? = null
    private var blur = 0f

    override fun view(): ImageView = image

    override fun apply(props: JSONObject) {
        image.imageTintList = if (props.isNull("tint")) null else {
            ColorStateList.valueOf(Palette.color(image.context, props.getString("tint")))
        }
        val radius = props.getDouble("blur").toFloat() * image.resources.displayMetrics.density
        if (radius != blur) {
            blur = radius
            ImageBlur.apply(image, original, blur)
        }
        val cover = props.getString("fit") == "cover"
        image.scaleType = if (cover) ImageView.ScaleType.CENTER_CROP else ImageView.ScaleType.FIT_CENTER
        StackElement.clip(image, Palette.dp(host.context(), props.getDouble("radius")).toFloat())
        val screen = host.context().resources.displayMetrics.widthPixels
        val frame = Pictures.Frame(width, height, screen, cover)
        val source = props.getJSONObject("source")
        if (source.has("asset")) {
            val path = source.getString("asset")
            if (want("asset $path")) show(asset(path, frame))
            return
        }
        val isFile = source.has("file")
        val address = source.getString(if (isFile) "file" else "web")
        val file = if (isFile) File(address) else null
        val changed = file?.lastModified() ?: 0L
        val name = "$frame $changed $address"
        if (!want(name)) return

        val kept = Pictures.kept(name)
        show(kept)
        if (kept == null) {
            image.setBackgroundColor(Palette.attr(host.context(), R.attr.colorSurfaceContainerHighest))
            val origin = Pictures.Origin {
                if (file != null) ImageDecoder.createSource(file) else Pictures.download(address)
            }
            Pictures.load(name, origin, frame, this)
        }
    }

    /** Whether this is something new. */
    private fun want(name: String): Boolean {
        if (name == wanted) return false
        Pictures.forget(wanted, this)
        wanted = name
        return true
    }

    private fun show(picture: Bitmap?) {
        original = picture
        ImageBlur.apply(image, picture, blur)
        image.background = null
    }

    /** A null picture lets the next view update or scroll into sight try again. */
    fun receive(picture: Bitmap?) {
        if (picture == null) {
            wanted = ""
        } else {
            show(picture)
        }
    }

    override fun close() {
        Pictures.forget(wanted, this)
    }

    private fun asset(path: String, frame: Pictures.Frame): Bitmap? = try {
        Pictures.decode(ImageDecoder.createSource(host.context().assets, path), frame)
    } catch (_: IOException) {
        null
    }
}

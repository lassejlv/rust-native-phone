package dev.rustnative.phone

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaPlayer
import android.os.Handler
import android.os.Looper
import android.view.Surface
import android.view.TextureView
import android.widget.FrameLayout
import androidx.core.content.ContextCompat
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import java.io.FileInputStream
import org.json.JSONObject

internal class MediaElement(host: Host, id: Int, props: JSONObject) :
    Element(host, id), DefaultLifecycleObserver {
    private companion object {
        const val MEDIA = 140
        const val LOADING = 140
        const val PLAYING = 141
        const val PAUSED = 142
        const val COMPLETED = 143
        const val INVALID = 144
        const val FAILED = 145
        const val NO_FOCUS = 146
    }

    private val source = props.getJSONObject("source")
    private val video = if (props.getBoolean("video")) Video(host.context()) else null
    private val main = Handler(Looper.getMainLooper())
    private val activity = host.activity()
    private val audio = activity.getSystemService(AudioManager::class.java)
    private val attributes = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
        .setContentType(if (video != null) AudioAttributes.CONTENT_TYPE_MOVIE else AudioAttributes.CONTENT_TYPE_MUSIC)
        .build()
    private var focus: AudioFocusRequest? = null
    private var player: MediaPlayer? = null
    private var ready = false
    private var playing = false
    private var completed = false
    private var seek: Long? = null
    private var duration: Int? = null

    init {
        if (video != null) growth = "fill"
        activity.lifecycle.addObserver(this)
    }

    override fun view(): FrameLayout? = video
    override fun apply(props: JSONObject) {}
    override fun onPause(owner: LifecycleOwner) = control(1, 0)
    override fun onDestroy(owner: LifecycleOwner) = close()

    override fun close() {
        activity.lifecycle.removeObserver(this)
        release()
    }

    fun control(command: Int, millis: Long) = guarded {
        when (command) {
            0 -> {
                if (playing) return@guarded
                if (!activity.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
                    emit(PAUSED)
                    return@guarded
                }
                playing = true
                if (player == null) prepare() else if (ready) start() else emit(LOADING)
            }
            1 -> {
                if (!playing) return@guarded
                playing = false
                if (ready) player?.pause()
                abandon()
                emit(PAUSED)
            }
            2 -> {
                completed = false
                seek = millis
                if (ready) applySeek()
            }
        }
    }

    private fun prepare() {
        val next = MediaPlayer()
        player = next
        next.setAudioAttributes(attributes)
        video?.attach(next)
        val value = source.getString("value")
        when (source.getString("location")) {
            "Https" -> next.setDataSource(value)
            "File" -> FileInputStream(value).use { next.setDataSource(it.fd) }
            "Asset" -> activity.assets.openFd(value).use {
                next.setDataSource(it.fileDescriptor, it.startOffset, it.length)
            }
            else -> return fail(INVALID)
        }
        next.setOnPreparedListener { current ->
            if (player === current) guarded {
                ready = true
                duration = current.duration.takeIf { it > 0 }
                applySeek()
                if (playing) start() else emit(PAUSED)
            }
        }
        next.setOnVideoSizeChangedListener { current, w, h ->
            if (player === current) video?.size(w, h)
        }
        next.setOnSeekCompleteListener { current ->
            if (player === current && ready && !completed) guarded { report() }
        }
        next.setOnCompletionListener { current ->
            if (player === current && ready && !completed) guarded {
                completed = true
                playing = false
                abandon()
                emit(COMPLETED)
            }
        }
        next.setOnErrorListener { current, _, _ ->
            if (player === current) fail(FAILED)
            true
        }
        next.prepareAsync()
        emit(LOADING)
    }

    private fun applySeek() {
        val target = seek ?: return
        seek = null
        player?.seekTo(target.coerceAtMost(duration?.toLong() ?: Int.MAX_VALUE.toLong()), MediaPlayer.SEEK_CLOSEST)
    }

    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) control(1, 0)
        }
    }

    private fun start() {
        val current = player ?: return
        if (!activity.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) {
            playing = false
            return emit(PAUSED)
        }
        val manager = audio ?: return fail(NO_FOCUS)
        lateinit var request: AudioFocusRequest
        request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attributes).setWillPauseWhenDucked(true)
            .setOnAudioFocusChangeListener({ change ->
                if (change < 0 && focus === request) control(1, 0)
            }, main).build()
        if (manager.requestAudioFocus(request) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            return fail(NO_FOCUS)
        }
        focus = request
        ContextCompat.registerReceiver(
            activity, noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
        completed = false
        current.start()
        main.post(progress)
    }

    private val progress = object : Runnable {
        override fun run() {
            if (!playing || !ready) return
            main.postDelayed(this, 250)
            guarded { report() }
        }
    }

    private fun report() {
        emit(if (!playing) PAUSED else if (player?.isPlaying == true) PLAYING else LOADING)
    }

    private fun emit(state: Int) {
        if (ready && duration == null) duration = player?.duration?.takeIf { it > 0 }
        val position = if (ready) player?.currentPosition else null
        Native.input(id, MEDIA, state, (position ?: 0).coerceAtLeast(0).toDouble(), duration?.toString())
    }

    private fun abandon() {
        main.removeCallbacks(progress)
        val request = focus ?: return
        focus = null
        runCatching { activity.unregisterReceiver(noisy) }
        audio?.abandonAudioFocusRequest(request)
    }

    private fun release() {
        val old = player
        player = null
        playing = false
        ready = false
        completed = false
        seek = null
        duration = null
        abandon()
        old?.release()
    }

    private fun fail(code: Int) {
        release()
        emit(code)
    }

    private inline fun guarded(work: () -> Unit) {
        try {
            work()
        } catch (_: Exception) {
            fail(FAILED)
        }
    }

    private inner class Video(context: Context) : FrameLayout(context), TextureView.SurfaceTextureListener {
        private var surface: Surface? = null
        private val texture = TextureView(context)
        private var videoWidth = 0
        private var videoHeight = 0

        init {
            setBackgroundColor(Color.BLACK)
            texture.isOpaque = false
            texture.surfaceTextureListener = this
            addView(texture)
        }

        fun attach(current: MediaPlayer?) {
            current?.setSurface(surface)
        }

        fun size(w: Int, h: Int) {
            videoWidth = w
            videoHeight = h
            if (width == 0 || height == 0 || w == 0 || h == 0) return
            val scale = minOf(width.toFloat() / w, height.toFloat() / h)
            texture.setTransform(Matrix().apply {
                setScale(scale * w / width, scale * h / height, width / 2f, height / 2f)
            })
        }

        override fun onSurfaceTextureAvailable(texture: SurfaceTexture, w: Int, h: Int) {
            surface = Surface(texture)
            guarded { attach(player) }
            size(videoWidth, videoHeight)
        }

        override fun onSurfaceTextureSizeChanged(texture: SurfaceTexture, w: Int, h: Int) =
            size(videoWidth, videoHeight)

        override fun onSurfaceTextureUpdated(texture: SurfaceTexture) {}

        override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean {
            guarded { player?.setSurface(null) }
            surface?.release()
            surface = null
            return true
        }
    }
}

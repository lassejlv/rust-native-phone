package dev.rustnative.phone

import android.animation.ValueAnimator
import android.view.Choreographer
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewTreeObserver
import android.view.animation.DecelerateInterpolator
import android.widget.TextView
import kotlin.math.exp
import org.json.JSONObject

/** Rust samples all the tracks for one view in a single call per display frame. */
internal class MotionDriver(private val id: Int, private val view: View) :
    Choreographer.FrameCallback, View.OnAttachStateChangeListener, View.OnLayoutChangeListener,
    ViewTreeObserver.OnPreDrawListener {
    private val clock = Choreographer.getInstance()
    private val values = DoubleArray(8)
    private var scheduled = false
    private var waiting = false
    private var previous = 0L
    private var down = false
    private var pressTarget: View? = null
    private var transition: String? = null
    private var animateLayout = false
    private var drawnNumber: Int? = null

    init {
        view.addOnAttachStateChangeListener(this)
        view.addOnLayoutChangeListener(this)
    }

    fun apply(settings: JSONObject, target: View?) {
        transition = if (settings.isNull("transition")) null else settings.getString("transition")
        animateLayout = !settings.isNull("animation")
        drawnNumber = null
        val next = target?.takeIf {
            !settings.isNull("pressed") && it.isEnabled && (it.isClickable || it.isLongClickable)
        }
        if (pressTarget !== next) {
            pressTarget?.setOnTouchListener(null)
            down = false
            pressTarget = next
            next?.setOnTouchListener { pressed, event ->
                val held = when (event.actionMasked) {
                    MotionEvent.ACTION_DOWN -> true
                    MotionEvent.ACTION_MOVE -> down && event.x >= 0 && event.x < pressed.width &&
                        event.y >= 0 && event.y < pressed.height
                    else -> false
                }
                if (held != down) {
                    down = held
                    draw()
                }
                false
            }
        }
        draw()
    }

    override fun onLayoutChange(
        v: View, l: Int, t: Int, r: Int, b: Int, oldL: Int, oldT: Int, oldR: Int, oldB: Int,
    ) {
        if (!animateLayout || !v.isShown) return
        values[0] = (oldL + oldR) * 0.5
        values[1] = (oldT + oldB) * 0.5
        values[2] = (oldR - oldL).toDouble()
        values[3] = (oldB - oldT).toDouble()
        values[4] = (l + r) * 0.5
        values[5] = (t + b) * 0.5
        values[6] = (r - l).toDouble()
        values[7] = (b - t).toDouble()
        draw(layout = true)
    }

    override fun doFrame(frameTimeNanos: Long) {
        scheduled = false
        if (!view.isShown || view.windowVisibility != View.VISIBLE) {
            previous = 0L
            if (!waiting && view.isAttachedToWindow) {
                waiting = true
                view.viewTreeObserver.addOnPreDrawListener(this)
            }
            return
        }
        val elapsed = if (previous == 0L) 0.0 else (frameTimeNanos - previous) * 1e-9
        previous = frameTimeNanos
        draw(elapsed)
        if (!scheduled) previous = 0L
    }

    override fun onPreDraw(): Boolean {
        if (view.isShown && view.windowVisibility == View.VISIBLE) {
            view.viewTreeObserver.removeOnPreDrawListener(this)
            waiting = false
            draw()
        }
        return true
    }

    private fun draw(seconds: Double = 0.0, layout: Boolean = false) {
        val reduced = !ValueAnimator.areAnimatorsEnabled()
        val active = Native.motionFrame(id, seconds, down, reduced, layout, values)
        view.translationX = values[0].toFloat()
        view.translationY = values[1].toFloat()
        view.scaleX = values[2].toFloat()
        view.scaleY = values[3].toFloat()
        view.alpha = values[4].toFloat()
        if (view is TextView && !values[5].isNaN()) {
            val number = values[5].toInt()
            if (number != drawnNumber) {
                view.text = number.toString()
                drawnNumber = number
            }
        }
        if (active && !scheduled && !waiting && view.isAttachedToWindow) {
            scheduled = true
            clock.postFrameCallback(this)
        }
    }

    override fun onViewAttachedToWindow(v: View) = draw()

    override fun onViewDetachedFromWindow(v: View) {
        clock.removeFrameCallback(this)
        if (waiting) v.viewTreeObserver.removeOnPreDrawListener(this)
        waiting = false
        scheduled = false
        previous = 0L
        down = false
    }

    fun close(reset: Boolean = false) {
        onViewDetachedFromWindow(view)
        view.removeOnAttachStateChangeListener(this)
        view.removeOnLayoutChangeListener(this)
        pressTarget?.setOnTouchListener(null)
        if (reset) {
            view.alpha = 1f
            view.scaleX = 1f
            view.scaleY = 1f
            view.translationX = 0f
            view.translationY = 0f
        }
    }

    fun exit(): Boolean {
        val curve = transition ?: return false
        if (!view.isShown || !ValueAnimator.areAnimatorsEnabled()) return false
        val overlay = (view.rootView as? ViewGroup)?.overlay ?: return false
        close()
        view.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        overlay.add(view)
        val fade = view.animate().alpha(0f).withEndAction { overlay.remove(view) }
        if (curve == "spring") {
            fade.setDuration(400).setInterpolator { progress ->
                val t = 9.6f * progress
                1f - (1f + t) * exp(-t)
            }
        } else {
            fade.setDuration(200).setInterpolator(DecelerateInterpolator(1.5f))
        }
        fade.start()
        return true
    }
}

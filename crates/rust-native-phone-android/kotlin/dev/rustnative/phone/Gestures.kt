package dev.rustnative.phone

import android.view.GestureDetector
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.ViewConfiguration
import android.view.ViewGroup
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.hypot
import org.json.JSONObject

internal class Gestures(
    private val view: ViewGroup,
    private val id: Int,
    options: JSONObject,
) {
    val settings = options.toString()
    private val doubleTap = options.getBoolean("double_tap")
    private val swipe = options.getBoolean("swipe")
    private val rotate = options.getBoolean("rotation")
    private val slop = ViewConfiguration.get(view.context).scaledTouchSlop
    private var multi = false
    private var secondTap = false
    private var downX = 0f
    private var downY = 0f
    private var pinching = false
    private var firstSpan = 0.0
    private var factor = 1.0
    private var interrupted = false
    private var firstPointer = 0
    private var rotating = false
    private var previous = 0.0
    private var radians = 0.0

    private val taps = GestureDetector(view.context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onDown(e: MotionEvent) = true

        override fun onSingleTapUp(e: MotionEvent) = !doubleTap && click()

        override fun onSingleTapConfirmed(e: MotionEvent) = doubleTap && click()

        override fun onDoubleTapEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> secondTap = true
                MotionEvent.ACTION_UP -> if (secondTap && !multi) Native.send(id, DOUBLE_TAP)
            }
            return true
        }

        override fun onLongPress(e: MotionEvent) {
            secondTap = false
            if (!multi && view.isLongClickable) view.performLongClick()
        }

        override fun onFling(e1: MotionEvent?, e2: MotionEvent, velocityX: Float, velocityY: Float): Boolean {
            if (!swipe || e1 == null || multi) return false
            val dx = e2.x - e1.x
            val dy = e2.y - e1.y
            if (maxOf(abs(dx), abs(dy)) < 3 * slop) return false
            val direction = if (abs(dx) > abs(dy)) {
                if (dx < 0) 0.0 else 1.0
            } else {
                if (dy < 0) 2.0 else 3.0
            }
            Native.input(id, SWIPE, Native.INDEX, direction, null)
            return true
        }
    }).apply {
        if (!doubleTap) setOnDoubleTapListener(null)
    }

    private val scale = if (!options.getBoolean("pinch")) null else {
        ScaleGestureDetector(view.context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
            override fun onScaleBegin(detector: ScaleGestureDetector): Boolean {
                if (interrupted || firstSpan <= 0.0) return false
                if (pinching) return true
                pinching = true
                factor = detector.currentSpan / firstSpan
                Native.input(id, PINCH, BEGAN, factor, null)
                return true
            }

            override fun onScale(detector: ScaleGestureDetector): Boolean {
                factor = detector.currentSpan / firstSpan
                Native.input(id, PINCH, CHANGED, factor, null)
                return true
            }
        }).apply {
            isQuickScaleEnabled = false
            isStylusScaleEnabled = false
        }
    }

    private fun click(): Boolean = !multi && view.isClickable && view.performClick()

    fun touch(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                multi = false
                interrupted = false
                secondTap = false
                downX = event.x
                downY = event.y
                view.isPressed = view.isClickable || view.isLongClickable
            }
            MotionEvent.ACTION_POINTER_DOWN -> {
                multi = true
                secondTap = false
                view.isPressed = false
                if (event.pointerCount == 2 && (rotate || scale != null)) {
                    view.requestDisallowInterceptTouchEvent(true)
                    firstPointer = event.getPointerId(0)
                    firstSpan = hypot(event.x - event.getX(1), event.y - event.getY(1)).toDouble()
                    radians = 0.0
                    previous = angle(event)
                } else if (event.pointerCount > 2) {
                    interrupted = true
                    finish(CANCELLED)
                }
            }
            MotionEvent.ACTION_MOVE -> {
                if (hypot(event.x - downX, event.y - downY) > slop) {
                    view.isPressed = false
                    secondTap = false
                }
                if (rotate && !interrupted && event.pointerCount == 2) turn(event)
            }
            MotionEvent.ACTION_POINTER_UP -> finish(ENDED)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                view.isPressed = false
                finish(if (event.actionMasked == MotionEvent.ACTION_UP) ENDED else CANCELLED)
            }
        }
        taps.onTouchEvent(event)
        scale?.onTouchEvent(event)
        return true
    }

    private fun angle(event: MotionEvent): Double {
        val a = if (event.getPointerId(0) == firstPointer) 0 else 1
        return atan2(
            (event.getY(1 - a) - event.getY(a)).toDouble(),
            (event.getX(1 - a) - event.getX(a)).toDouble(),
        )
    }

    private fun turn(event: MotionEvent) {
        val angle = angle(event)
        val delta = angle - previous
        previous = angle
        radians += when {
            delta > PI -> delta - 2 * PI
            delta < -PI -> delta + 2 * PI
            else -> delta
        }
        if (!rotating && abs(radians) < 0.08) return
        val phase = if (rotating) CHANGED else BEGAN
        rotating = true
        Native.input(id, ROTATION, phase, radians, null)
    }

    private fun finish(phase: Int) {
        if (pinching) {
            pinching = false
            Native.input(id, PINCH, phase, factor, null)
        }
        if (rotating) {
            rotating = false
            Native.input(id, ROTATION, phase, radians, null)
        }
    }

    fun reset() {
        val cancel = MotionEvent.obtain(0, 0, MotionEvent.ACTION_CANCEL, 0f, 0f, 0)
        taps.onTouchEvent(cancel)
        scale?.onTouchEvent(cancel)
        cancel.recycle()
        view.isPressed = false
        rotating = false
        pinching = false
    }

    private companion object {
        const val DOUBLE_TAP = 90
        const val PINCH = 91
        const val ROTATION = 92
        const val SWIPE = 93
        const val BEGAN = 90
        const val CHANGED = 91
        const val ENDED = 92
        const val CANCELLED = 93
    }
}

package dev.rustnative.phone

import android.animation.ValueAnimator
import android.graphics.Outline
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewOutlineProvider
import android.widget.FrameLayout
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

/** Only the handle owns the gesture. Content and the page behind it scroll independently. */
internal class DragSheetElement(host: Host, id: Int) : Element(host, id) {
    private val context = host.context()
    private val panel = FrameLayout(context)
    private val grip = View(context)
    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    private val minimum = Palette.dp(context, 44)
    private var header = minimum
    private var radius = Palette.dp(context, 20)
    private val handle = object : FrameLayout(context) {
        override fun getAccessibilityClassName(): CharSequence = "android.widget.Button"

        override fun dispatchTouchEvent(event: MotionEvent): Boolean {
            if (event.actionMasked == MotionEvent.ACTION_DOWN && event.y >= header &&
                abs(event.x - width / 2f) > maxOf(grip.width, minimum) / 2f
            ) return false
            return super.dispatchTouchEvent(event)
        }
    }
    private var scroll: View? = null
    private var heights = IntArray(0)
    private var selected = 0
    private var origin = 0f
    private var start = 0
    private var dragging = false
    private var tracker: VelocityTracker? = null
    private var velocity = 0f
    private var release = 0f
    private var started = 0L
    var visibleHeight = minimum
        private set

    init {
        panel.outlineProvider = object : ViewOutlineProvider() {
            override fun getOutline(view: View, outline: Outline) {
                outline.setRoundRect(0, 0, view.width, view.height + radius, radius.toFloat())
            }
        }
        panel.clipToOutline = true
        handle.addView(grip)
        panel.addView(handle, FrameLayout.LayoutParams(MATCH_PARENT, minimum))
        handle.isFocusable = true
        handle.setOnClickListener { select((selected + 1) % heights.size) }
        handle.setOnTouchListener { _, event -> touch(event) }
    }

    override fun view() = panel
    override fun accessibilityTarget(): View = handle

    override fun apply(props: JSONObject) {
        val sizes = props.getJSONArray("heights")
        heights = IntArray(sizes.length()) { Palette.dp(context, sizes.getInt(it)) }
        val previous = selected
        selected = props.getInt("selected")
        handle.contentDescription = "Resize sheet, ${selected + 1} of ${heights.size}"
        val style = props.optJSONObject("style")
        if (previous != selected && style?.optBoolean("scroll_to_top_on_change") == true) {
            scroll?.scrollTo(0, 0)
        }
        header = Palette.dp(context, style?.getDouble("header_height") ?: 44.0)
        val gripSize = style?.getJSONArray("grip")
        val width = Palette.dp(context, gripSize?.getDouble(0) ?: 36.0)
        val height = minOf(header, Palette.dp(context, gripSize?.getDouble(1) ?: 5.0))
        grip.background = GradientDrawable().apply {
            cornerRadius = minOf(width, height) / 2f
            setColor(Palette.color(context, "tertiary"))
        }
        grip.layoutParams = FrameLayout.LayoutParams(width, height, Gravity.CENTER_HORIZONTAL).apply {
            topMargin = (header - height) / 2
        }
        handle.layoutParams = FrameLayout.LayoutParams(MATCH_PARENT, maxOf(minimum, header))
        scroll?.layoutParams = bodyParams()
        val top = style?.getDouble("top_radius") ?: 20.0
        radius = Palette.dp(context, top)
        if (style == null) {
            panel.setBackgroundColor(Palette.color(context, "surface"))
        } else {
            val decoration = JSONObject().put("corners", JSONArray().put(top).put(top).put(0).put(0))
                .put("shadow", style.optJSONObject("shadow"))
            panel.background = SurfaceDrawable(panel, style, decoration, radius.toFloat())
        }
        panel.invalidateOutline()
        if (tracker == null) settle()
    }

    private fun bodyParams() = FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT).apply {
        topMargin = header
    }

    override fun setChildren(children: List<Element>) {
        val body = children.firstOrNull()?.view() ?: return
        if (body.parent !== panel) {
            scroll?.let(panel::removeView)
            scroll = body
            panel.addView(body, 0, bodyParams())
        }
    }

    private fun select(index: Int) {
        Native.input(id, Native.CHANGE, Native.INDEX, index.toDouble(), null)
    }

    private fun touch(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) {
            panel.removeCallbacks(spring)
            origin = event.rawY
            start = panel.height
            dragging = false
            tracker?.recycle()
            tracker = VelocityTracker.obtain()
            handle.parent.requestDisallowInterceptTouchEvent(true)
        }
        val motion = tracker ?: return false
        val screen = MotionEvent.obtain(event)
        screen.offsetLocation(event.rawX - event.x, event.rawY - event.y)
        motion.addMovement(screen)
        screen.recycle()
        val delta = origin - event.rawY
        when (event.actionMasked) {
            MotionEvent.ACTION_MOVE -> {
                if (abs(delta) > slop) dragging = true
                if (dragging) {
                    val height = start + delta
                    val limit = height.coerceIn(heights.first().toFloat(), heights.last().toFloat())
                    moveTo(limit + (height - limit) * 0.15f)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                motion.computeCurrentVelocity(1000)
                val speed = -motion.yVelocity
                motion.recycle()
                tracker = null
                handle.parent.requestDisallowInterceptTouchEvent(false)
                when {
                    event.actionMasked == MotionEvent.ACTION_CANCEL -> settle()
                    !dragging -> handle.performClick()
                    else -> {
                        release = speed
                        val projected = panel.height + speed * 0.18f
                        select(heights.indices.minBy { abs(heights[it] - projected) })
                    }
                }
            }
        }
        return true
    }

    private fun moveTo(height: Float) {
        visibleHeight = maxOf(minimum, height.roundToInt())
        panel.requestLayout()
    }

    private val spring = object : Runnable {
        override fun run() {
            val elapsed = (System.nanoTime() - started) / 1_000_000_000f
            val target = heights[selected]
            val delta = start - target
            val rate = 22f
            val remaining = (delta + (velocity + rate * delta) * elapsed) * exp(-rate * elapsed)
            if (elapsed > 0.55f || (elapsed > 0.12f && abs(remaining) < 0.2f)) {
                moveTo(target.toFloat())
            } else {
                moveTo(target + remaining)
                panel.postOnAnimation(this)
            }
        }
    }

    private fun settle() {
        panel.removeCallbacks(spring)
        velocity = release
        release = 0f
        start = panel.height
        if (!panel.isLaidOut || !ValueAnimator.areAnimatorsEnabled() || start == heights[selected]) {
            moveTo(heights[selected].toFloat())
            return
        }
        started = System.nanoTime()
        panel.postOnAnimation(spring)
    }

    override fun close() {
        panel.removeCallbacks(spring)
        tracker?.recycle()
        tracker = null
    }
}

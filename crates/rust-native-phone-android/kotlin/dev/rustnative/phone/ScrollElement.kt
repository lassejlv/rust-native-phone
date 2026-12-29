package dev.rustnative.phone

import android.animation.ValueAnimator
import android.graphics.Canvas
import android.graphics.Rect
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup.LayoutParams
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import androidx.core.view.OneShotPreDrawListener
import androidx.core.widget.NestedScrollView
import kotlin.math.abs
import org.json.JSONObject

internal class ScrollElement(host: Host, id: Int, val horizontal: Boolean) : Element(host, id) {
    private val drag = KeyboardDrag(host, horizontal)
    private val scroll: FrameLayout = if (horizontal) {
        object : HorizontalScrollView(host.context()) {
            override fun dispatchDraw(canvas: Canvas) {
                (background as? SurfaceDrawable)?.clipContents(canvas, this)
                super.dispatchDraw(canvas)
            }

            override fun dispatchTouchEvent(event: MotionEvent): Boolean {
                drag.track(event)
                return super.dispatchTouchEvent(event)
            }
        }
    } else {
        object : NestedScrollView(host.context()) {
            override fun dispatchDraw(canvas: Canvas) {
                (background as? SurfaceDrawable)?.clipContents(canvas, this)
                super.dispatchDraw(canvas)
            }

            init {
                isFillViewport = true
            }

            override fun dispatchTouchEvent(event: MotionEvent): Boolean {
                drag.track(event)
                return super.dispatchTouchEvent(event)
            }
        }
    }
    private val stack = StackLayout(host.context(), horizontal)

    init {
        growth = if (horizontal) "fill" else "page"
        scroll.clipToPadding = false
        val width = if (horizontal) LayoutParams.WRAP_CONTENT else LayoutParams.MATCH_PARENT
        scroll.addView(stack, LayoutParams(width, LayoutParams.WRAP_CONTENT))
    }

    fun inset(top: Int, bottom: Int) {
        scroll.setPadding(0, top, 0, bottom)
    }

    override fun view() = scroll

    override fun apply(props: JSONObject) {
        drag.enabled = props.getBoolean("dismiss_keyboard_on_drag")
        StackElement.applyStack(stack, props)
        StackElement.applySurface(id, scroll, props)
        stack.applyGestures(id, scroll, props)
    }

    override fun setChildren(children: List<Element>) {
        StackElement.arrange(stack, children)
    }

    fun reveal(child: View) {
        OneShotPreDrawListener.add(scroll) {
            if (!child.isAttachedToWindow) return@add
            val rect = Rect(0, 0, child.width, child.height)
            scroll.offsetDescendantRectToMyCoords(child, rect)
            val dx = delta(
                rect.left, rect.right, scroll.scrollX + scroll.paddingLeft,
                scroll.scrollX + scroll.width - scroll.paddingRight,
            )
            val dy = delta(
                rect.top, rect.bottom, scroll.scrollY + scroll.paddingTop,
                scroll.scrollY + scroll.height - scroll.paddingBottom,
            )
            when {
                !ValueAnimator.areAnimatorsEnabled() -> scroll.scrollBy(dx, dy)
                scroll is HorizontalScrollView -> scroll.smoothScrollBy(dx, 0)
                scroll is NestedScrollView -> scroll.smoothScrollBy(0, dy)
            }
        }
        scroll.invalidate()
    }

    private fun delta(start: Int, end: Int, low: Int, high: Int): Int = when {
        start < low || end - start > high - low -> start - low
        end > high -> end - high
        else -> 0
    }
}

internal class KeyboardDrag(private val host: Host, private val horizontal: Boolean) {
    private val slop = ViewConfiguration.get(host.context()).scaledTouchSlop
    private var startX = 0f
    private var startY = 0f
    private var tracking = false
    var enabled = false

    fun track(event: MotionEvent) {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                startX = event.x
                startY = event.y
                tracking = enabled
            }
            MotionEvent.ACTION_MOVE -> if (tracking) {
                val dx = abs(event.x - startX)
                val dy = abs(event.y - startY)
                if (maxOf(dx, dy) > slop) {
                    tracking = false
                    if (horizontal == (dx > dy)) host.hideKeyboard()
                }
            }
            else -> tracking = false
        }
    }
}

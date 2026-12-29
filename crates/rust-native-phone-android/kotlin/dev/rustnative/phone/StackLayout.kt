package dev.rustnative.phone

import android.content.Context
import android.graphics.Canvas
import android.view.MotionEvent
import android.view.View
import android.view.View.MeasureSpec.AT_MOST
import android.view.View.MeasureSpec.EXACTLY
import android.view.View.MeasureSpec.UNSPECIFIED
import android.view.View.MeasureSpec.getMode
import android.view.View.MeasureSpec.getSize
import android.view.View.MeasureSpec.makeMeasureSpec
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import org.json.JSONObject

/**
 * A column or row that shares spare space the way the iOS backend does: greedy children such as
 * spacers and fields take it, otherwise flexible ones such as text do, otherwise nobody does.
 */
internal class StackLayout(context: Context, private val horizontal: Boolean) : ViewGroup(context) {
    init {
        clipToPadding = false
    }

    class Params : LayoutParams(WRAP_CONTENT, WRAP_CONTENT) {
        var motion: MotionDriver? = null
        var growth = "fixed"
        var fixedWidth = WRAP_CONTENT
        var widthWeight = 0.0
        var fixedHeight = WRAP_CONTENT
    }

    var spacing = 0
    var align = if (horizontal) "center" else "fill"
    private var gestures: Gestures? = null
    private var drag: LocalDrag? = null

    fun applyGestures(id: Int, surface: ViewGroup, props: JSONObject) {
        val options = props.optJSONObject("gestures")
        if (options != null && drag == null) drag = LocalDrag(surface, id)
        drag?.apply(props)
        val next = options?.takeIf {
            it.getBoolean("double_tap") || it.getBoolean("swipe") ||
                it.getBoolean("pinch") || it.getBoolean("rotation")
        }
        if (next?.toString() != gestures?.settings) {
            gestures?.reset()
            gestures = next?.let { Gestures(surface, id, it) }
        }
    }

    override fun onTouchEvent(event: MotionEvent): Boolean =
        gestures?.touch(event) ?: super.onTouchEvent(event)

    override fun onDetachedFromWindow() {
        gestures?.reset()
        super.onDetachedFromWindow()
    }

    override fun shouldDelayChildPressedState() = false

    override fun dispatchDraw(canvas: Canvas) {
        (background as? SurfaceDrawable)?.clipContents(canvas, this)
        super.dispatchDraw(canvas)
    }

    override fun drawChild(canvas: Canvas, child: View, drawingTime: Long): Boolean {
        (child.background as? SurfaceDrawable)?.drawShadow(canvas, child)
        return super.drawChild(canvas, child, drawingTime)
    }

    override fun generateDefaultLayoutParams() = Params()

    override fun checkLayoutParams(params: LayoutParams): Boolean = params is Params

    override fun generateLayoutParams(params: LayoutParams) = Params()

    private fun params(child: View): Params = child.layoutParams as Params

    private fun gaps(): Int {
        val shown = (0 until childCount).count { getChildAt(it).visibility != GONE }
        return (shown - 1).coerceAtLeast(0) * spacing
    }

    /** Whether something inside wants all the height it can get. */
    fun growsDown(): Boolean = (0 until childCount).any {
        val child = getChildAt(it)
        child.visibility != GONE && growsDown(child)
    }

    private fun growsDown(child: View): Boolean {
        val params = params(child)
        if (params.fixedHeight >= 0) return false
        if (child is StackLayout) return !child.horizontal && child.growsDown()
        return !horizontal && (params.growth == "page" || params.growth == "spacer")
    }

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        if (horizontal) {
            measureRow(widthSpec, heightSpec)
        } else {
            measureColumn(widthSpec, heightSpec)
        }
    }

    private fun crossSpec(spec: Int, padding: Int, fixed: Int, stretch: Boolean): Int {
        if (fixed >= 0) return makeMeasureSpec(fixed, EXACTLY)
        val size = (getSize(spec) - padding).coerceAtLeast(0)
        val mode = getMode(spec)
        return makeMeasureSpec(size, if (mode == EXACTLY && !stretch) AT_MOST else mode)
    }

    private fun naturalSpec(room: Int, bounded: Boolean): Int =
        if (bounded) makeMeasureSpec(room, AT_MOST) else makeMeasureSpec(0, UNSPECIFIED)

    private fun measureColumn(widthSpec: Int, heightSpec: Int) {
        val across = paddingLeft + paddingRight
        var used = paddingTop + paddingBottom + gaps()
        val bounded = getMode(heightSpec) != UNSPECIFIED
        val exact = getMode(heightSpec) == EXACTLY
        val available = getSize(heightSpec)
        var widest = 0
        var growers = 0

        for (i in 0 until childCount) {
            val child = getChildAt(i)
            if (child.visibility == GONE) continue
            if (exact && growsDown(child)) {
                growers++
                continue
            }
            val params = params(child)
            val height = if (params.fixedHeight >= 0) {
                makeMeasureSpec(params.fixedHeight, EXACTLY)
            } else {
                naturalSpec((available - used).coerceAtLeast(0), bounded)
            }
            child.measure(crossSpec(widthSpec, across, params.fixedWidth, align == "fill"), height)
            used += child.measuredHeight
            widest = maxOf(widest, child.measuredWidth)
        }

        var spare = (available - used).coerceAtLeast(0)
        for (i in 0 until childCount) {
            val child = getChildAt(i)
            if (child.visibility == GONE || !exact || !growsDown(child)) continue
            val share = spare / growers
            spare -= share
            growers--
            child.measure(
                crossSpec(widthSpec, across, params(child).fixedWidth, align == "fill"),
                makeMeasureSpec(share, EXACTLY),
            )
            used += share
            widest = maxOf(widest, child.measuredWidth)
        }
        setMeasuredDimension(
            resolveSize(widest + across, widthSpec),
            resolveSize(maxOf(used, suggestedMinimumHeight), heightSpec),
        )
    }

    private fun measureRow(widthSpec: Int, heightSpec: Int) {
        val across = paddingTop + paddingBottom
        var used = paddingLeft + paddingRight + gaps()
        val bounded = getMode(widthSpec) != UNSPECIFIED
        val available = getSize(widthSpec)
        val grows = growers(getMode(widthSpec) == EXACTLY)
        var remainingWeight = grows.indices.sumOf { i ->
            if (grows[i]) weight(getChildAt(i)) else 0.0
        }
        var tallest = 0

        for (turn in 0..2) {
            for (i in 0 until childCount) {
                val child = getChildAt(i)
                if (child.visibility == GONE) continue
                val params = params(child)
                val childTurn = when {
                    grows[i] -> 2
                    isFlexible(child) -> 1
                    else -> 0
                }
                if (childTurn != turn) continue
                val room = (available - used).coerceAtLeast(0)
                val width = when {
                    params.fixedWidth >= 0 -> makeMeasureSpec(params.fixedWidth, EXACTLY)
                    grows[i] -> {
                        val weight = weight(child)
                        val share = if (params.widthWeight > 0.0) {
                            Math.round(room * weight / remainingWeight).toInt().coerceIn(0, room)
                        } else room / remainingWeight.toInt()
                        remainingWeight -= weight
                        makeMeasureSpec(share, EXACTLY)
                    }
                    else -> naturalSpec(room, bounded)
                }
                child.measure(
                    width,
                    crossSpec(heightSpec, across, params.fixedHeight, align == "fill"),
                )
                used += child.measuredWidth
                tallest = maxOf(tallest, child.measuredHeight)
            }
        }
        setMeasuredDimension(
            resolveSize(used, widthSpec),
            resolveSize(maxOf(tallest + across, suggestedMinimumHeight), heightSpec),
        )
    }

    private fun isFlexible(child: View): Boolean {
        val params = params(child)
        return params.fixedWidth < 0 && params.growth == "flexible"
    }

    private fun weight(child: View) = params(child).widthWeight.takeIf { it > 0.0 } ?: 1.0

    /** Which children share the spare width: spacers, else lists, else fields, else the first text. */
    private fun growers(hasSpare: Boolean): BooleanArray {
        val grows = BooleanArray(childCount)
        if (!hasSpare) return grows
        for (i in grows.indices) {
            val child = getChildAt(i)
            grows[i] = child.visibility != GONE && params(child).widthWeight > 0.0
        }
        if (grows.any { it }) return grows
        for (kind in growthOrder) {
            var found = false
            for (i in grows.indices) {
                val child = getChildAt(i)
                if (child.visibility == GONE) continue
                val params = params(child)
                if (params.fixedWidth >= 0 || params.growth != kind) continue
                grows[i] = true
                found = true
                if (kind == "flexible") break
            }
            if (found) break
        }
        return grows
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val mirrored = layoutDirection == LAYOUT_DIRECTION_RTL
        var position = if (horizontal) paddingStart else paddingTop
        for (i in 0 until childCount) {
            val child = getChildAt(i)
            if (child.visibility == GONE) continue
            val childWidth = child.measuredWidth
            val childHeight = child.measuredHeight
            if (horizontal) {
                val top = paddingTop + offset(height - paddingTop - paddingBottom, childHeight)
                val left = if (mirrored) width - position - childWidth else position
                child.layout(left, top, left + childWidth, top + childHeight)
                position += childWidth + spacing
            } else {
                val inner = width - paddingLeft - paddingRight
                val shift = offset(inner, childWidth)
                val left = paddingLeft + (if (mirrored) inner - childWidth - shift else shift)
                child.layout(left, position, left + childWidth, position + childHeight)
                position += childHeight + spacing
            }
        }
    }

    private fun offset(available: Int, size: Int): Int = when (align) {
        "center" -> (available - size) / 2
        "end" -> available - size
        else -> 0
    }

    companion object {
        private val growthOrder = arrayOf("spacer", "page", "fill", "flexible")
    }
}

package dev.rustnative.phone

import android.graphics.Canvas
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.widget.FrameLayout
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type
import org.json.JSONObject

/** A page-sized stack, with independent safe-area and gravity settings per child. */
internal class LayersElement(host: Host, id: Int) : Element(host, id) {
    private var items = emptyList<Element>()
    private var safe = Insets.NONE
    private var keyboard = 0
    private val root = object : FrameLayout(host.context()) {
        override fun onAttachedToWindow() {
            super.onAttachedToWindow()
            ViewCompat.requestApplyInsets(this)
        }

        override fun dispatchApplyWindowInsets(insets: WindowInsets): WindowInsets {
            val all = WindowInsetsCompat.toWindowInsetsCompat(insets)
            safe = all.getInsets(Type.systemBars() or Type.displayCutout())
            keyboard = all.getInsets(Type.ime()).bottom
            val consumed = WindowInsetsCompat.Builder(all)
                .setInsets(Type.systemBars() or Type.displayCutout() or Type.ime(), Insets.NONE)
                .build()
            for (item in items) {
                val inner = if (item.edgeToEdge()) insets else consumed.toWindowInsets()
                item.view()?.dispatchApplyWindowInsets(inner ?: insets)
            }
            requestLayout()
            return insets
        }

        override fun onMeasure(widthSpec: Int, heightSpec: Int) {
            var top = 0
            var bottom = 0
            for (item in items) {
                val view = checkNotNull(item.view())
                val params = view.layoutParams as LayoutParams
                val edges = if (item.edgeToEdge()) Insets.NONE else safe
                params.setMargins(edges.left, edges.top, edges.right, maxOf(edges.bottom, keyboard))
                when (item.layer?.optString("bar")) {
                    "top" -> {
                        measureChildWithMargins(view, widthSpec, 0, heightSpec, 0)
                        top = maxOf(top, params.topMargin + view.measuredHeight)
                    }
                    "bottom" -> {
                        measureChildWithMargins(view, widthSpec, 0, heightSpec, 0)
                        bottom = maxOf(bottom, params.bottomMargin + view.measuredHeight)
                    }
                }
            }
            val room = MeasureSpec.getSize(heightSpec)
            var obstruction = bottom
            var sheetEdge: Int? = null
            for (item in items) {
                if (item !is DragSheetElement) continue
                val params = item.view().layoutParams as LayoutParams
                params.bottomMargin = maxOf(bottom, params.bottomMargin)
                val available = (room - maxOf(top, params.topMargin) - params.bottomMargin).coerceAtLeast(0)
                params.height = minOf(item.visibleHeight, available)
                if (sheetEdge == null) sheetEdge = params.bottomMargin + params.height
                obstruction = maxOf(obstruction, params.bottomMargin + params.height)
            }
            for (item in items) {
                val params = checkNotNull(item.view()).layoutParams as LayoutParams
                if (item.aboveSheet && item !is DragSheetElement && sheetEdge != null &&
                    item.layer?.isNull("bar") != false &&
                    (params.height == MATCH_PARENT || params.gravity and Gravity.VERTICAL_GRAVITY_MASK == Gravity.BOTTOM)
                ) {
                    params.bottomMargin = sheetEdge
                }
                if (!PageView.scrolls(item)) continue
                val before = (top - params.topMargin).coerceAtLeast(0)
                val after = (obstruction - params.bottomMargin).coerceAtLeast(0)
                when (item) {
                    is ListElement -> item.inset(before, after)
                    is ScrollElement -> item.inset(before, after)
                }
            }
            super.onMeasure(widthSpec, heightSpec)
        }

        override fun drawChild(canvas: Canvas, child: View, drawingTime: Long): Boolean {
            (child.background as? SurfaceDrawable)?.drawShadow(canvas, child)
            return super.drawChild(canvas, child, drawingTime)
        }

        override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
            super.onLayout(changed, l, t, r, b)
            for (i in 0 until childCount) {
                val child = getChildAt(i)
                val params = child.layoutParams as LayoutParams
                if (params.gravity and Gravity.HORIZONTAL_GRAVITY_MASK == Gravity.CENTER_HORIZONTAL) {
                    val left = (width - child.width + params.leftMargin - params.rightMargin) / 2
                    child.offsetLeftAndRight(left - child.left)
                }
                if (params.gravity and Gravity.VERTICAL_GRAVITY_MASK == Gravity.CENTER_VERTICAL) {
                    val top = (height - child.height + params.topMargin - params.bottomMargin) / 2
                    child.offsetTopAndBottom(top - child.top)
                }
            }
        }
    }

    init {
        growth = "page"
    }

    override fun view(): FrameLayout = root

    override fun apply(props: JSONObject) {}

    private fun Element.edgeToEdge() = layer?.optBoolean("ignore_safe_area") == true

    override fun setChildren(children: List<Element>) {
        items = children.filter { it.view() != null }
        for (i in root.childCount - 1 downTo 0) {
            val old = root.getChildAt(i)
            if (items.none { it.view() === old }) root.removeViewAt(i)
        }
        items.forEachIndexed { i, item ->
            val view = checkNotNull(item.view())
            val horizontal = item.layer?.optString("horizontal") ?: "fill"
            val vertical = item.layer?.optString("vertical") ?: "fill"
            fun side(size: Int, align: String) = when {
                size >= 0 -> size
                align == "fill" -> MATCH_PARENT
                else -> WRAP_CONTENT
            }
            val params = FrameLayout.LayoutParams(side(item.width, horizontal), side(item.height, vertical))
            val x = when {
                horizontal == "start" || params.width == MATCH_PARENT -> Gravity.START
                horizontal == "end" -> Gravity.END
                else -> Gravity.CENTER_HORIZONTAL
            }
            val y = when {
                item is DragSheetElement || vertical == "end" -> Gravity.BOTTOM
                vertical == "start" || params.height == MATCH_PARENT -> Gravity.TOP
                else -> Gravity.CENTER_VERTICAL
            }
            params.gravity = x or y
            if (root.getChildAt(i) === view) {
                view.layoutParams = params
            } else {
                Element.detach(view)
                root.addView(view, i, params)
            }
        }
        ViewCompat.requestApplyInsets(root)
    }
}

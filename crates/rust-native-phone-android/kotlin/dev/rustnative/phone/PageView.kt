package dev.rustnative.phone

import android.content.Context
import android.content.res.Configuration
import android.graphics.drawable.ColorDrawable
import android.view.WindowInsets
import android.widget.FrameLayout
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type
import com.google.android.material.R

/** A column that keeps clear of system bars and the keyboard, and lets lists scroll under them. */
internal class PageView(context: Context) : FrameLayout(context) {
    private val stack = StackLayout(context, horizontal = false)
    private var first: Element? = null
    private var last: Element? = null
    private var padding = 0
    private var insets: WindowInsets? = null
    var windowObserver: WindowObserver? = null

    /** Whether a drag handle above the page already leaves some space. */
    var hasHandle = false

    init {
        addView(stack, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
        setBackgroundColor(Palette.attr(context, R.attr.colorSurface))
    }

    fun setChildren(children: List<Element>) {
        val plain = children.none { scrolls(it) || fills(it) }
        val grouped = children.any { it is ListElement }
        first = children.firstOrNull()
        last = children.lastOrNull()
        padding = if (plain) Palette.dp(context, PADDING) else 0
        stack.spacing = if (plain) Palette.dp(context, SPACING) else 0
        val surface = if (grouped) R.attr.colorSurfaceContainer else R.attr.colorSurface
        setBackgroundColor(Palette.attr(context, surface))
        StackElement.arrange(stack, children)
        inset()
    }

    fun background(): Int = (background as ColorDrawable).color

    fun scrolls(): Boolean = scrolls(last)

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        ViewCompat.requestApplyInsets(this)
    }

    override fun dispatchApplyWindowInsets(insets: WindowInsets): WindowInsets {
        this.insets = insets
        windowObserver?.changed()
        inset()
        return insets
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        windowObserver?.changed()
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        windowObserver?.changed()
    }

    private fun inset() {
        val insets = insets ?: return
        val all = WindowInsetsCompat.toWindowInsetsCompat(insets)
        val bars = all.getInsets(Type.systemBars() or Type.displayCutout())
        val keyboard = all.getInsets(Type.ime()).bottom

        val wide = fills(first)
        val topFree = scrolls(first) || wide
        val pageBottom = when {
            fills(last) -> 0
            scrolls(last) -> keyboard
            else -> maxOf(bars.bottom, keyboard) + padding
        }
        stack.setPadding(
            (if (wide) 0 else bars.left) + padding,
            if (topFree) 0 else bars.top + (if (hasHandle) 0 else padding),
            (if (wide) 0 else bars.right) + padding,
            pageBottom,
        )

        for (i in 0 until stack.childCount) {
            stack.getChildAt(i).dispatchApplyWindowInsets(insets)
        }
        val scrollBottom = if (keyboard > 0) 0 else bars.bottom
        if (first === last) {
            insetScroll(first, bars.top, scrollBottom)
        } else {
            insetScroll(first, bars.top, 0)
            insetScroll(last, 0, scrollBottom)
        }
    }

    companion object {
        private const val PADDING = 16
        private const val SPACING = 12

        fun scrolls(element: Element?): Boolean =
            element is ListElement || (element is ScrollElement && !element.horizontal)

        private fun fills(element: Element?): Boolean =
            element is NavigationElement || element is TabsElement || element is LayersElement ||
                element is SplitElement

        private fun insetScroll(element: Element?, top: Int, bottom: Int) {
            when (element) {
                is ListElement -> element.inset(top, bottom)
                is ScrollElement -> if (!element.horizontal) element.inset(top, bottom)
            }
        }

        /** The same insets without some of the space that an ancestor already keeps clear. */
        fun without(insets: WindowInsets, top: Boolean, bottom: Boolean): WindowInsets {
            val all = WindowInsetsCompat.toWindowInsetsCompat(insets)
            val bars = all.getInsets(Type.systemBars() or Type.displayCutout())
            val rest = Insets.of(
                bars.left,
                if (top) 0 else bars.top,
                bars.right,
                if (bottom) 0 else bars.bottom,
            )
            val result = WindowInsetsCompat.Builder(all)
                .setInsets(Type.systemBars(), rest)
                .setInsets(Type.displayCutout(), Insets.NONE)
                .build()
            return checkNotNull(result.toWindowInsets())
        }
    }
}

package dev.rustnative.phone

import android.app.Activity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat.Type
import androidx.slidingpanelayout.widget.SlidingPaneLayout
import androidx.window.layout.WindowMetricsCalculator
import org.json.JSONObject

internal class WindowObserver(private val activity: Activity, private val root: View) : Runnable {
    private val calculator = WindowMetricsCalculator.getOrCreate()
    private var posted = false

    fun changed() {
        if (!posted) posted = root.post(this)
    }

    override fun run() {
        posted = false
        if (!root.isAttachedToWindow || activity.isDestroyed || !root.isLaidOut) return
        val insets = ViewCompat.getRootWindowInsets(root) ?: return
        val bars = insets.getInsets(Type.systemBars() or Type.displayCutout())
        val rtl = root.layoutDirection == View.LAYOUT_DIRECTION_RTL
        val screen = calculator.computeMaximumWindowMetrics(activity).bounds
        val window = calculator.computeCurrentWindowMetrics(activity).bounds
        val density = root.resources.displayMetrics.density
        if (window.isEmpty || screen.isEmpty || density <= 0) return
        Native.window(
            screen.width() / density, screen.height() / density,
            window.width() / density, window.height() / density,
            bars.top / density, (if (rtl) bars.right else bars.left) / density,
            bars.bottom / density, (if (rtl) bars.left else bars.right) / density,
        )
    }
}

internal class SplitElement(host: Host, id: Int) : Element(host, id) {
    private val panes = SlidingPaneLayout(host.context())

    init {
        growth = "page"
    }

    override fun view() = panes

    override fun apply(props: JSONObject) {}

    override fun setChildren(children: List<Element>) {
        val (primary, detail) = children
        panes.removeAllViews()
        panes.addView(
            requireNotNull(primary.view()),
            SlidingPaneLayout.LayoutParams(Palette.dp(host.context(), 280), MATCH_PARENT),
        )
        panes.addView(
            requireNotNull(detail.view()),
            SlidingPaneLayout.LayoutParams(Palette.dp(host.context(), 300), MATCH_PARENT).apply {
                weight = 1f
            },
        )
    }
}

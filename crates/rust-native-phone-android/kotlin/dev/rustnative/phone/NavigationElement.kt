package dev.rustnative.phone

import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.WindowInsets
import android.widget.FrameLayout
import androidx.transition.TransitionManager
import com.google.android.material.transition.MaterialSharedAxis
import org.json.JSONObject

/** A stack of screens. Only the last one is visible. */
internal class NavigationElement(host: Host, id: Int) : Element(host, id) {
    private val frame = object : FrameLayout(host.context()) {
        override fun dispatchApplyWindowInsets(insets: WindowInsets): WindowInsets {
            for (i in 0 until childCount) {
                getChildAt(i).dispatchApplyWindowInsets(insets)
            }
            return insets
        }
    }
    private var screens = emptyList<ScreenElement>()

    init {
        growth = "page"
    }

    fun canGoBack() = screens.size > 1 && host.isOpen(frame)

    fun goBack() {
        Native.send(id, Native.BACK)
    }

    override fun view(): FrameLayout = frame

    override fun apply(props: JSONObject) {}

    override fun setChildren(children: List<Element>) {
        if (children == screens) return
        if (screens.isNotEmpty() && frame.isLaidOut) {
            val forward = children.size >= screens.size
            TransitionManager.beginDelayedTransition(
                frame,
                MaterialSharedAxis(MaterialSharedAxis.X, forward)
            )
        }
        for (old in screens) {
            if (old !in children) frame.removeView(old.view())
        }
        val next = children.map { it as ScreenElement }
        for ((i, screen) in next.withIndex()) {
            val view = screen.view()
            if (view.parent == null) {
                frame.addView(view, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            }
            screen.showBack(i > 0, ::goBack)
            view.visibility = if (i == next.lastIndex) View.VISIBLE else View.GONE
        }
        screens = next
    }
}

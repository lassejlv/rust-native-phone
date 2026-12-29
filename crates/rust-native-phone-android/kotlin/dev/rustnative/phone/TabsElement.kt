package dev.rustnative.phone

import android.view.Menu
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.widget.FrameLayout
import android.widget.LinearLayout
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.transition.TransitionManager
import com.google.android.material.bottomnavigation.BottomNavigationView
import com.google.android.material.navigation.NavigationBarView
import com.google.android.material.transition.MaterialFadeThrough
import org.json.JSONObject

/** Pages with a Material navigation bar. */
internal class TabsElement(host: Host, id: Int) : Element(host, id) {
    private val frame = FrameLayout(host.context())
    private val bar = BottomNavigationView(host.context())
    private val root = object : LinearLayout(host.context()) {
        override fun dispatchApplyWindowInsets(insets: WindowInsets): WindowInsets {
            val typing = WindowInsetsCompat.toWindowInsetsCompat(insets)
                .isVisible(WindowInsetsCompat.Type.ime())
            bar.visibility = if (typing) View.GONE else View.VISIBLE
            bar.dispatchApplyWindowInsets(insets)
            val inner = if (typing) insets else PageView.without(insets, false, true)
            for (i in 0 until frame.childCount) {
                frame.getChildAt(i).dispatchApplyWindowInsets(inner)
            }
            return insets
        }
    }
    private var pages = emptyList<PageElement>()
    private var selected = 0
    private var items = ""
    private var applying = false
    private var choosing = false

    init {
        growth = "page"
        root.orientation = LinearLayout.VERTICAL
        root.addView(frame, LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
        root.addView(bar, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        bar.setOnItemSelectedListener { item ->
            if (applying) return@setOnItemSelectedListener true
            choosing = true
            Native.input(id, Native.CHANGE, Native.INDEX, item.order.toDouble(), null)
            choosing = false
            selected == item.order
        }
    }

    override fun view(): LinearLayout = root

    override fun apply(props: JSONObject) {
        bar.labelVisibilityMode = if (props.getBoolean("labels")) {
            NavigationBarView.LABEL_VISIBILITY_LABELED
        } else {
            NavigationBarView.LABEL_VISIBILITY_UNLABELED
        }
        val next = props.getInt("selected")
        if (next != selected && frame.isLaidOut) {
            TransitionManager.beginDelayedTransition(frame, MaterialFadeThrough())
        }
        selected = next
        show()
    }

    override fun setChildren(children: List<Element>) {
        for (old in pages) {
            if (old !in children) frame.removeView(old.view())
        }
        pages = children.map { it as PageElement }
        for (page in pages) {
            val view = page.view()
            if (view.parent == null) {
                frame.addView(view, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            }
        }
        show()
    }

    /** Remake the bar's items if their titles or icons changed. Remaking them clears the mark. */
    private fun fillBar() {
        val described = buildString {
            for (page in pages) {
                appendLine(page.title)
                appendLine(page.icon)
            }
        }
        if (described == items) return
        items = described
        val menu = bar.menu
        menu.clear()
        for ((i, page) in pages.withIndex()) {
            val item = menu.add(Menu.NONE, i, i, page.title)
            item.icon = Palette.icon(host.context(), page.icon)
        }
    }

    /**
     * Bring badges and the visible page in line with the last description. While the user is
     * choosing a tab, the bar marks it by itself once the app has agreed.
     */
    fun show() {
        applying = true
        fillBar()
        for ((i, page) in pages.withIndex()) {
            page.view().visibility = if (i == selected) View.VISIBLE else View.GONE
            if (page.badge.isEmpty()) {
                bar.removeBadge(i)
            } else {
                bar.getOrCreateBadge(i).setText(page.badge)
            }
        }
        if (!choosing && selected < pages.size && bar.selectedItemId != selected) {
            bar.selectedItemId = selected
        }
        applying = false
        if (root.isAttachedToWindow) {
            ViewCompat.requestApplyInsets(root)
        }
    }
}

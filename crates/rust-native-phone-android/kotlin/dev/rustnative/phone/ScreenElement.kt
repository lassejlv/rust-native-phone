package dev.rustnative.phone

import android.text.SpannableString
import android.text.Spanned
import android.text.style.TypefaceSpan
import android.util.TypedValue
import android.view.Menu
import android.view.MenuItem
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import androidx.coordinatorlayout.widget.CoordinatorLayout
import androidx.core.view.WindowInsetsCompat
import com.google.android.material.R
import com.google.android.material.appbar.AppBarLayout
import com.google.android.material.appbar.CollapsingToolbarLayout
import com.google.android.material.appbar.MaterialToolbar
import org.json.JSONObject

/** A screen with a Material top app bar. */
internal class ScreenElement(host: Host, id: Int) : Element(host, id) {
    private val bar = AppBarLayout(host.context())
    private val page = PageView(host.context())
    private val root = object : CoordinatorLayout(host.context()) {
        override fun dispatchApplyWindowInsets(insets: WindowInsets): WindowInsets {
            if (bar.parent == null) {
                page.dispatchApplyWindowInsets(insets)
                return insets
            }
            val sides = WindowInsetsCompat.toWindowInsetsCompat(insets).getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            bar.setPadding(sides.left, bar.paddingTop, sides.right, 0)
            bar.dispatchApplyWindowInsets(insets)
            page.dispatchApplyWindowInsets(PageView.without(insets, true, false))
            return insets
        }
    }
    private var toolbar: MaterialToolbar? = null
    private val search = NavigationSearch(id, bar)
    private var collapsing: CollapsingToolbarLayout? = null
    private var large = false
    private var hasBack = false
    private var goBack: Runnable? = null
    private var title = ""
    private var actions = emptyList<ActionElement>()

    init {
        bar.fitsSystemWindows = true
        root.addView(page, CoordinatorLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
    }

    override fun view(): CoordinatorLayout = root

    fun setBarHidden(hidden: Boolean) {
        if (hidden == (bar.parent == null)) return
        val content = CoordinatorLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT)
        if (hidden) {
            root.removeView(bar)
        } else {
            root.addView(bar, 0, CoordinatorLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            content.behavior = AppBarLayout.ScrollingViewBehavior()
        }
        page.layoutParams = content
        root.requestApplyInsets()
    }

    override fun apply(props: JSONObject) {
        title = props.getString("title")
        val wantsLarge = props.getBoolean("large_title")
        if (toolbar == null || wantsLarge != large) {
            large = wantsLarge
            build()
        }
        if (large) {
            collapsing?.title = title
        } else {
            toolbar?.title = weighted(title)
        }
        search.apply(props.optJSONObject("search"))
    }

    /** Text appearances can't change only the weight, so small titles carry it themselves. */
    private fun weighted(text: String): CharSequence {
        val weight = host.titleWeight ?: return text
        return SpannableString(text).apply {
            setSpan(TypefaceSpan(Palette.typeface(weight)), 0, text.length, Spanned.SPAN_INCLUSIVE_EXCLUSIVE)
        }
    }

    private fun build() {
        bar.removeAllViews()
        val context = host.context()
        val toolbar = MaterialToolbar(context)
        this.toolbar = toolbar
        val titleColor = Palette.color(context, "primary")
        toolbar.setTitleTextColor(titleColor)
        val height = size(androidx.appcompat.R.attr.actionBarSize)
        if (large) {
            val collapsing = CollapsingToolbarLayout(context, null, R.attr.collapsingToolbarLayoutMediumStyle)
            this.collapsing = collapsing
            val pinned = CollapsingToolbarLayout.LayoutParams(MATCH_PARENT, height)
            pinned.collapseMode = CollapsingToolbarLayout.LayoutParams.COLLAPSE_MODE_PIN
            collapsing.addView(toolbar, pinned)
            bar.addView(
                collapsing,
                AppBarLayout.LayoutParams(MATCH_PARENT, size(R.attr.collapsingToolbarLayoutMediumSize))
            )
            collapsing.setExpandedTitleColor(titleColor)
            collapsing.setCollapsedTitleTextColor(titleColor)
            host.titleWeight?.let { weight ->
                val typeface = Palette.typeface(weight)
                collapsing.setExpandedTitleTypeface(typeface)
                collapsing.setCollapsedTitleTypeface(typeface)
            }
        } else {
            collapsing = null
            val fixed = AppBarLayout.LayoutParams(MATCH_PARENT, height)
            fixed.scrollFlags = AppBarLayout.LayoutParams.SCROLL_FLAG_NO_SCROLL
            bar.addView(toolbar, fixed)
        }
        toolbar.setNavigationOnClickListener { goBack?.run() }
        showBack(hasBack, goBack)
        showActions(actions)
        match()
    }

    private fun size(attr: Int): Int {
        val value = TypedValue()
        val context = host.context()
        context.theme.resolveAttribute(attr, value, true)
        return TypedValue.complexToDimensionPixelSize(value.data, context.resources.displayMetrics)
    }

    /** Give the bar the page's color, and let a large title shrink only when the page can scroll. */
    private fun match() {
        bar.setLiftOnScroll(page.scrolls())
        bar.setBackgroundColor(page.background())
        val collapsing = collapsing ?: return
        collapsing.setContentScrimColor(page.background())
        val params = collapsing.layoutParams as AppBarLayout.LayoutParams
        params.scrollFlags = if (page.scrolls()) {
            AppBarLayout.LayoutParams.SCROLL_FLAG_SCROLL or
                AppBarLayout.LayoutParams.SCROLL_FLAG_EXIT_UNTIL_COLLAPSED or
                AppBarLayout.LayoutParams.SCROLL_FLAG_SNAP
        } else {
            AppBarLayout.LayoutParams.SCROLL_FLAG_NO_SCROLL
        }
        collapsing.layoutParams = params
    }

    fun showBack(show: Boolean, back: Runnable?) {
        hasBack = show
        goBack = back
        val toolbar = toolbar ?: return
        if (show) {
            toolbar.navigationIcon = Palette.icon(host.context(), "rnp_arrow_back")
            toolbar.setNavigationContentDescription(androidx.appcompat.R.string.abc_action_bar_up_description)
        } else {
            toolbar.navigationIcon = null
        }
    }

    override fun setChildren(children: List<Element>) {
        val content = mutableListOf<Element>()
        val found = mutableListOf<ActionElement>()
        for (child in children) {
            if (child is ActionElement) {
                found.add(child)
                child.screen = this
            } else {
                content.add(child)
            }
        }
        page.setChildren(content)
        showActions(found)
        match()
    }

    fun showActions(shown: List<ActionElement>) {
        actions = shown
        val menu = toolbar?.menu ?: return
        menu.clear()
        for (action in actions) {
            val item = menu.add(Menu.NONE, action.id, if (action.leading) 0 else 1, action.title)
            item.setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS)
            action.icon?.let { item.icon = Palette.icon(host.context(), it) }
            item.isEnabled = action.enabled
            item.setOnMenuItemClickListener {
                Native.send(action.id, Native.PRESS)
                true
            }
        }
    }

    fun refreshActions() {
        showActions(actions)
    }
}

package dev.rustnative.phone

import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.FrameLayout
import android.widget.ImageView
import androidx.core.view.ViewCompat
import com.google.android.material.R
import com.google.android.material.button.MaterialButton
import com.google.android.material.listitem.ListItemCardView
import com.google.android.material.listitem.ListItemLayout
import com.google.android.material.listitem.ListItemRevealLayout
import org.json.JSONArray
import org.json.JSONObject

/** A Material list item with the actions behind it. */
internal class RowElement(host: Host, id: Int) : Element(host, id) {
    private val root = ListItemLayout(host.context())
    private val card = ListItemCardView(host.context(), null, R.attr.listItemCardViewSegmentedStyle)
    private val content = StackLayout(host.context(), true)
    private val drag = LocalDrag(card, id)
    private val accessibilityActions = mutableListOf<Int>()
    private var chevron: ImageView? = null
    private var reveal: ListItemRevealLayout? = null
    private var swipes = ""

    init {
        val context = host.context()
        content.spacing = Palette.dp(context, 12)
        content.minimumHeight = Palette.dp(context, 40)
        card.addView(content, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.CENTER_VERTICAL))
        card.setCardBackgroundColor(Palette.attr(context, R.attr.colorSurfaceBright))
        card.setSwipeEnabled(false)
        root.addView(card, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
    }

    /** Round the corners that face the end of the group. */
    fun place(position: Int, count: Int, section: Int) {
        drag.section = section
        root.updateAppearance(position, count)
    }

    override fun view(): ListItemLayout = root

    override fun pressTarget() = card

    override fun apply(props: JSONObject) {
        val tappable = props.getBoolean("tappable")
        val listener = if (tappable) View.OnClickListener { Native.send(id, Native.PRESS) } else null
        card.setOnClickListener(listener)
        card.isClickable = tappable
        Menus.context(card, id, props.getBoolean("holdable"), props.getJSONArray("menu"))
        drag.apply(props)
        showChevron(props.getBoolean("chevron"))
        val actions = props.getJSONArray("swipes")
        val described = actions.toString()
        if (described != swipes) {
            swipes = described
            showSwipes(actions)
        }
    }

    private fun showChevron(show: Boolean) {
        if (show && chevron == null) {
            val context = host.context()
            val image = ImageView(context)
            image.setImageDrawable(Palette.icon(context, "rnp_chevron_right"))
            image.setColorFilter(Palette.color(context, "secondary"))
            content.addView(image)
            chevron = image
        } else if (!show && chevron != null) {
            content.removeView(chevron)
            chevron = null
        }
    }

    private fun showSwipes(actions: JSONArray) {
        reveal?.let { root.removeView(it) }
        reveal = null
        for (action in accessibilityActions) {
            ViewCompat.removeAccessibilityAction(card, action)
        }
        accessibilityActions.clear()
        card.setSwipeEnabled(actions.length() > 0)
        if (actions.length() == 0) return

        val context = host.context()
        val reveal = ListItemRevealLayout(context)
        this.reveal = reveal
        for (i in minOf(16, actions.length()) - 1 downTo 0) {
            val action = actions.getJSONObject(i)
            val slot = Native.SWIPE + i
            val destructive = action.getString("role") == "destructive"
            val title = action.getString("title")
            val button = MaterialButton(context, null, R.attr.materialButtonStyle)
            button.text = title
            button.insetTop = 0
            button.insetBottom = 0
            if (destructive) {
                button.setBackgroundColor(Palette.color(context, "destructive"))
                button.setTextColor(Palette.attr(context, R.attr.colorOnError))
            }
            button.setOnClickListener {
                root.setSwipeState(ListItemCardView.STATE_CLOSED, Gravity.END)
                Native.send(id, slot)
            }
            reveal.addView(button)
            button.layoutParams.height = MATCH_PARENT
            val accessibilityAction = ViewCompat.addAccessibilityAction(card, title) { _, _ ->
                Native.send(id, slot)
                true
            }
            accessibilityActions.add(accessibilityAction)
        }
        root.addView(reveal, FrameLayout.LayoutParams(WRAP_CONTENT, MATCH_PARENT, Gravity.END))
    }

    override fun setChildren(children: List<Element>) {
        chevron?.let { content.removeView(it) }
        StackElement.arrange(content, children)
        chevron?.let { content.addView(it) }
    }
}

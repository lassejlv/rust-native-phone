package dev.rustnative.phone

import android.view.Menu
import android.view.View
import androidx.appcompat.widget.PopupMenu
import org.json.JSONArray

internal object Menus {
    private fun populate(menu: Menu, id: Int, items: JSONArray) {
        for (index in 0 until items.length()) {
            val title = items.getString(index)
            menu.add(title).setOnMenuItemClickListener {
                Native.input(id, Native.MENU, Native.TEXT, 0.0, title)
                true
            }
        }
    }

    fun button(view: View, id: Int, primary: Boolean, items: JSONArray) {
        view.setOnClickListener {
            if (primary) {
                val popup = PopupMenu(view.context, view)
                populate(popup.menu, id, items)
                popup.show()
            } else {
                Native.send(id, Native.PRESS)
            }
        }
        context(view, id, false, if (primary) null else items)
    }

    fun context(view: View, id: Int, holdable: Boolean, items: JSONArray?) {
        view.setOnCreateContextMenuListener(null)
        if (items == null || items.length() == 0) {
            Native.hold(view, id, holdable)
        } else {
            Native.hold(view, id, false)
            view.setOnCreateContextMenuListener { menu, _, _ -> populate(menu, id, items) }
            view.isLongClickable = true
        }
    }
}

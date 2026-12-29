package dev.rustnative.phone

import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import androidx.appcompat.widget.SearchView
import com.google.android.material.appbar.AppBarLayout
import org.json.JSONObject

internal class NavigationSearch(private val id: Int, private val bar: AppBarLayout) :
    SearchView.OnQueryTextListener {
    private var field: SearchView? = null
    private var applying = false

    fun apply(props: JSONObject?) {
        if (props == null) {
            field?.let { bar.removeView(it) }
            field = null
            return
        }
        val view = field ?: SearchView(bar.context).also {
            it.setIconifiedByDefault(false)
            it.setOnQueryTextListener(this)
            field = it
        }
        if (view.parent == null) {
            val params = AppBarLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT)
            params.scrollFlags = AppBarLayout.LayoutParams.SCROLL_FLAG_NO_SCROLL
            bar.addView(view, params)
        }
        view.queryHint = props.getString("placeholder")
        val query = props.getString("text")
        if (view.query.toString() != query) {
            applying = true
            view.setQuery(query, false)
            applying = false
        }
    }

    override fun onQueryTextChange(text: String): Boolean {
        if (!applying) Native.input(id, Native.CHANGE, Native.TEXT, 0.0, text)
        return true
    }

    override fun onQueryTextSubmit(query: String): Boolean {
        field?.clearFocus()
        return true
    }
}

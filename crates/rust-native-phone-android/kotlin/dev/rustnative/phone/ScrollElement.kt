package dev.rustnative.phone

import android.view.ViewGroup.LayoutParams
import androidx.core.widget.NestedScrollView
import org.json.JSONObject

/** A column that scrolls. */
internal class ScrollElement(host: Host, id: Int) : Element(host, id) {
    private val scroll = NestedScrollView(host.context())
    private val stack = StackLayout(host.context(), horizontal = false)

    init {
        growth = "page"
        scroll.clipToPadding = false
        scroll.isFillViewport = true
        scroll.addView(stack, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
    }

    fun inset(top: Int, bottom: Int) {
        scroll.setPadding(0, top, 0, bottom)
    }

    override fun view() = scroll

    override fun apply(props: JSONObject) {
        StackElement.applyStack(stack, props)
        StackElement.applySurface(id, scroll, props)
    }

    override fun setChildren(children: List<Element>) {
        StackElement.arrange(stack, children)
    }
}

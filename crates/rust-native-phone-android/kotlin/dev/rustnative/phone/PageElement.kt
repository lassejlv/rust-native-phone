package dev.rustnative.phone

import org.json.JSONObject

/** The window or the page behind a tab. */
internal class PageElement(host: Host, id: Int) : Element(host, id) {
    val page = PageView(host.context())
    var title = ""
    var icon = ""
    var badge = ""

    init {
        growth = "page"
    }

    override fun view() = page

    override fun apply(props: JSONObject) {
        title = props.optString("title")
        icon = props.optString("icon")
        badge = props.optString("badge")
    }

    override fun setChildren(children: List<Element>) {
        page.setChildren(children)
    }
}

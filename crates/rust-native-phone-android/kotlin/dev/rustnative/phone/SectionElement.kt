package dev.rustnative.phone

import android.view.View
import org.json.JSONObject

/** A group of rows. The list draws its titles. */
internal class SectionElement(host: Host, id: Int) : Element(host, id) {
    var header = ""
    var footer = ""

    override fun view(): View? = null

    override fun apply(props: JSONObject) {
        header = props.getString("header")
        footer = props.getString("footer")
    }
}

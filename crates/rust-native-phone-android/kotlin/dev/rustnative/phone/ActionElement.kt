package dev.rustnative.phone

import android.view.View
import org.json.JSONObject

/** A button in a screen's bar. The screen draws it. */
internal class ActionElement(host: Host, id: Int) : Element(host, id) {
    var screen: ScreenElement? = null
    var title = ""
    var icon: String? = null
    var leading = false
    var enabled = true

    override fun view(): View? = null

    override fun apply(props: JSONObject) {
        title = props.getString("title")
        icon = if (props.isNull("icon")) null else props.getString("icon")
        leading = props.getString("side") == "start"
        enabled = props.getBoolean("enabled")
        screen?.refreshActions()
    }
}

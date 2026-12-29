package dev.rustnative.phone

import android.app.Activity
import org.json.JSONObject

@Suppress("UNUSED_PARAMETER")
internal object Purchases {
    fun resumed(activity: Activity) = Unit

    fun perform(activity: Activity, token: Int, request: String) {
        val observe = JSONObject(request).getString("operation") == "observe"
        Native.reply(token, if (observe) Native.PURCHASE_UPDATE else Native.STORE, 0,
            """{"error":"unsupported"}""")
    }
}

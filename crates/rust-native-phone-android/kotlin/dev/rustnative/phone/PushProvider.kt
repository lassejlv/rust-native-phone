package dev.rustnative.phone

import android.content.Intent

/** Only push builds install an Application that provides these operations. */
internal interface PushProvider {
    var foreground: Boolean
    fun registerPush()
    fun openPush(intent: Intent): Boolean
}

package dev.rustnative.phone

import android.app.Application
import android.app.PendingIntent
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.Base64
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import java.util.UUID
import org.json.JSONObject

private const val OPEN_PUSH = "dev.rustnative.phone.OPEN_PUSH"

@Suppress("DEPRECATION")
private fun payload(extras: Bundle): String {
    val json = JSONObject()
    for (key in extras.keySet()) {
        when (val value = extras.get(key)) {
            is String, is Boolean, is Int, is Long -> json.put(key, value)
            is ByteArray -> json.put(key, Base64.encodeToString(value, Base64.NO_WRAP))
        }
    }
    return json.toString()
}

internal class FcmApplication : Application(), PushProvider {
    override var foreground = false
    private var requested = false
    private var lastToken: String? = null

    override fun registerPush() {
        requested = true
        lastToken = null
        try {
            FirebaseMessaging.getInstance().token.addOnCompleteListener { task ->
                if (task.isSuccessful) {
                    registered(task.result)
                } else {
                    Native.push("registration_failed", task.exception?.message ?: "FCM registration failed")
                }
            }
        } catch (_: IllegalStateException) {
            Native.push("not_configured", "")
        }
    }

    fun registered(token: String) {
        if (requested && token != lastToken) {
            lastToken = token
            Native.push("registered", token)
        }
    }

    override fun openPush(intent: Intent): Boolean {
        val extras = intent.extras ?: return false
        if (intent.action != OPEN_PUSH && !extras.containsKey("google.message_id") &&
            !extras.containsKey("message_id")) return false
        Native.push("opened", payload(extras))
        return true
    }
}

internal class FcmService : FirebaseMessagingService() {
    private val main = Handler(Looper.getMainLooper())

    override fun onNewToken(token: String) {
        main.post { (application as FcmApplication).registered(token) }
    }

    override fun onMessageReceived(message: RemoteMessage) {
        val intent = message.toIntent()
        val json = payload(intent.extras ?: Bundle.EMPTY)
        main.post {
            if ((application as FcmApplication).foreground) Native.push("received", json)
        }
        val title = message.notification?.title ?: message.data["title"]
        val body = message.notification?.body ?: message.data["body"]
        if (title == null && body == null) return

        val id = message.messageId ?: UUID.randomUUID().toString()
        intent.setClass(this, PhoneActivity::class.java)
        intent.action = OPEN_PUSH
        intent.data = Uri.fromParts("rnp-push", id, null)
        val tap = PendingIntent.getActivity(
            this, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val about = JSONObject()
            .put("id", "push:$id")
            .put("title", title.orEmpty())
            .put("body", body.orEmpty())
        Notifications.post(this, about, tap)
    }
}

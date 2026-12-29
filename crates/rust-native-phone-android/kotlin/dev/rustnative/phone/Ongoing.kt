package dev.rustnative.phone

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.os.Build
import android.os.Bundle
import org.json.JSONObject

internal object Ongoing {
    private const val CHANNEL = "rnp_ongoing"
    private const val PROGRESS = "dev.rustnative.phone.progress"

    fun progress(context: Context, id: String): Int {
        val manager = checkNotNull(context.getSystemService(NotificationManager::class.java))
        val active = manager.activeNotifications.firstOrNull { it.tag == id && it.id == 0 }
        return active?.notification?.extras?.getInt(PROGRESS, -1) ?: -1
    }

    fun post(context: Context, manager: NotificationManager, about: JSONObject, open: PendingIntent): Boolean {
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, "Ongoing updates", NotificationManager.IMPORTANCE_DEFAULT),
        )
        if (manager.getNotificationChannel(CHANNEL)?.importance == NotificationManager.IMPORTANCE_NONE) return false
        val progress = about.optInt("ongoing_progress").coerceIn(0, 100)
        val extras = Bundle().apply {
            putInt(PROGRESS, progress)
            if (Build.VERSION.SDK_INT >= 36) putBoolean("android.requestPromotedOngoing", true)
        }
        val builder = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.rnp_notifications)
            .setContentTitle(about.optString("title"))
            .setContentText(about.optString("body"))
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .addExtras(extras)
        if (Build.VERSION.SDK_INT >= 36) {
            builder.setStyle(
                Notification.ProgressStyle()
                    .addProgressSegment(Notification.ProgressStyle.Segment(100))
                    .setProgress(progress),
            )
        } else {
            builder.setProgress(100, progress, false)
        }
        return try {
            manager.notify(about.optString("id"), 0, builder.build())
            true
        } catch (_: SecurityException) {
            false
        }
    }
}

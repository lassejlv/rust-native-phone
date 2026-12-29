package dev.rustnative.phone

import android.Manifest
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.util.Log
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONException
import org.json.JSONObject

/**
 * Notifications that show at the right time, even when the app is closed. Android forgets its
 * alarms when the phone restarts, so they are also saved.
 */
class Notifications : BroadcastReceiver() {
    /** An alarm went off, or the phone started. */
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_BOOT_COMPLETED) {
            for (about in saved(context).all.values) {
                restore(context, about as String)
            }
        } else {
            val id = intent.data?.schemeSpecificPart ?: return
            val about = saved(context).getString(id, null) ?: return
            restore(context, about)
        }
    }

    internal companion object {
        private const val ASK = 0x5252
        private const val CHANNEL = "rnp_default"
        private const val SAVED = "rnp_notifications"
        private const val TIME = "time"

        /** What to show once the user has decided. This outlives the activity. */
        private val WAITING = mutableListOf<Waiting>()

        private class Waiting(val token: Int, val about: JSONObject?)

        private fun decisions(context: Context) =
            context.getSharedPreferences("rnp_notification_permission", Context.MODE_PRIVATE)

        fun permission(context: Context): String = when {
            !isDeclared(context) -> "unavailable"
            NotificationManagerCompat.from(context).areNotificationsEnabled() -> "authorized"
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                !decisions(context).getBoolean("asked", false) -> "not_determined"
            else -> "denied"
        }

        fun permission(activity: AppCompatActivity, token: Int, request: Boolean) {
            if (request && isDeclared(activity)) {
                ask(activity, Waiting(token, null))
            } else {
                Native.notificationPermission(token, permission(activity))
            }
        }

        fun show(activity: AppCompatActivity, token: Int, props: String, time: Long) {
            val about = JSONObject(props).put(TIME, time)
            if (!isDeclared(activity)) {
                Log.e("rust", "set `notifications = true` under [package.metadata.phone] to show them")
                Native.reply(token, Native.FLAG, 0, null)
                return
            }
            ask(activity, Waiting(token, about))
        }

        private fun ask(activity: AppCompatActivity, one: Waiting) {
            val mustAsk = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
                PackageManager.PERMISSION_GRANTED
            if (!mustAsk) {
                finish(activity, one)
                return
            }
            WAITING.add(one)
            if (WAITING.size == 1) {
                activity.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), ASK)
            }
        }

        @Suppress("DEPRECATION")
        private fun isDeclared(context: Context): Boolean = try {
            val permissions = context.packageManager
                .getPackageInfo(context.packageName, PackageManager.GET_PERMISSIONS)
                .requestedPermissions
            permissions?.contains(Manifest.permission.POST_NOTIFICATIONS) == true
        } catch (_: PackageManager.NameNotFoundException) {
            false
        }

        fun decided(context: Context, request: Int, answered: Boolean) {
            if (request != ASK) return
            if (answered) decisions(context).edit().putBoolean("asked", true).apply()
            val ready = WAITING.toList()
            WAITING.clear()
            for (one in ready) finish(context, one)
        }

        private fun finish(context: Context, one: Waiting) {
            if (one.about == null) {
                Native.notificationPermission(one.token, permission(context))
                return
            }
            val allowed = NotificationManagerCompat.from(context).areNotificationsEnabled() &&
                schedule(context, one.about)
            Native.reply(one.token, Native.FLAG, if (allowed) 1 else 0, null)
        }

        private fun schedule(context: Context, about: JSONObject): Boolean {
            val id = about.optString("id")
            val time = about.optLong(TIME)
            if (time <= System.currentTimeMillis()) {
                cancelAlarm(context, id)
                return post(context, about)
            }
            saved(context).edit().putString(id, about.toString()).apply()
            val alarms = checkNotNull(context.getSystemService(AlarmManager::class.java))
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, alarm(context, id))
            return true
        }

        fun cancel(context: Context, id: String) {
            cancelAlarm(context, id)
            NotificationManagerCompat.from(context).cancel(id, 0)
        }

        private fun cancelAlarm(context: Context, id: String) {
            saved(context).edit().remove(id).apply()
            val alarms = checkNotNull(context.getSystemService(AlarmManager::class.java))
            alarms.cancel(alarm(context, id))
        }

        private fun saved(context: Context): SharedPreferences =
            context.getSharedPreferences(SAVED, Context.MODE_PRIVATE)

        private fun alarm(context: Context, id: String): PendingIntent {
            val intent = Intent(context, Notifications::class.java).apply {
                data = Uri.fromParts("notification", id, null)
            }
            return PendingIntent.getBroadcast(
                context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }

        private fun restore(context: Context, about: String) {
            try {
                schedule(context, JSONObject(about))
            } catch (damaged: JSONException) {
                Log.w("rust", "a saved notification can't be read", damaged)
            }
        }

        fun post(context: Context, about: JSONObject, tap: PendingIntent = open(context, about)): Boolean {
            val manager = NotificationManagerCompat.from(context)
            if (!manager.areNotificationsEnabled()) return false

            val notifications = checkNotNull(context.getSystemService(NotificationManager::class.java))
            if (!about.isNull("ongoing_progress")) {
                return Ongoing.post(context, notifications, about, tap)
            }
            notifications.createNotificationChannel(
                NotificationChannel(CHANNEL, "Notifications", NotificationManager.IMPORTANCE_HIGH),
            )
            val body = about.optString("body")
            val builder = NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.rnp_notifications)
                .setContentTitle(about.optString("title"))
                .setContentIntent(tap)
                .setAutoCancel(true)
                .setPriority(NotificationCompat.PRIORITY_HIGH)
            if (body.isNotEmpty()) {
                builder.setContentText(body)
                builder.setStyle(NotificationCompat.BigTextStyle().bigText(body))
            }
            try {
                manager.notify(about.optString("id"), 0, builder.build())
                return true
            } catch (refused: SecurityException) {
                Log.w("rust", "the user turned notifications off", refused)
                return false
            }
        }

        private fun open(context: Context, about: JSONObject): PendingIntent {
            val intent = Intent(context, PhoneActivity::class.java)
            if (about.isNull("link")) {
                intent.action = Intent.ACTION_MAIN
                intent.addCategory(Intent.CATEGORY_LAUNCHER)
            } else {
                intent.action = Intent.ACTION_VIEW
                intent.data = Uri.parse(about.optString("link"))
            }
            return PendingIntent.getActivity(
                context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
        }
    }
}

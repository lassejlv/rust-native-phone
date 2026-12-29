package dev.rustnative.phone

import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.Bundle
import android.os.Looper
import android.os.SystemClock
import org.json.JSONArray

class LocationUpdates : Service(), LocationListener {
    internal companion object {
        private const val CHANNEL = "rnp_location_updates"
        private const val NOTIFICATION = 0x524e504c
        private const val STOP = "dev.rustnative.phone.STOP_LOCATION"
        private var pending: Int? = null
        private var active: LocationUpdates? = null
        val running get() = active != null

        private fun visible(context: Context): Boolean {
            val notifications = context.getSystemService(NotificationManager::class.java) ?: return false
            return notifications.areNotificationsEnabled() &&
                notifications.getNotificationChannel(CHANNEL)?.importance != NotificationManager.IMPORTANCE_NONE
        }

        fun start(context: Context, token: Int) {
            if (!visible(context)) return BackgroundLocation.answer(context, token, "notifications")
            if (running) return BackgroundLocation.answer(context, token)
            if (pending != null) return BackgroundLocation.answer(context, token, "busy")
            pending = token
            try {
                val intent = Intent(context, LocationUpdates::class.java).putExtra("token", token)
                checkNotNull(context.startForegroundService(intent))
            } catch (failure: RuntimeException) {
                pending = null
                throw failure
            }
        }

        fun stop(context: Context) {
            active?.finish()
            val token = pending ?: return
            pending = null
            context.stopService(Intent(context, LocationUpdates::class.java))
            BackgroundLocation.answer(context, token, "unavailable")
        }

        fun checkAccess() {
            val service = active ?: return
            when {
                !visible(service) -> service.fail("notifications")
                BackgroundLocation.permission(service) !in listOf("always", "foreground") -> service.fail("denied")
            }
        }
    }

    private val manager by lazy { getSystemService(LocationManager::class.java) }
    private var latest = 0L

    override fun onBind(intent: Intent?) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == STOP) {
            if (running) {
                finish()
                BackgroundLocation.emit(this, BackgroundLocation.STOPPED)
            } else stopSelf(startId)
            return START_NOT_STICKY
        }
        val token = pending
        if (token == null || intent?.getIntExtra("token", 0) != token) {
            if (!running) stopSelf(startId)
            return START_NOT_STICKY
        }
        pending = null
        val failure = try {
            val notification = notification()
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(NOTIFICATION, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
            } else {
                startForeground(NOTIFICATION, notification)
            }
            when {
                !visible(this) -> "notifications"
                !listen() -> "unavailable"
                else -> null
            }
        } catch (_: SecurityException) {
            "denied"
        } catch (_: RuntimeException) {
            "unavailable"
        }
        if (failure == null) active = this else finish()
        BackgroundLocation.answer(this, token, failure)
        return START_NOT_STICKY
    }

    private fun notification(): Notification {
        val notifications = checkNotNull(getSystemService(NotificationManager::class.java))
        notifications.createNotificationChannel(NotificationChannel(
            CHANNEL, "Location updates", NotificationManager.IMPORTANCE_LOW
        ))
        val open = PendingIntent.getActivity(this, 0, Intent(this, PhoneActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 0, Intent(this, LocationUpdates::class.java).setAction(STOP),
            PendingIntent.FLAG_IMMUTABLE)
        val builder = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.rnp_location_on)
            .setContentTitle("Location updates are on")
            .setContentText("Your location is being used in the background.")
            .setContentIntent(open)
            .setOngoing(true)
            .addAction(Notification.Action.Builder(null, "Stop", stop).build())
        if (Build.VERSION.SDK_INT >= 31) builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        return builder.build()
    }

    private fun listen(): Boolean {
        val locations = manager ?: return false
        val enabled = locations.getProviders(true)
        val precise = checkSelfPermission(ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        val provider = listOf("fused", LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)
            .firstOrNull { it in enabled && (precise || it != LocationManager.GPS_PROVIDER) } ?: return false
        locations.requestLocationUpdates(provider, 5000L, 10f, this, Looper.getMainLooper())
        return true
    }

    override fun onLocationChanged(location: Location) {
        if (active !== this || location.elapsedRealtimeNanos <= latest) return
        if (SystemClock.elapsedRealtimeNanos() - location.elapsedRealtimeNanos > 15_000_000_000L) return
        latest = location.elapsedRealtimeNanos
        checkAccess()
        if (active === this) {
            val point = JSONArray().put(location.latitude).put(location.longitude)
            BackgroundLocation.emit(this, BackgroundLocation.POSITION, point.toString())
        }
    }

    override fun onProviderDisabled(provider: String) {
        if (active === this) fail("unavailable")
    }

    override fun onProviderEnabled(provider: String) {}

    @Suppress("OVERRIDE_DEPRECATION")
    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}

    private fun fail(error: String) {
        finish()
        BackgroundLocation.emit(this, BackgroundLocation.FAILED, error)
    }

    private fun finish() {
        release()
        stopSelf()
    }

    private fun release() {
        if (active === this) active = null
        try {
            manager?.removeUpdates(this)
        } catch (_: SecurityException) {
        }
        stopForeground(STOP_FOREGROUND_REMOVE)
    }

    override fun onDestroy() {
        if (active === this) {
            release()
            BackgroundLocation.emit(this, BackgroundLocation.STOPPED)
        }
        super.onDestroy()
    }
}

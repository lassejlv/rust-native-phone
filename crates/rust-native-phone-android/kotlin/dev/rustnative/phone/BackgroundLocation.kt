package dev.rustnative.phone

import android.Manifest.permission.ACCESS_BACKGROUND_LOCATION
import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.location.LocationManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.Lifecycle
import org.json.JSONArray
import org.json.JSONObject

internal object BackgroundLocation {
    private const val STATUS = 190
    const val POSITION = 191
    const val ENTER = 192
    const val EXIT = 193
    const val STOPPED = 194
    const val FAILED = 195
    private const val ASK = 0x5290
    const val CROSSING = "dev.rustnative.phone.GEOFENCE"
    private var attached: AppCompatActivity? = null
    private var permissionToken: Int? = null
    private var settings = false

    private fun prefs(context: Context) =
        context.getSharedPreferences("rnp_background_location", Context.MODE_PRIVATE)

    fun attach(activity: AppCompatActivity) {
        if (!configured(activity, true) && !configured(activity, false)) return
        attached = activity
        val saved = prefs(activity)
        val queue = saved.getString("events", null) ?: return
        saved.edit().remove("events").apply()
        val events = JSONArray(queue)
        for (i in 0 until events.length()) {
            val event = events.getJSONArray(i)
            Native.reply(0, event.getInt(0), 0, event.getString(1))
        }
    }

    fun detach(activity: AppCompatActivity) {
        if (attached === activity) attached = null
    }

    fun emit(context: Context, kind: Int, value: String = "") {
        if (attached != null) {
            Native.reply(0, kind, 0, value)
        } else if (kind != POSITION) {
            val saved = prefs(context)
            val queue = JSONArray(saved.getString("events", "[]") ?: "[]")
            if (queue.length() >= 32) queue.remove(0)
            queue.put(JSONArray().put(kind).put(value))
            saved.edit().putString("events", queue.toString()).apply()
        }
    }

    private fun Context.granted(name: String) = checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED

    fun permission(context: Context): String = with(context) {
        when {
            !granted(ACCESS_COARSE_LOCATION) && !granted(ACCESS_FINE_LOCATION) -> {
                val asked = getSharedPreferences("rnp_permissions", Context.MODE_PRIVATE).getBoolean("location", false)
                if (asked) "denied" else "unknown"
            }
            Build.VERSION.SDK_INT < 29 || granted(ACCESS_BACKGROUND_LOCATION) -> "always"
            else -> "foreground"
        }
    }

    @Suppress("DEPRECATION")
    private fun configured(context: Context, updates: Boolean): Boolean = try {
        if (updates) {
            context.packageManager.getServiceInfo(ComponentName(context, LocationUpdates::class.java), 0).enabled
        } else {
            context.packageManager.getReceiverInfo(ComponentName(context, GeofenceReceiver::class.java), 0).enabled
        }
    } catch (_: PackageManager.NameNotFoundException) {
        false
    }

    fun answer(context: Context, token: Int, error: String? = null) {
        val value = error ?: JSONObject()
            .put("permission", permission(context))
            .put("updating", LocationUpdates.running)
            .put("geofences", JSONArray(regions(context).sorted()))
            .toString()
        Native.reply(token, STATUS, 0, value)
    }

    fun perform(activity: AppCompatActivity, token: Int, props: String) {
        val request = JSONObject(props)
        val operation = request.getString("operation")
        val updates = configured(activity, true)
        val geofencing = configured(activity, false)
        val available = when (operation) {
            "Start", "Stop" -> updates
            "Status" -> updates || geofencing
            else -> geofencing
        }
        if (!available) return answer(activity, token, "unavailable")
        if (operation == "Status") return answer(activity, token)
        if (operation == "Stop") {
            LocationUpdates.stop(activity)
            return answer(activity, token)
        }
        val manager = activity.getSystemService(LocationManager::class.java)
            ?: return answer(activity, token, "unavailable")
        try {
            if (operation == "StopGeofence") {
                val id = request.getString("value")
                alert(activity, id, PendingIntent.FLAG_NO_CREATE)?.let {
                    try {
                        manager.removeProximityAlert(it)
                    } finally {
                        it.cancel()
                    }
                }
                save(activity, regions(activity) - id)
                return answer(activity, token)
            }
            if (!activity.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED) || !manager.isLocationEnabled) {
                return answer(activity, token, "unavailable")
            }
            val access = permission(activity)
            if (access != "always" && access != "foreground") return answer(activity, token, "denied")
            when (operation) {
                "RequestPermission" -> {
                    if (access == "always") return answer(activity, token)
                    if (permissionToken != null) return answer(activity, token, "busy")
                    permissionToken = token
                    settings = Build.VERSION.SDK_INT >= 30
                    if (settings) {
                        activity.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                            Uri.fromParts("package", activity.packageName, null)))
                    } else {
                        activity.requestPermissions(arrayOf(ACCESS_BACKGROUND_LOCATION), ASK)
                    }
                }
                "Start" -> LocationUpdates.start(activity, token)
                "Monitor" -> {
                    if (access != "always" || !activity.granted(ACCESS_FINE_LOCATION)) {
                        return answer(activity, token, "denied")
                    }
                    val fence = request.getJSONObject("value")
                    val id = fence.getString("id")
                    val registered = regions(activity)
                    if (id in registered) return answer(activity, token, "busy")
                    if (registered.size >= 20) return answer(activity, token, "limit")
                    val center = fence.getJSONObject("center")
                    val intent = alert(activity, id, 0) ?: return answer(activity, token, "unavailable")
                    try {
                        manager.addProximityAlert(center.getDouble("latitude"), center.getDouble("longitude"),
                            fence.getDouble("radius").toFloat(), -1L, intent)
                    } catch (failure: RuntimeException) {
                        intent.cancel()
                        throw failure
                    }
                    save(activity, registered + id)
                    answer(activity, token)
                }
                else -> answer(activity, token, "unavailable")
            }
        } catch (failure: RuntimeException) {
            if (permissionToken == token) permissionToken = null
            answer(activity, token, if (failure is SecurityException) "denied" else "unavailable")
        }
    }

    fun resumed(activity: AppCompatActivity) {
        if (settings) finishPermission(activity)
        LocationUpdates.checkAccess()
    }

    fun decided(activity: AppCompatActivity, request: Int) {
        if (request == ASK) finishPermission(activity)
    }

    private fun finishPermission(activity: AppCompatActivity) {
        val token = permissionToken ?: return
        permissionToken = null
        settings = false
        answer(activity, token)
    }

    private fun alert(context: Context, id: String, flags: Int): PendingIntent? {
        val intent = Intent(context, GeofenceReceiver::class.java)
            .setAction(CROSSING)
            .setData(Uri.fromParts("rnp-geofence", id, null))
        val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(context, 0, intent, flags or mutable)
    }

    private fun save(context: Context, ids: Set<String>) {
        prefs(context).edit().putStringSet("ids", ids).apply()
    }

    fun regions(context: Context): Set<String> {
        val ids = prefs(context).getStringSet("ids", emptySet()).orEmpty()
        val live = ids.filterTo(mutableSetOf()) { alert(context, it, PendingIntent.FLAG_NO_CREATE) != null }
        if (live != ids) save(context, live)
        return live
    }
}

class GeofenceReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != BackgroundLocation.CROSSING) return
        val id = intent.data?.schemeSpecificPart ?: return
        if (!intent.hasExtra(LocationManager.KEY_PROXIMITY_ENTERING) || id !in BackgroundLocation.regions(context)) return
        val entering = intent.getBooleanExtra(LocationManager.KEY_PROXIMITY_ENTERING, false)
        BackgroundLocation.emit(context, if (entering) BackgroundLocation.ENTER else BackgroundLocation.EXIT, id)
    }
}

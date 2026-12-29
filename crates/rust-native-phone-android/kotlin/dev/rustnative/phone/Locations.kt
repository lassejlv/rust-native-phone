package dev.rustnative.phone

import android.Manifest.permission.ACCESS_COARSE_LOCATION
import android.Manifest.permission.ACCESS_FINE_LOCATION
import android.content.Context
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner

internal class Locations(private val activity: AppCompatActivity) : LocationListener, DefaultLifecycleObserver {
    private companion object {
        const val ASK = 0x5254
        const val FIX = 0
        const val DENIED = 1
        const val TIMEOUT = 2
        const val UNAVAILABLE = 3
        const val ALLOWED = 4
        const val REFUSED = 5
        const val UNDETERMINED = 6
    }

    private val manager = activity.getSystemService(LocationManager::class.java)
    private val permissions = activity.getSharedPreferences("rnp_permissions", Context.MODE_PRIVATE)
    private val main = Handler(Looper.getMainLooper())
    private val pending = mutableMapOf<Int, Runnable>()
    private val providers = mutableSetOf<String>()
    private var watching = false
    private var asking = false
    private var started = false
    private var latest = 0L

    init {
        activity.lifecycle.addObserver(this)
    }

    override fun onStart(owner: LifecycleOwner) {
        started = true
        refresh()
    }

    override fun onStop(owner: LifecycleOwner) {
        started = false
        stop()
    }

    private fun granted(name: String) = activity.checkSelfPermission(name) == PERMISSION_GRANTED

    private fun allowed() = granted(ACCESS_COARSE_LOCATION) || granted(ACCESS_FINE_LOCATION)

    fun permission(token: Int) {
        val status = when {
            allowed() -> ALLOWED
            permissions.getBoolean("location", false) -> REFUSED
            else -> UNDETERMINED
        }
        Native.position(token, false, status, 0.0, 0.0, Double.NaN)
    }

    fun once(token: Int, timeout: Long) {
        val expire = Runnable {
            if (pending.remove(token) != null) {
                if (pending.isEmpty() && !watching) stop()
                Native.position(token, false, TIMEOUT, 0.0, 0.0, Double.NaN)
            }
        }
        pending[token] = expire
        if (timeout == 0L) {
            expire.run()
            return
        }
        main.postDelayed(expire, timeout)
        refresh()
    }

    fun watch(enabled: Boolean) {
        watching = enabled
        refresh()
    }

    fun decided(request: Int) {
        if (request != ASK) return
        asking = false
        if (allowed()) refresh() else deliver(DENIED)
    }

    private fun refresh() {
        if (!started || (!watching && pending.isEmpty())) {
            stop()
            return
        }
        if (asking || providers.isNotEmpty()) return
        if (!allowed()) {
            asking = true
            permissions.edit().putBoolean("location", true).apply()
            activity.requestPermissions(arrayOf(ACCESS_COARSE_LOCATION, ACCESS_FINE_LOCATION), ASK)
            return
        }
        val service = manager ?: return deliver(UNAVAILABLE)
        try {
            val active = service.getProviders(true)
            for (name in listOf(LocationManager.NETWORK_PROVIDER, LocationManager.GPS_PROVIDER, "fused")) {
                if (name !in active || (name == LocationManager.GPS_PROVIDER && !granted(ACCESS_FINE_LOCATION))) continue
                service.requestLocationUpdates(name, 1000L, 0f, this, Looper.getMainLooper())
                providers.add(name)
            }
            if (providers.isEmpty()) deliver(UNAVAILABLE)
        } catch (_: SecurityException) {
            deliver(DENIED)
        } catch (_: IllegalArgumentException) {
            deliver(UNAVAILABLE)
        }
    }

    override fun onLocationChanged(location: Location) {
        if (providers.isEmpty() || location.elapsedRealtimeNanos <= latest) return
        if (SystemClock.elapsedRealtimeNanos() - location.elapsedRealtimeNanos > 15_000_000_000L) return
        latest = location.elapsedRealtimeNanos
        deliver(FIX, location)
    }

    override fun onProviderDisabled(provider: String) {
        if (provider in providers) {
            stop()
            refresh()
        }
    }

    override fun onProviderEnabled(provider: String) {}

    @Suppress("OVERRIDE_DEPRECATION")
    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}

    private fun deliver(status: Int, location: Location? = null) {
        val latitude = location?.latitude ?: 0.0
        val longitude = location?.longitude ?: 0.0
        val accuracy = if (location != null && location.hasAccuracy()) location.accuracy.toDouble() else Double.NaN
        val tokens = takePending()
        val sendWatch = watching
        if (status != FIX) watching = false
        if (!watching) stop()
        if (sendWatch) Native.position(0, true, status, latitude, longitude, accuracy)
        tokens.forEach { Native.position(it, false, status, latitude, longitude, accuracy) }
    }

    private fun takePending(): List<Int> {
        pending.values.forEach { main.removeCallbacks(it) }
        val tokens = pending.keys.toList()
        pending.clear()
        return tokens
    }

    private fun stop() {
        if (providers.isNotEmpty()) {
            manager?.removeUpdates(this)
            providers.clear()
        }
    }

    fun close() {
        stop()
        takePending().forEach { token ->
            main.post { Native.position(token, false, UNAVAILABLE, 0.0, 0.0, Double.NaN) }
        }
    }
}

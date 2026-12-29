package dev.rustnative.phone

import android.content.Intent
import android.os.Bundle
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import com.google.android.material.color.DynamicColors

/** The app's only activity. It shows whatever the Rust code describes. */
class PhoneActivity : AppCompatActivity() {
    private lateinit var host: Host
    private var shown = false

    override fun onCreate(savedInstanceState: Bundle?) {
        if (resources.getBoolean(R.bool.rnp_dynamic_color)) {
            DynamicColors.applyToActivityIfAvailable(this)
        }
        enableEdgeToEdge()
        super.onCreate(null)
        host = Host(this)
        Native.start(host)
        WorkDelivery.attach(host)
        BackgroundLocation.attach(this)
        if (savedInstanceState == null) open(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        open(intent)
    }

    /** Android repeats the first intent when the app returns from the recents screen. */
    private fun open(intent: Intent) {
        val repeated = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (repeated || (application as? PushProvider)?.openPush(intent) == true) return
        if (intent.action == Intent.ACTION_VIEW) {
            intent.dataString?.let { link ->
                if (!Account.callback(link)) Native.link(link)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        Account.resumed()
        host.radios.resume()
        Purchases.resumed(this)
        BackgroundLocation.resumed(this)
    }

    override fun onPause() {
        host.radios.pause()
        Account.paused()
        super.onPause()
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        Photos.result(this, requestCode, resultCode, data)
        Documents.result(this, requestCode, resultCode, data)
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        Notifications.decided(this, requestCode, grantResults.isNotEmpty())
        host.locationDecided(requestCode)
        host.radios.permission(requestCode, grantResults)
        BackgroundLocation.decided(this, requestCode)
    }

    override fun onStart() {
        super.onStart()
        (application as? PushProvider)?.foreground = true
        if (shown) Native.lifecycle(true)
        shown = true
    }

    override fun onStop() {
        host.radios.stop()
        (application as? PushProvider)?.foreground = false
        if (!isChangingConfigurations) Native.lifecycle(false)
        super.onStop()
    }

    override fun onDestroy() {
        BackgroundLocation.detach(this)
        host.close()
        super.onDestroy()
    }
}

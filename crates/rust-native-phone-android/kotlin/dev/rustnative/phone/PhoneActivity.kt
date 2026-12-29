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
        if (savedInstanceState == null) openLink(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        openLink(intent)
    }

    /** Android repeats the first intent when the app returns from the recents screen. */
    private fun openLink(intent: Intent) {
        val repeated = intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0
        if (intent.action == Intent.ACTION_VIEW && !repeated) {
            intent.dataString?.let { link ->
                if (!Account.callback(link)) Native.link(link)
            }
        }
    }

    override fun onResume() {
        super.onResume()
        Account.resumed()
    }

    override fun onPause() {
        Account.paused()
        super.onPause()
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        Photos.result(this, requestCode, resultCode, data)
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        Notifications.decided(this, requestCode)
    }

    override fun onStart() {
        super.onStart()
        if (shown) Native.lifecycle(true)
        shown = true
    }

    override fun onStop() {
        if (!isChangingConfigurations) Native.lifecycle(false)
        super.onStop()
    }

    override fun onDestroy() {
        host.close()
        super.onDestroy()
    }
}

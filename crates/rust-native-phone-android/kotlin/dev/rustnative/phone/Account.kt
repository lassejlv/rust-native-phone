package dev.rustnative.phone

import android.app.Activity
import android.content.ActivityNotFoundException
import android.net.Uri
import androidx.browser.customtabs.CustomTabsClient
import androidx.browser.customtabs.CustomTabsIntent
import androidx.core.content.ContextCompat
import androidx.credentials.CredentialManager
import androidx.credentials.CredentialManagerCallback
import androidx.credentials.CustomCredential
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetCredentialResponse
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import com.google.android.libraries.identity.googleid.GoogleIdTokenParsingException
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject

internal object Account {
    private const val OK = 0
    private const val CANCELLED = 1
    private const val BUSY = 2
    private const val INVALID = 3
    private const val UNAVAILABLE = 4

    private class Browser(val token: Int, val redirect: String, var left: Boolean = false)
    private var pending: Browser? = null
    private var googleToken: Int? = null

    fun openPage(activity: Activity, url: String): Boolean {
        if (!url.startsWith("https://")) return false
        return try {
            val browser = CustomTabsClient.getPackageName(activity, null) ?: return false
            val tab = CustomTabsIntent.Builder().build()
            tab.intent.setPackage(browser)
            tab.launchUrl(activity, Uri.parse(url))
            true
        } catch (_: ActivityNotFoundException) {
            false
        } catch (_: SecurityException) {
            false
        }
    }

    fun browser(activity: Activity, token: Int, url: String, redirect: String) {
        if (pending != null || googleToken != null) {
            Native.reply(token, Native.BROWSER_SIGN_IN, BUSY, null)
            return
        }
        pending = Browser(token, redirect)
        if (!openPage(activity, url)) {
            pending = null
            Native.reply(token, Native.BROWSER_SIGN_IN, UNAVAILABLE, null)
        }
    }

    fun callback(link: String): Boolean {
        val request = pending ?: return false
        if (link.substringBefore('?').substringBefore('#') != request.redirect) return false
        pending = null
        Native.reply(request.token, Native.BROWSER_SIGN_IN, OK, link)
        return true
    }

    fun paused() {
        pending?.left = true
    }

    fun resumed() {
        val request = pending ?: return
        if (request.left) {
            pending = null
            Native.reply(request.token, Native.BROWSER_SIGN_IN, CANCELLED, null)
        }
    }

    fun google(activity: Activity, token: Int, clientId: String, nonce: String) {
        if (pending != null || googleToken != null) {
            Native.reply(token, Native.GOOGLE_SIGN_IN, BUSY, null)
            return
        }
        if (clientId.isBlank() || nonce.isBlank()) {
            Native.reply(token, Native.GOOGLE_SIGN_IN, INVALID, null)
            return
        }
        googleToken = token
        fun finish(status: Int, result: String? = null) {
            if (googleToken != token) return
            googleToken = null
            Native.reply(token, Native.GOOGLE_SIGN_IN, status, result)
        }
        val callback = object : CredentialManagerCallback<GetCredentialResponse, GetCredentialException> {
            override fun onError(e: GetCredentialException) {
                finish(if (e is GetCredentialCancellationException) CANCELLED else UNAVAILABLE)
            }

            override fun onResult(result: GetCredentialResponse) {
                val credential = result.credential
                if (credential !is CustomCredential ||
                    credential.type != GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL
                ) {
                    finish(UNAVAILABLE)
                    return
                }
                try {
                    finish(OK, GoogleIdTokenCredential.createFrom(credential.data).idToken)
                } catch (_: GoogleIdTokenParsingException) {
                    finish(UNAVAILABLE)
                }
            }
        }
        try {
            val option = GetSignInWithGoogleOption.Builder(clientId).setNonce(nonce).build()
            val request = GetCredentialRequest.Builder().addCredentialOption(option).build()
            CredentialManager.create(activity).getCredentialAsync(
                activity, request, null, ContextCompat.getMainExecutor(activity), callback
            )
        } catch (_: IllegalArgumentException) {
            finish(INVALID)
        } catch (_: RuntimeException) {
            finish(UNAVAILABLE)
        }
    }

    fun preference(value: Any?): String? {
        if (value == null) return null
        if (value is Float) return if (value.isFinite()) """{"value":$value}""" else null
        val encoded = if (value is Set<*>) JSONArray(value.filterIsInstance<String>().sorted()) else value
        return try {
            JSONObject().put("value", encoded).toString()
        } catch (_: JSONException) {
            null
        }
    }
}

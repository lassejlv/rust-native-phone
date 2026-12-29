package dev.rustnative.phone

import android.Manifest.permission.USE_BIOMETRIC
import android.content.pm.PackageManager.PERMISSION_GRANTED
import android.os.Build
import androidx.appcompat.app.AppCompatActivity
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import androidx.biometric.BiometricPrompt
import androidx.lifecycle.Lifecycle

internal class Biometrics(private val activity: AppCompatActivity) {
    private var active: Int? = null
    private val prompt by lazy {
        BiometricPrompt(activity, object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                finish("authenticated")
            }

            override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                finish(when (errorCode) {
                    BiometricPrompt.ERROR_LOCKOUT, BiometricPrompt.ERROR_LOCKOUT_PERMANENT -> "locked_out"
                    BiometricPrompt.ERROR_NO_BIOMETRICS, BiometricPrompt.ERROR_NO_DEVICE_CREDENTIAL -> "not_enrolled"
                    BiometricPrompt.ERROR_USER_CANCELED, BiometricPrompt.ERROR_NEGATIVE_BUTTON -> "cancelled"
                    BiometricPrompt.ERROR_CANCELED, BiometricPrompt.ERROR_TIMEOUT -> "interrupted"
                    else -> "unavailable"
                })
            }
        })
    }

    private fun finish(status: String) {
        val token = active ?: return
        active = null
        Native.reply(token, Native.AUTHENTICATION, 0, status)
    }

    private fun availability(credential: Boolean, methods: Int): String {
        if (Build.VERSION.SDK_INT < 28 || (credential && Build.VERSION.SDK_INT < 30)) return "unavailable"
        if (activity.checkSelfPermission(USE_BIOMETRIC) != PERMISSION_GRANTED) return "not_configured"
        return when (BiometricManager.from(activity).canAuthenticate(methods)) {
            BiometricManager.BIOMETRIC_SUCCESS -> "available"
            BiometricManager.BIOMETRIC_STATUS_UNKNOWN -> "indeterminate"
            BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> "not_enrolled"
            else -> "unavailable"
        }
    }

    fun request(token: Int, credential: Boolean, reason: String?) {
        val kind = if (reason == null) Native.AUTHENTICATION_AVAILABILITY else Native.AUTHENTICATION
        fun reply(status: String) = Native.reply(token, kind, 0, status)
        if (reason != null && reason.isBlank()) return reply("invalid_reason")
        if (reason != null && active != null) return reply("busy")
        val methods = if (credential) BIOMETRIC_STRONG or DEVICE_CREDENTIAL else BIOMETRIC_STRONG
        try {
            val status = availability(credential, methods)
            if (reason == null || (status != "available" && status != "indeterminate")) return reply(status)
            if (activity.isFinishing || activity.supportFragmentManager.isStateSaved ||
                !activity.lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
            ) return reply("interrupted")

            val info = BiometricPrompt.PromptInfo.Builder()
                .setAllowedAuthenticators(methods)
                .setTitle(reason)
            if (!credential) info.setNegativeButtonText(activity.getString(android.R.string.cancel))
            active = token
            prompt.authenticate(info.build())
        } catch (error: RuntimeException) {
            if (active == token) active = null
            reply(if (error is SecurityException) "denied" else "unavailable")
        }
    }

    fun cancel(token: Int) {
        if (active == token) prompt.cancelAuthentication()
    }

    fun close() {
        val token = active ?: return
        cancel(token)
        finish("interrupted")
    }
}

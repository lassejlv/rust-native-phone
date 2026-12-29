package dev.rustnative.phone

import android.content.Context
import android.media.AudioAttributes
import android.os.Build
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.view.HapticFeedbackConstants
import android.view.View

/**
 * Short vibrations with a meaning.
 *
 * Android's own feedback comes first, because phone makers tune it for their motor. Where a
 * version has none for a meaning, a pattern stands in. Both follow the user's touch vibration
 * setting.
 */
internal object Haptics {
    private const val NONE = -1

    /** Milliseconds of rest and vibration in turn, starting with rest. */
    private val SUCCESS = longArrayOf(0, 20, 80, 35)
    private val WARNING = longArrayOf(0, 40, 120, 25)
    private val ERROR = longArrayOf(0, 30, 60, 30, 60, 45)

    private fun vibrator(context: Context): Vibrator? =
        context.getSystemService(Vibrator::class.java)

    fun isAvailable(context: Context): Boolean = vibrator(context)?.hasVibrator() == true

    fun play(view: View, kind: String) {
        val feedback = feedback(kind)
        if (feedback != NONE) {
            view.performHapticFeedback(feedback)
        } else {
            play(view.context, pattern(kind))
        }
    }

    private fun feedback(kind: String): Int {
        val hasMeanings = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
        return when (kind) {
            "selection" -> HapticFeedbackConstants.CLOCK_TICK
            "light" -> HapticFeedbackConstants.VIRTUAL_KEY
            "heavy" -> HapticFeedbackConstants.LONG_PRESS
            "success" -> if (hasMeanings) HapticFeedbackConstants.CONFIRM else NONE
            "error" -> if (hasMeanings) HapticFeedbackConstants.REJECT else NONE
            else -> NONE
        }
    }

    private fun pattern(kind: String): LongArray = when (kind) {
        "success" -> SUCCESS
        "error" -> ERROR
        else -> WARNING
    }

    @Suppress("DEPRECATION")
    private fun play(context: Context, pattern: LongArray) {
        val vibrator = vibrator(context) ?: return
        if (!vibrator.hasVibrator()) return
        val effect = VibrationEffect.createWaveform(pattern, -1)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            vibrator.vibrate(effect, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH))
        } else {
            val attributes = AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                .build()
            vibrator.vibrate(effect, attributes)
        }
    }
}

package dev.rustnative.phone;

import android.content.Context;
import android.media.AudioAttributes;
import android.os.Build;
import android.os.VibrationAttributes;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.view.HapticFeedbackConstants;
import android.view.View;

/**
 * Short vibrations with a meaning.
 *
 * <p>Android's own feedback comes first, because phone makers tune it for their motor. Where a
 * version has none for a meaning, a pattern stands in. Both follow the user's touch vibration
 * setting.
 */
final class Haptics {
  private static final int NONE = -1;

  /** Milliseconds of rest and vibration in turn, starting with rest. */
  private static final long[] SUCCESS = {0, 20, 80, 35};

  private static final long[] WARNING = {0, 40, 120, 25};
  private static final long[] ERROR = {0, 30, 60, 30, 60, 45};

  private Haptics() {}

  private static Vibrator vibrator(Context context) {
    return context.getSystemService(Vibrator.class);
  }

  static boolean isAvailable(Context context) {
    Vibrator vibrator = vibrator(context);
    return vibrator != null && vibrator.hasVibrator();
  }

  static void play(View view, String kind) {
    int feedback = feedback(kind);
    if (feedback != NONE) {
      view.performHapticFeedback(feedback);
    } else {
      play(view.getContext(), pattern(kind));
    }
  }

  private static int feedback(String kind) {
    boolean hasMeanings = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R;
    switch (kind) {
      case "selection":
        return HapticFeedbackConstants.CLOCK_TICK;
      case "light":
        return HapticFeedbackConstants.VIRTUAL_KEY;
      case "heavy":
        return HapticFeedbackConstants.LONG_PRESS;
      case "success":
        return hasMeanings ? HapticFeedbackConstants.CONFIRM : NONE;
      case "error":
        return hasMeanings ? HapticFeedbackConstants.REJECT : NONE;
      default:
        return NONE;
    }
  }

  private static long[] pattern(String kind) {
    switch (kind) {
      case "success":
        return SUCCESS;
      case "error":
        return ERROR;
      default:
        return WARNING;
    }
  }

  private static void play(Context context, long[] pattern) {
    if (!isAvailable(context)) {
      return;
    }
    VibrationEffect effect = VibrationEffect.createWaveform(pattern, -1);
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
      vibrator(context)
          .vibrate(effect, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH));
    } else {
      vibrator(context)
          .vibrate(
              effect,
              new AudioAttributes.Builder()
                  .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                  .build());
    }
  }
}

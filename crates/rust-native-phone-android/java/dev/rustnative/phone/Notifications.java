package dev.rustnative.phone;

import android.Manifest;
import android.app.AlarmManager;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.util.Log;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.app.NotificationCompat;
import androidx.core.app.NotificationManagerCompat;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Notifications that show at the right time, even when the app is closed. Android forgets its
 * alarms when the phone restarts, so they are also saved.
 */
public final class Notifications extends BroadcastReceiver {
  private static final int ASK = 0x5252;
  private static final String CHANNEL = "rnp_default";
  private static final String SAVED = "rnp_notifications";
  private static final String TIME = "time";

  /** What to show once the user has decided. This outlives the activity. */
  private static final List<Waiting> WAITING = new ArrayList<>();

  private static final class Waiting {
    final int token;
    final JSONObject about;

    Waiting(int token, JSONObject about) {
      this.token = token;
      this.about = about;
    }
  }

  static void show(AppCompatActivity activity, int token, String props, long time)
      throws JSONException {
    JSONObject about = new JSONObject(props).put(TIME, time);
    if (!isDeclared(activity)) {
      Log.e("rust", "set `notifications = true` under [package.metadata.phone] to show them");
      Native.reply(token, Native.FLAG, 0, null);
      return;
    }
    boolean mustAsk =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
            && activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED;
    if (!mustAsk) {
      finish(activity, new Waiting(token, about));
      return;
    }
    WAITING.add(new Waiting(token, about));
    if (WAITING.size() == 1) {
      activity.requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, ASK);
    }
  }

  private static boolean isDeclared(Context context) {
    try {
      String[] permissions =
          context
              .getPackageManager()
              .getPackageInfo(context.getPackageName(), PackageManager.GET_PERMISSIONS)
              .requestedPermissions;
      return permissions != null
          && Arrays.asList(permissions).contains("android.permission.POST_NOTIFICATIONS");
    } catch (PackageManager.NameNotFoundException impossible) {
      return false;
    }
  }

  static void decided(Context context, int request) {
    if (request != ASK) {
      return;
    }
    List<Waiting> ready = new ArrayList<>(WAITING);
    WAITING.clear();
    for (Waiting one : ready) {
      finish(context, one);
    }
  }

  private static void finish(Context context, Waiting one) {
    boolean allowed = NotificationManagerCompat.from(context).areNotificationsEnabled();
    if (allowed) {
      schedule(context, one.about);
    }
    Native.reply(one.token, Native.FLAG, allowed ? 1 : 0, null);
  }

  private static void schedule(Context context, JSONObject about) {
    String id = about.optString("id");
    long time = about.optLong(TIME);
    if (time <= System.currentTimeMillis()) {
      cancelAlarm(context, id);
      post(context, about);
      return;
    }
    saved(context).edit().putString(id, about.toString()).apply();
    context
        .getSystemService(AlarmManager.class)
        .setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, time, alarm(context, id));
  }

  static void cancel(Context context, String id) {
    cancelAlarm(context, id);
    NotificationManagerCompat.from(context).cancel(id, 0);
  }

  private static void cancelAlarm(Context context, String id) {
    saved(context).edit().remove(id).apply();
    context.getSystemService(AlarmManager.class).cancel(alarm(context, id));
  }

  private static SharedPreferences saved(Context context) {
    return context.getSharedPreferences(SAVED, Context.MODE_PRIVATE);
  }

  private static PendingIntent alarm(Context context, String id) {
    Intent intent = new Intent(context, Notifications.class);
    intent.setData(Uri.fromParts("notification", id, null));
    return PendingIntent.getBroadcast(
        context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
  }

  /** An alarm went off, or the phone started. */
  @Override
  public void onReceive(Context context, Intent intent) {
    if (Intent.ACTION_BOOT_COMPLETED.equals(intent.getAction())) {
      for (Object about : saved(context).getAll().values()) {
        restore(context, (String) about);
      }
    } else if (intent.getData() != null) {
      String id = intent.getData().getSchemeSpecificPart();
      String about = saved(context).getString(id, null);
      if (about != null) {
        restore(context, about);
      }
    }
  }

  private static void restore(Context context, String about) {
    try {
      schedule(context, new JSONObject(about));
    } catch (JSONException damaged) {
      Log.w("rust", "a saved notification can't be read", damaged);
    }
  }

  private static void post(Context context, JSONObject about) {
    NotificationManagerCompat manager = NotificationManagerCompat.from(context);
    if (!manager.areNotificationsEnabled()) {
      return;
    }
    context
        .getSystemService(NotificationManager.class)
        .createNotificationChannel(
            new NotificationChannel(
                CHANNEL, "Notifications", NotificationManager.IMPORTANCE_HIGH));
    String body = about.optString("body");
    NotificationCompat.Builder builder =
        new NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.rnp_notifications)
            .setContentTitle(about.optString("title"))
            .setContentIntent(open(context, about))
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_HIGH);
    if (!body.isEmpty()) {
      builder.setContentText(body);
      builder.setStyle(new NotificationCompat.BigTextStyle().bigText(body));
    }
    try {
      manager.notify(about.optString("id"), 0, builder.build());
    } catch (SecurityException refused) {
      Log.w("rust", "the user turned notifications off", refused);
    }
  }

  private static PendingIntent open(Context context, JSONObject about) {
    Intent intent = new Intent(context, PhoneActivity.class);
    if (about.isNull("link")) {
      intent.setAction(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
    } else {
      intent.setAction(Intent.ACTION_VIEW).setData(Uri.parse(about.optString("link")));
    }
    return PendingIntent.getActivity(
        context, 0, intent, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
  }
}

package dev.rustnative.phone;

import android.content.Intent;
import android.os.Bundle;
import androidx.activity.EdgeToEdge;
import androidx.appcompat.app.AppCompatActivity;
import com.google.android.material.color.DynamicColors;

/** The app's only activity. It shows whatever the Rust code describes. */
public final class PhoneActivity extends AppCompatActivity {
  private Host host;
  private boolean shown;

  @Override
  protected void onCreate(Bundle saved) {
    if (getResources().getBoolean(R.bool.rnp_dynamic_color)) {
      DynamicColors.applyToActivityIfAvailable(this);
    }
    EdgeToEdge.enable(this);
    super.onCreate(null);
    host = new Host(this);
    Native.start(host);
    if (saved == null) {
      openLink(getIntent());
    }
  }

  @Override
  protected void onNewIntent(Intent intent) {
    super.onNewIntent(intent);
    openLink(intent);
  }

  /** Android repeats the first intent when the app returns from the recents screen. */
  private static void openLink(Intent intent) {
    boolean repeated = (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0;
    if (Intent.ACTION_VIEW.equals(intent.getAction()) && !repeated) {
      Native.link(intent.getDataString());
    }
  }

  @Override
  @SuppressWarnings("deprecation") // See Photos.open.
  protected void onActivityResult(int request, int code, Intent data) {
    super.onActivityResult(request, code, data);
    Photos.result(this, request, code, data);
  }

  @Override
  public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
    super.onRequestPermissionsResult(request, permissions, results);
    Notifications.decided(this, request);
  }

  @Override
  protected void onStart() {
    super.onStart();
    if (shown) {
      Native.lifecycle(true);
    }
    shown = true;
  }

  @Override
  protected void onStop() {
    if (!isChangingConfigurations()) {
      Native.lifecycle(false);
    }
    super.onStop();
  }

  @Override
  protected void onDestroy() {
    host.close();
    super.onDestroy();
  }
}

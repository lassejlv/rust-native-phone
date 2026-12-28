package dev.rustnative.phone;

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

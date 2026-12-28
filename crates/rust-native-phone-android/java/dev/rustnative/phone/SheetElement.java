package dev.rustnative.phone;

import android.graphics.Color;
import android.os.Build;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import androidx.core.graphics.Insets;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.android.material.bottomsheet.BottomSheetBehavior;
import com.google.android.material.bottomsheet.BottomSheetDialog;
import com.google.android.material.bottomsheet.BottomSheetDragHandleView;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** A page in a Material bottom sheet. */
final class SheetElement extends Element {
  private final BottomSheetDialog dialog;
  private final PageView page;
  private final LinearLayout root;
  private boolean medium;
  private int keyboard;
  private boolean closed;

  SheetElement(Host host, int id) {
    super(host, id);
    dialog = new BottomSheetDialog(host.context());
    drawBehindBars(dialog.getWindow());
    page = new PageView(dialog.getContext());
    page.hasHandle = true;
    root =
        new LinearLayout(dialog.getContext()) {
          @Override
          public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
            WindowInsetsCompat all = WindowInsetsCompat.toWindowInsetsCompat(insets);
            int covered = all.getInsets(WindowInsetsCompat.Type.ime()).bottom;
            int bars = all.getInsets(WindowInsetsCompat.Type.systemBars()).bottom;
            keyboard = Math.max(0, covered - bars);
            resize();
            page.dispatchApplyWindowInsets(
                new WindowInsetsCompat.Builder(all)
                    .setInsets(WindowInsetsCompat.Type.systemBars(), Insets.NONE)
                    .setInsets(WindowInsetsCompat.Type.displayCutout(), Insets.NONE)
                    .setInsets(WindowInsetsCompat.Type.ime(), Insets.of(0, 0, 0, keyboard))
                    .build()
                    .toWindowInsets());
            return insets;
          }
        };
    root.setOrientation(LinearLayout.VERTICAL);
    root.addView(new BottomSheetDragHandleView(dialog.getContext()));
    root.addView(
        page, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
    dialog.setContentView(
        root, new ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, height()));
    dialog.getBehavior().setSkipCollapsed(true);
    dialog.setOnCancelListener(cancelled -> Native.send(id, Native.DISMISS));
  }

  /** Let the sheet's color reach the bottom of the screen. */
  private static void drawBehindBars(Window window) {
    WindowCompat.setDecorFitsSystemWindows(window, false);
    window.setNavigationBarColor(Color.TRANSPARENT);
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
      window.setNavigationBarContrastEnforced(false);
    }
  }

  private int height() {
    int screen = host.context().getResources().getDisplayMetrics().heightPixels;
    int large = screen - Palette.dp(host.context(), 24);
    return medium ? Math.min(large, screen / 2 + keyboard) : large;
  }

  private void resize() {
    ViewGroup.LayoutParams params = root.getLayoutParams();
    if (params != null && params.height != height()) {
      params.height = height();
      root.setLayoutParams(params);
    }
  }

  /** Open the sheet, or open it again if the app wants it to stay after the user closed it. */
  void show() {
    if (!closed && !dialog.isShowing()) {
      BottomSheetBehavior<FrameLayout> behavior = dialog.getBehavior();
      behavior.setState(BottomSheetBehavior.STATE_EXPANDED);
      dialog.show();
    }
  }

  @Override
  View view() {
    return null;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    medium = props.getString("detent").equals("medium");
    resize();
  }

  @Override
  void setChildren(List<Element> children) {
    page.setChildren(children);
    page.setBackgroundColor(Color.TRANSPARENT);
  }

  @Override
  void close() {
    closed = true;
    dialog.setOnCancelListener(null);
    dialog.dismiss();
  }
}

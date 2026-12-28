package dev.rustnative.phone;

import android.view.View;
import android.view.WindowInsets;
import android.widget.FrameLayout;
import androidx.transition.TransitionManager;
import com.google.android.material.transition.MaterialSharedAxis;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONObject;

/** A stack of screens. Only the last one is visible. */
final class NavigationElement extends Element {
  private final FrameLayout frame;
  private List<Element> screens = new ArrayList<>();

  NavigationElement(Host host, int id) {
    super(host, id);
    growth = "page";
    frame =
        new FrameLayout(host.context()) {
          @Override
          public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
            for (int i = 0; i < getChildCount(); i++) {
              getChildAt(i).dispatchApplyWindowInsets(insets);
            }
            return insets;
          }
        };
  }

  boolean canGoBack() {
    return screens.size() > 1 && host.isOpen(frame);
  }

  void goBack() {
    Native.send(id, Native.BACK);
  }

  @Override
  View view() {
    return frame;
  }

  @Override
  void apply(JSONObject props) {}

  @Override
  void setChildren(List<Element> children) {
    if (children.equals(screens)) {
      return;
    }
    if (!screens.isEmpty() && frame.isLaidOut()) {
      boolean forward = children.size() >= screens.size();
      TransitionManager.beginDelayedTransition(
          frame, new MaterialSharedAxis(MaterialSharedAxis.X, forward));
    }
    for (Element old : screens) {
      if (!children.contains(old)) {
        frame.removeView(old.view());
      }
    }
    for (int i = 0; i < children.size(); i++) {
      ScreenElement screen = (ScreenElement) children.get(i);
      if (screen.view().getParent() == null) {
        frame.addView(
            screen.view(),
            new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
      }
      screen.showBack(i > 0, this::goBack);
      screen.view().setVisibility(i == children.size() - 1 ? View.VISIBLE : View.GONE);
    }
    screens = new ArrayList<>(children);
  }
}

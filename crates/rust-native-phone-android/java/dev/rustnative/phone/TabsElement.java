package dev.rustnative.phone;

import android.view.Menu;
import android.view.MenuItem;
import android.view.View;
import android.view.WindowInsets;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.transition.TransitionManager;
import com.google.android.material.badge.BadgeDrawable;
import com.google.android.material.bottomnavigation.BottomNavigationView;
import com.google.android.material.navigation.NavigationBarView;
import com.google.android.material.transition.MaterialFadeThrough;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** Pages with a Material navigation bar. */
final class TabsElement extends Element {
  private final LinearLayout root;
  private final FrameLayout frame;
  private final BottomNavigationView bar;
  private List<Element> pages = new ArrayList<>();
  private int selected;
  private String items = "";
  private boolean applying;
  private boolean choosing;

  TabsElement(Host host, int id) {
    super(host, id);
    growth = "page";
    root =
        new LinearLayout(host.context()) {
          @Override
          public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
            boolean typing =
                WindowInsetsCompat.toWindowInsetsCompat(insets)
                    .isVisible(WindowInsetsCompat.Type.ime());
            bar.setVisibility(typing ? View.GONE : View.VISIBLE);
            bar.dispatchApplyWindowInsets(insets);
            WindowInsets inner = typing ? insets : PageView.without(insets, false, true);
            for (int i = 0; i < frame.getChildCount(); i++) {
              frame.getChildAt(i).dispatchApplyWindowInsets(inner);
            }
            return insets;
          }
        };
    root.setOrientation(LinearLayout.VERTICAL);
    frame = new FrameLayout(host.context());
    bar = new BottomNavigationView(host.context());
    root.addView(frame, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1));
    root.addView(
        bar,
        new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT));
    bar.setOnItemSelectedListener(
        item -> {
          if (applying) {
            return true;
          }
          choosing = true;
          Native.input(id, Native.CHANGE, Native.INDEX, item.getOrder(), null);
          choosing = false;
          return selected == item.getOrder();
        });
  }

  @Override
  View view() {
    return root;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    bar.setLabelVisibilityMode(
        props.getBoolean("labels")
            ? NavigationBarView.LABEL_VISIBILITY_LABELED
            : NavigationBarView.LABEL_VISIBILITY_UNLABELED);
    int next = props.getInt("selected");
    if (next != selected && frame.isLaidOut()) {
      TransitionManager.beginDelayedTransition(frame, new MaterialFadeThrough());
    }
    selected = next;
    show();
  }

  @Override
  void setChildren(List<Element> children) {
    for (Element old : pages) {
      if (!children.contains(old)) {
        frame.removeView(old.view());
      }
    }
    pages = new ArrayList<>(children);
    for (Element page : pages) {
      if (page.view().getParent() == null) {
        frame.addView(
            page.view(),
            new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
      }
    }
    show();
  }

  /** Remake the bar's items if their titles or icons changed. Remaking them clears the mark. */
  private void fillBar() {
    StringBuilder described = new StringBuilder();
    for (Element page : pages) {
      described.append(((PageElement) page).title).append('\n');
      described.append(((PageElement) page).icon).append('\n');
    }
    if (described.toString().equals(items)) {
      return;
    }
    items = described.toString();
    Menu menu = bar.getMenu();
    menu.clear();
    for (int i = 0; i < pages.size(); i++) {
      PageElement page = (PageElement) pages.get(i);
      MenuItem item = menu.add(Menu.NONE, i, i, page.title);
      item.setIcon(Palette.icon(host.context(), page.icon));
    }
  }

  /**
   * Bring badges and the visible page in line with the last description. While the user is
   * choosing a tab, the bar marks it by itself once the app has agreed.
   */
  void show() {
    applying = true;
    fillBar();
    for (int i = 0; i < pages.size(); i++) {
      PageElement page = (PageElement) pages.get(i);
      page.view().setVisibility(i == selected ? View.VISIBLE : View.GONE);
      if (page.badge.isEmpty()) {
        bar.removeBadge(i);
      } else {
        BadgeDrawable badge = bar.getOrCreateBadge(i);
        badge.setText(page.badge);
      }
    }
    if (!choosing && selected < pages.size() && bar.getSelectedItemId() != selected) {
      bar.setSelectedItemId(selected);
    }
    applying = false;
    if (root.isAttachedToWindow()) {
      ViewCompat.requestApplyInsets(root);
    }
  }
}

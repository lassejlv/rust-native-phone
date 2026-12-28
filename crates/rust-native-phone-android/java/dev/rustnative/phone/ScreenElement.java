package dev.rustnative.phone;

import android.text.SpannableString;
import android.text.Spanned;
import android.text.style.TypefaceSpan;
import android.view.Menu;
import android.view.MenuItem;
import android.view.View;
import android.view.WindowInsets;
import androidx.coordinatorlayout.widget.CoordinatorLayout;
import androidx.core.graphics.Insets;
import androidx.core.view.WindowInsetsCompat;
import com.google.android.material.R;
import com.google.android.material.appbar.AppBarLayout;
import com.google.android.material.appbar.CollapsingToolbarLayout;
import com.google.android.material.appbar.MaterialToolbar;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** A screen with a Material top app bar. */
final class ScreenElement extends Element {
  private final CoordinatorLayout root;
  private final AppBarLayout bar;
  private final PageView page;
  private MaterialToolbar toolbar;
  private CollapsingToolbarLayout collapsing;
  private boolean large;
  private boolean built;
  private boolean hasBack;
  private Runnable goBack;
  private String title = "";
  private List<ActionElement> actions = new ArrayList<>();

  ScreenElement(Host host, int id) {
    super(host, id);
    root =
        new CoordinatorLayout(host.context()) {
          @Override
          public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
            Insets sides =
                WindowInsetsCompat.toWindowInsetsCompat(insets)
                    .getInsets(
                        WindowInsetsCompat.Type.systemBars()
                            | WindowInsetsCompat.Type.displayCutout());
            bar.setPadding(sides.left, bar.getPaddingTop(), sides.right, 0);
            bar.dispatchApplyWindowInsets(insets);
            page.dispatchApplyWindowInsets(PageView.without(insets, true, false));
            return insets;
          }
        };
    bar = new AppBarLayout(host.context());
    bar.setFitsSystemWindows(true);
    page = new PageView(host.context());
    root.addView(
        bar,
        new CoordinatorLayout.LayoutParams(
            CoordinatorLayout.LayoutParams.MATCH_PARENT,
            CoordinatorLayout.LayoutParams.WRAP_CONTENT));
    CoordinatorLayout.LayoutParams content =
        new CoordinatorLayout.LayoutParams(
            CoordinatorLayout.LayoutParams.MATCH_PARENT,
            CoordinatorLayout.LayoutParams.MATCH_PARENT);
    content.setBehavior(new AppBarLayout.ScrollingViewBehavior());
    root.addView(page, content);
  }

  @Override
  View view() {
    return root;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    title = props.getString("title");
    boolean wantsLarge = props.getBoolean("large_title");
    if (!built || wantsLarge != large) {
      large = wantsLarge;
      build();
    }
    if (large) {
      collapsing.setTitle(title);
    } else {
      toolbar.setTitle(weighted(title));
    }
  }

  /** Text appearances can't change only the weight, so small titles carry it themselves. */
  private CharSequence weighted(String text) {
    if (host.titleWeight == null) {
      return text;
    }
    SpannableString styled = new SpannableString(text);
    styled.setSpan(
        new TypefaceSpan(Palette.typeface(host.titleWeight)),
        0,
        text.length(),
        Spanned.SPAN_INCLUSIVE_EXCLUSIVE);
    return styled;
  }

  private void build() {
    built = true;
    bar.removeAllViews();
    toolbar = new MaterialToolbar(host.context());
    int titleColor = Palette.color(host.context(), "primary");
    toolbar.setTitleTextColor(titleColor);
    int height = size(androidx.appcompat.R.attr.actionBarSize);
    if (large) {
      collapsing =
          new CollapsingToolbarLayout(
              host.context(), null, R.attr.collapsingToolbarLayoutMediumStyle);
      CollapsingToolbarLayout.LayoutParams pinned =
          new CollapsingToolbarLayout.LayoutParams(
              CollapsingToolbarLayout.LayoutParams.MATCH_PARENT, height);
      pinned.setCollapseMode(CollapsingToolbarLayout.LayoutParams.COLLAPSE_MODE_PIN);
      collapsing.addView(toolbar, pinned);
      bar.addView(
          collapsing,
          new AppBarLayout.LayoutParams(
              AppBarLayout.LayoutParams.MATCH_PARENT,
              size(R.attr.collapsingToolbarLayoutMediumSize)));
      collapsing.setExpandedTitleColor(titleColor);
      collapsing.setCollapsedTitleTextColor(titleColor);
      if (host.titleWeight != null) {
        collapsing.setExpandedTitleTypeface(Palette.typeface(host.titleWeight));
        collapsing.setCollapsedTitleTypeface(Palette.typeface(host.titleWeight));
      }
    } else {
      collapsing = null;
      AppBarLayout.LayoutParams fixed =
          new AppBarLayout.LayoutParams(AppBarLayout.LayoutParams.MATCH_PARENT, height);
      fixed.setScrollFlags(AppBarLayout.LayoutParams.SCROLL_FLAG_NO_SCROLL);
      bar.addView(toolbar, fixed);
    }
    toolbar.setNavigationOnClickListener(pressed -> goBack.run());
    showBack(hasBack, goBack);
    showActions(actions);
    match();
  }

  private int size(int attr) {
    android.util.TypedValue value = new android.util.TypedValue();
    host.context().getTheme().resolveAttribute(attr, value, true);
    return android.util.TypedValue.complexToDimensionPixelSize(
        value.data, host.context().getResources().getDisplayMetrics());
  }

  /** Give the bar the page's color, and let a large title shrink only when the page can scroll. */
  private void match() {
    bar.setLiftOnScroll(page.scrolls());
    bar.setBackgroundColor(page.background());
    if (collapsing == null) {
      return;
    }
    collapsing.setContentScrimColor(page.background());
    AppBarLayout.LayoutParams params = (AppBarLayout.LayoutParams) collapsing.getLayoutParams();
    params.setScrollFlags(
        page.scrolls()
            ? AppBarLayout.LayoutParams.SCROLL_FLAG_SCROLL
                | AppBarLayout.LayoutParams.SCROLL_FLAG_EXIT_UNTIL_COLLAPSED
                | AppBarLayout.LayoutParams.SCROLL_FLAG_SNAP
            : AppBarLayout.LayoutParams.SCROLL_FLAG_NO_SCROLL);
    collapsing.setLayoutParams(params);
  }

  void showBack(boolean show, Runnable back) {
    hasBack = show;
    goBack = back;
    if (toolbar == null) {
      return;
    }
    if (show) {
      toolbar.setNavigationIcon(Palette.icon(host.context(), "rnp_arrow_back"));
      toolbar.setNavigationContentDescription(androidx.appcompat.R.string.abc_action_bar_up_description);
    } else {
      toolbar.setNavigationIcon(null);
    }
  }

  @Override
  void setChildren(List<Element> children) {
    List<Element> content = new ArrayList<>();
    List<ActionElement> found = new ArrayList<>();
    for (Element child : children) {
      if (child instanceof ActionElement) {
        found.add((ActionElement) child);
        ((ActionElement) child).screen = this;
      } else {
        content.add(child);
      }
    }
    page.setChildren(content);
    showActions(found);
    match();
  }

  void showActions(List<ActionElement> shown) {
    actions = shown;
    if (toolbar == null) {
      return;
    }
    Menu menu = toolbar.getMenu();
    menu.clear();
    for (ActionElement action : actions) {
      MenuItem item = menu.add(Menu.NONE, action.id, action.leading ? 0 : 1, action.title);
      item.setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS);
      if (action.icon != null) {
        item.setIcon(Palette.icon(host.context(), action.icon));
      }
      item.setEnabled(action.enabled);
      item.setOnMenuItemClickListener(
          pressed -> {
            Native.send(action.id, Native.PRESS);
            return true;
          });
    }
  }

  void refreshActions() {
    showActions(actions);
  }
}

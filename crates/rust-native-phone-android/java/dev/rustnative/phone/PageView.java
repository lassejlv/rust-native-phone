package dev.rustnative.phone;

import android.content.Context;
import android.view.View;
import android.view.WindowInsets;
import android.widget.FrameLayout;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.android.material.R;
import java.util.List;

/** A column that keeps clear of system bars and the keyboard, and lets lists scroll under them. */
final class PageView extends FrameLayout {
  private static final int PADDING = 16;
  private static final int SPACING = 12;

  private final StackLayout stack;
  private Element first;
  private Element last;
  private int padding;
  private WindowInsets insets;

  /** Whether a drag handle above the page already leaves some space. */
  boolean hasHandle;

  PageView(Context context) {
    super(context);
    stack = new StackLayout(context, false);
    addView(stack, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT));
    setBackgroundColor(Palette.attr(context, R.attr.colorSurface));
  }

  static boolean scrolls(Element element) {
    return element instanceof ListElement || element instanceof ScrollElement;
  }

  private static boolean fills(Element element) {
    return element instanceof NavigationElement || element instanceof TabsElement;
  }

  void setChildren(List<Element> children) {
    boolean plain = true;
    boolean grouped = false;
    for (Element child : children) {
      plain &= !scrolls(child) && !fills(child);
      grouped |= child instanceof ListElement;
    }
    first = children.isEmpty() ? null : children.get(0);
    last = children.isEmpty() ? null : children.get(children.size() - 1);
    padding = plain ? Palette.dp(getContext(), PADDING) : 0;
    stack.spacing = plain ? Palette.dp(getContext(), SPACING) : 0;
    setBackgroundColor(
        Palette.attr(getContext(), grouped ? R.attr.colorSurfaceContainer : R.attr.colorSurface));
    StackElement.arrange(stack, children);
    inset();
  }

  int background() {
    return ((android.graphics.drawable.ColorDrawable) getBackground()).getColor();
  }

  boolean scrolls() {
    return first != null && last != null && scrolls(last);
  }

  @Override
  protected void onAttachedToWindow() {
    super.onAttachedToWindow();
    ViewCompat.requestApplyInsets(this);
  }

  @Override
  public WindowInsets dispatchApplyWindowInsets(WindowInsets insets) {
    this.insets = insets;
    inset();
    return insets;
  }

  private void inset() {
    if (insets == null) {
      return;
    }
    WindowInsetsCompat all = WindowInsetsCompat.toWindowInsetsCompat(insets);
    androidx.core.graphics.Insets bars =
        all.getInsets(WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout());
    int keyboard = all.getInsets(WindowInsetsCompat.Type.ime()).bottom;

    boolean topFree = first != null && (scrolls(first) || fills(first));
    boolean bottomFree = last != null && (scrolls(last) || fills(last));
    int bottom = Math.max(bars.bottom, keyboard);
    int pageBottom = bottomFree ? (fills(last) ? 0 : keyboard) : bottom + padding;
    boolean wide = first != null && fills(first);
    stack.setPadding(
        (wide ? 0 : bars.left) + padding,
        topFree ? 0 : bars.top + (hasHandle ? 0 : padding),
        (wide ? 0 : bars.right) + padding,
        pageBottom);

    for (int i = 0; i < stack.getChildCount(); i++) {
      View child = stack.getChildAt(i);
      child.dispatchApplyWindowInsets(insets);
    }
    if (first == last && first != null && scrolls(first)) {
      insetScroll(first, bars.top, keyboard > 0 ? 0 : bars.bottom);
    } else {
      if (first != null && scrolls(first)) {
        insetScroll(first, bars.top, 0);
      }
      if (last != null && scrolls(last)) {
        insetScroll(last, 0, keyboard > 0 ? 0 : bars.bottom);
      }
    }
  }

  private static void insetScroll(Element element, int top, int bottom) {
    if (element instanceof ListElement) {
      ((ListElement) element).inset(top, bottom);
    } else {
      ((ScrollElement) element).inset(top, bottom);
    }
  }

  /** The same insets without some of the space that an ancestor already keeps clear. */
  static WindowInsets without(WindowInsets insets, boolean top, boolean bottom) {
    WindowInsetsCompat all = WindowInsetsCompat.toWindowInsetsCompat(insets);
    int types = WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout();
    androidx.core.graphics.Insets bars = all.getInsets(types);
    androidx.core.graphics.Insets rest =
        androidx.core.graphics.Insets.of(
            bars.left, top ? 0 : bars.top, bars.right, bottom ? 0 : bars.bottom);
    return new WindowInsetsCompat.Builder(all)
        .setInsets(WindowInsetsCompat.Type.systemBars(), rest)
        .setInsets(WindowInsetsCompat.Type.displayCutout(), androidx.core.graphics.Insets.NONE)
        .build()
        .toWindowInsets();
  }
}

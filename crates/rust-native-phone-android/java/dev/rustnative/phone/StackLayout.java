package dev.rustnative.phone;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;

/**
 * A column or row that shares spare space the way the iOS backend does: greedy children such as
 * spacers and fields take it, otherwise flexible ones such as text do, otherwise nobody does.
 */
final class StackLayout extends ViewGroup {
  static final class Params extends LayoutParams {
    String growth = "fixed";
    int fixedWidth = LayoutParams.WRAP_CONTENT;
    int fixedHeight = LayoutParams.WRAP_CONTENT;

    Params() {
      super(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT);
    }
  }

  private final boolean horizontal;
  int spacing;
  String align = "fill";

  StackLayout(Context context, boolean horizontal) {
    super(context);
    this.horizontal = horizontal;
    if (horizontal) {
      align = "center";
    }
  }

  @Override
  public boolean shouldDelayChildPressedState() {
    return false;
  }

  @Override
  protected LayoutParams generateDefaultLayoutParams() {
    return new Params();
  }

  @Override
  protected boolean checkLayoutParams(LayoutParams params) {
    return params instanceof Params;
  }

  @Override
  protected LayoutParams generateLayoutParams(LayoutParams params) {
    return new Params();
  }

  private static Params params(View child) {
    return (Params) child.getLayoutParams();
  }

  private int gaps() {
    int shown = 0;
    for (int i = 0; i < getChildCount(); i++) {
      if (getChildAt(i).getVisibility() != GONE) {
        shown++;
      }
    }
    return Math.max(0, shown - 1) * spacing;
  }

  /** Whether something inside wants all the height it can get. */
  boolean growsDown() {
    for (int i = 0; i < getChildCount(); i++) {
      if (getChildAt(i).getVisibility() != GONE && growsDown(getChildAt(i))) {
        return true;
      }
    }
    return false;
  }

  private boolean growsDown(View child) {
    Params params = params(child);
    if (params.fixedHeight >= 0) {
      return false;
    }
    if (child instanceof StackLayout) {
      return !((StackLayout) child).horizontal && ((StackLayout) child).growsDown();
    }
    return !horizontal && (params.growth.equals("page") || params.growth.equals("spacer"));
  }

  @Override
  protected void onMeasure(int widthSpec, int heightSpec) {
    if (horizontal) {
      measureRow(widthSpec, heightSpec);
    } else {
      measureColumn(widthSpec, heightSpec);
    }
  }

  private static int crossSpec(int spec, int padding, int fixed, boolean stretch) {
    if (fixed >= 0) {
      return MeasureSpec.makeMeasureSpec(fixed, MeasureSpec.EXACTLY);
    }
    int size = Math.max(0, MeasureSpec.getSize(spec) - padding);
    int mode = MeasureSpec.getMode(spec);
    if (mode == MeasureSpec.EXACTLY && !stretch) {
      mode = MeasureSpec.AT_MOST;
    }
    return MeasureSpec.makeMeasureSpec(size, mode);
  }

  private void measureColumn(int widthSpec, int heightSpec) {
    int across = getPaddingLeft() + getPaddingRight();
    int used = getPaddingTop() + getPaddingBottom() + gaps();
    boolean bounded = MeasureSpec.getMode(heightSpec) != MeasureSpec.UNSPECIFIED;
    boolean exact = MeasureSpec.getMode(heightSpec) == MeasureSpec.EXACTLY;
    int available = MeasureSpec.getSize(heightSpec);
    int widest = 0;
    int growers = 0;

    for (int i = 0; i < getChildCount(); i++) {
      View child = getChildAt(i);
      if (child.getVisibility() == GONE) {
        continue;
      }
      if (exact && growsDown(child)) {
        growers++;
        continue;
      }
      Params params = params(child);
      int room = Math.max(0, available - used);
      int height =
          params.fixedHeight >= 0
              ? MeasureSpec.makeMeasureSpec(params.fixedHeight, MeasureSpec.EXACTLY)
              : MeasureSpec.makeMeasureSpec(
                  bounded ? room : 0, bounded ? MeasureSpec.AT_MOST : MeasureSpec.UNSPECIFIED);
      child.measure(crossSpec(widthSpec, across, params.fixedWidth, align.equals("fill")), height);
      used += child.getMeasuredHeight();
      widest = Math.max(widest, child.getMeasuredWidth());
    }

    int spare = Math.max(0, available - used);
    for (int i = 0; i < getChildCount(); i++) {
      View child = getChildAt(i);
      if (child.getVisibility() == GONE || !exact || !growsDown(child)) {
        continue;
      }
      int share = spare / growers;
      spare -= share;
      growers--;
      Params params = params(child);
      child.measure(
          crossSpec(widthSpec, across, params.fixedWidth, align.equals("fill")),
          MeasureSpec.makeMeasureSpec(share, MeasureSpec.EXACTLY));
      used += share;
      widest = Math.max(widest, child.getMeasuredWidth());
    }
    setMeasuredDimension(
        resolveSize(widest + across, widthSpec),
        resolveSize(Math.max(used, getSuggestedMinimumHeight()), heightSpec));
  }

  private void measureRow(int widthSpec, int heightSpec) {
    int across = getPaddingTop() + getPaddingBottom();
    int used = getPaddingLeft() + getPaddingRight() + gaps();
    boolean bounded = MeasureSpec.getMode(widthSpec) != MeasureSpec.UNSPECIFIED;
    int available = MeasureSpec.getSize(widthSpec);
    boolean[] grows = growers(MeasureSpec.getMode(widthSpec) == MeasureSpec.EXACTLY);
    int growers = 0;
    for (boolean grower : grows) {
      growers += grower ? 1 : 0;
    }

    int tallest = 0;
    for (int turn = 0; turn < 3; turn++) {
      for (int i = 0; i < getChildCount(); i++) {
        View child = getChildAt(i);
        Params params = params(child);
        int childTurn = grows[i] ? 2 : isFlexible(child) ? 1 : 0;
        if (child.getVisibility() == GONE || childTurn != turn) {
          continue;
        }
        int room = Math.max(0, available - used);
        int width;
        if (params.fixedWidth >= 0) {
          width = MeasureSpec.makeMeasureSpec(params.fixedWidth, MeasureSpec.EXACTLY);
        } else if (grows[i]) {
          width = MeasureSpec.makeMeasureSpec(room / growers, MeasureSpec.EXACTLY);
          growers--;
        } else {
          width =
              MeasureSpec.makeMeasureSpec(
                  bounded ? room : 0, bounded ? MeasureSpec.AT_MOST : MeasureSpec.UNSPECIFIED);
        }
        child.measure(
            width, crossSpec(heightSpec, across, params.fixedHeight, align.equals("fill")));
        used += child.getMeasuredWidth();
        tallest = Math.max(tallest, child.getMeasuredHeight());
      }
    }
    setMeasuredDimension(
        resolveSize(used, widthSpec),
        resolveSize(Math.max(tallest + across, getSuggestedMinimumHeight()), heightSpec));
  }

  private static boolean isFlexible(View child) {
    return params(child).fixedWidth < 0 && params(child).growth.equals("flexible");
  }

  /** Which children share the spare width: spacers, else lists, else fields, else the first text. */
  private boolean[] growers(boolean hasSpare) {
    boolean[] grows = new boolean[getChildCount()];
    if (!hasSpare) {
      return grows;
    }
    for (String kind : new String[] {"spacer", "page", "fill", "flexible"}) {
      boolean found = false;
      for (int i = 0; i < getChildCount(); i++) {
        View child = getChildAt(i);
        boolean matches =
            child.getVisibility() != GONE
                && params(child).fixedWidth < 0
                && params(child).growth.equals(kind);
        grows[i] = matches && !(found && kind.equals("flexible"));
        found |= matches;
      }
      if (found) {
        return grows;
      }
    }
    return grows;
  }

  @Override
  protected void onLayout(boolean changed, int l, int t, int r, int b) {
    boolean mirrored = getLayoutDirection() == LAYOUT_DIRECTION_RTL;
    int position = horizontal ? getPaddingStart() : getPaddingTop();
    for (int i = 0; i < getChildCount(); i++) {
      View child = getChildAt(i);
      if (child.getVisibility() == GONE) {
        continue;
      }
      int width = child.getMeasuredWidth();
      int height = child.getMeasuredHeight();
      if (horizontal) {
        int top = getPaddingTop() + offset(getHeight() - getPaddingTop() - getPaddingBottom(), height);
        int left = mirrored ? getWidth() - position - width : position;
        child.layout(left, top, left + width, top + height);
        position += width + spacing;
      } else {
        int inner = getWidth() - getPaddingLeft() - getPaddingRight();
        int shift = offset(inner, width);
        int left = getPaddingLeft() + (mirrored ? inner - width - shift : shift);
        child.layout(left, position, left + width, position + height);
        position += height + spacing;
      }
    }
  }

  private int offset(int available, int size) {
    switch (align) {
      case "center":
        return (available - size) / 2;
      case "end":
        return available - size;
      default:
        return 0;
    }
  }
}

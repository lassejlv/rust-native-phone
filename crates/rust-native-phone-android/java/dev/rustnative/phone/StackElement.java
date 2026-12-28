package dev.rustnative.phone;

import android.graphics.Outline;
import android.graphics.drawable.GradientDrawable;
import android.view.View;
import android.view.ViewOutlineProvider;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** A column or row. */
final class StackElement extends Element {
  private final StackLayout stack;

  StackElement(Host host, int id, boolean horizontal) {
    super(host, id);
    stack = new StackLayout(host.context(), horizontal);
  }

  @Override
  View view() {
    return stack;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    applyStack(stack, props);
    applySurface(host, id, stack, props);
  }

  @Override
  void setChildren(List<Element> children) {
    growth = "fixed";
    for (Element child : children) {
      if (!child.growth.equals("fixed")) {
        growth = "flexible";
      }
    }
    arrange(stack, children);
    if (stack.getParent() instanceof StackLayout) {
      placeIn((StackLayout) stack.getParent());
    }
  }

  static void applyStack(StackLayout stack, JSONObject props) throws JSONException {
    JSONObject padding = props.getJSONObject("padding");
    stack.spacing = Palette.dp(stack.getContext(), props.getDouble("spacing"));
    stack.align = props.getString("align");
    stack.setPaddingRelative(
        Palette.dp(stack.getContext(), padding.getDouble("start")),
        Palette.dp(stack.getContext(), padding.getDouble("top")),
        Palette.dp(stack.getContext(), padding.getDouble("end")),
        Palette.dp(stack.getContext(), padding.getDouble("bottom")));
    stack.requestLayout();
  }

  static void applySurface(Host host, int id, View view, JSONObject props) throws JSONException {
    float radius = Palette.dp(view.getContext(), props.getDouble("radius"));
    if (props.isNull("background")) {
      view.setBackground(null);
    } else {
      GradientDrawable fill = new GradientDrawable();
      fill.setColor(Palette.color(view.getContext(), props.getString("background")));
      fill.setCornerRadius(radius);
      view.setBackground(fill);
    }
    clip(view, radius);
    boolean tappable = props.getBoolean("tappable");
    boolean holdable = props.getBoolean("holdable");
    view.setForeground(tappable || holdable ? Palette.ripple(view) : null);
    view.setOnClickListener(tappable ? pressed -> Native.send(id, Native.PRESS) : null);
    view.setClickable(tappable);
    Native.hold(view, id, holdable);
  }

  static void clip(View view, float radius) {
    view.setOutlineProvider(
        new ViewOutlineProvider() {
          @Override
          public void getOutline(View clipped, Outline outline) {
            outline.setRoundRect(0, 0, clipped.getWidth(), clipped.getHeight(), radius);
          }
        });
    view.setClipToOutline(radius > 0);
  }

  /** Show exactly these children in order, touching only what differs. */
  static void arrange(StackLayout stack, List<Element> children) {
    for (int i = stack.getChildCount() - 1; i >= 0; i--) {
      View old = stack.getChildAt(i);
      boolean kept = false;
      for (Element child : children) {
        kept |= child.view() == old;
      }
      if (!kept) {
        stack.removeViewAt(i);
      }
    }
    for (int i = 0; i < children.size(); i++) {
      Element child = children.get(i);
      View view = child.view();
      if (stack.getChildAt(i) != view) {
        Element.detach(view);
        stack.addView(view, i);
      }
      child.placeIn(stack);
    }
  }
}

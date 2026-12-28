package dev.rustnative.phone;

import android.view.View;
import android.view.ViewGroup;
import androidx.core.widget.NestedScrollView;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** A column that scrolls. */
final class ScrollElement extends Element {
  private final NestedScrollView scroll;
  private final StackLayout stack;

  ScrollElement(Host host, int id) {
    super(host, id);
    growth = "fill";
    scroll = new NestedScrollView(host.context());
    scroll.setClipToPadding(false);
    scroll.setFillViewport(true);
    stack = new StackLayout(host.context(), false);
    scroll.addView(
        stack,
        new ViewGroup.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
  }

  void inset(int top, int bottom) {
    scroll.setPadding(0, top, 0, bottom);
  }

  @Override
  View view() {
    return scroll;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    StackElement.applyStack(stack, props);
    StackElement.applySurface(host, id, scroll, props);
  }

  @Override
  void setChildren(List<Element> children) {
    StackElement.arrange(stack, children);
  }
}

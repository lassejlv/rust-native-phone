package dev.rustnative.phone;

import android.view.View;
import android.view.ViewGroup;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** The native side of one element in the Rust view tree. */
abstract class Element {
  final Host host;
  final int id;

  /**
   * How the element takes spare space. {@code page} and {@code spacer} grow both ways, {@code fill}
   * and {@code flexible} only sideways, and {@code fixed} not at all.
   */
  String growth = "fixed";

  Element(Host host, int id) {
    this.host = host;
    this.id = id;
  }

  /** The view to put in the parent, or null if the parent draws this element itself. */
  abstract View view();

  /** Change only what differs from {@code props}. */
  abstract void apply(JSONObject props) throws JSONException;

  void setChildren(List<Element> children) {}

  /** The element is no longer described. */
  void close() {}

  void focus() {}

  /** In pixels, or {@code WRAP_CONTENT}. */
  int width = ViewGroup.LayoutParams.WRAP_CONTENT;

  int height = ViewGroup.LayoutParams.WRAP_CONTENT;

  /** Apply the settings every element has. */
  final void applyCommon(JSONObject common) throws JSONException {
    View view = view();
    if (view == null) {
      return;
    }
    if (!common.isNull("accessibility")) {
      view.setContentDescription(common.getString("accessibility"));
    }
    width = size(common, "width");
    height = size(common, "height");
    if (view.getParent() instanceof StackLayout) {
      placeIn((StackLayout) view.getParent());
    }
  }

  private int size(JSONObject common, String side) throws JSONException {
    return common.isNull(side)
        ? ViewGroup.LayoutParams.WRAP_CONTENT
        : Palette.dp(host.context(), common.getDouble(side));
  }

  final void placeIn(StackLayout stack) {
    StackLayout.Params params = (StackLayout.Params) view().getLayoutParams();
    params.growth = growth;
    params.fixedWidth = width;
    params.fixedHeight = height;
    stack.requestLayout();
  }

  static void detach(View view) {
    if (view.getParent() instanceof ViewGroup) {
      ((ViewGroup) view.getParent()).removeView(view);
    }
  }
}

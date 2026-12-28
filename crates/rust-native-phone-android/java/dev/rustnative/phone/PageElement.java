package dev.rustnative.phone;

import android.view.View;
import java.util.List;
import org.json.JSONObject;

/** The window or the page behind a tab. */
final class PageElement extends Element {
  final PageView page;
  String title = "";
  String icon = "";
  String badge = "";

  PageElement(Host host, int id) {
    super(host, id);
    growth = "page";
    page = new PageView(host.context());
  }

  @Override
  View view() {
    return page;
  }

  @Override
  void apply(JSONObject props) {
    title = props.optString("title");
    icon = props.optString("icon");
    badge = props.optString("badge");
  }

  @Override
  void setChildren(List<Element> children) {
    page.setChildren(children);
  }
}

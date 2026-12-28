package dev.rustnative.phone;

import android.view.View;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** A group of rows. The list draws its titles. */
final class SectionElement extends Element {
  String header = "";
  String footer = "";

  SectionElement(Host host, int id) {
    super(host, id);
  }

  @Override
  View view() {
    return null;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    header = props.getString("header");
    footer = props.getString("footer");
  }

  @Override
  void setChildren(List<Element> children) {}
}

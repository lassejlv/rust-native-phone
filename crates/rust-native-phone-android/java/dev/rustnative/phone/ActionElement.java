package dev.rustnative.phone;

import android.view.View;
import org.json.JSONException;
import org.json.JSONObject;

/** A button in a screen's bar. The screen draws it. */
final class ActionElement extends Element {
  ScreenElement screen;
  String title = "";
  String icon;
  boolean leading;
  boolean enabled = true;

  ActionElement(Host host, int id) {
    super(host, id);
  }

  @Override
  View view() {
    return null;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    title = props.getString("title");
    icon = props.isNull("icon") ? null : props.getString("icon");
    leading = props.getString("side").equals("start");
    enabled = props.getBoolean("enabled");
    if (screen != null) {
      screen.refreshActions();
    }
  }
}

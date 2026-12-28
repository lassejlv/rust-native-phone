package dev.rustnative.phone;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.ImageView;
import androidx.core.view.ViewCompat;
import com.google.android.material.R;
import com.google.android.material.button.MaterialButton;
import com.google.android.material.listitem.ListItemCardView;
import com.google.android.material.listitem.ListItemLayout;
import com.google.android.material.listitem.ListItemRevealLayout;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** A Material list item with the actions behind it. */
final class RowElement extends Element {
  private final ListItemLayout root;
  private final ListItemCardView card;
  private final StackLayout content;
  private final List<Integer> accessibilityActions = new ArrayList<>();
  private ImageView chevron;
  private ListItemRevealLayout reveal;
  private String swipes = "";

  RowElement(Host host, int id) {
    super(host, id);
    Context context = host.context();
    root = new ListItemLayout(context);
    card = new ListItemCardView(context, null, R.attr.listItemCardViewSegmentedStyle);
    content = new StackLayout(context, true);
    content.spacing = Palette.dp(context, 12);
    content.setMinimumHeight(Palette.dp(context, 40));
    card.addView(
        content,
        new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.WRAP_CONTENT,
            Gravity.CENTER_VERTICAL));
    card.setCardBackgroundColor(Palette.attr(context, R.attr.colorSurfaceBright));
    card.setSwipeEnabled(false);
    root.addView(
        card,
        new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT));
  }

  /** Round the corners that face the end of the group. */
  void place(int position, int count) {
    root.updateAppearance(position, count);
  }

  @Override
  View view() {
    return root;
  }

  @Override
  void apply(JSONObject props) throws JSONException {
    boolean tappable = props.getBoolean("tappable");
    card.setOnClickListener(tappable ? pressed -> Native.send(id, Native.PRESS) : null);
    card.setClickable(tappable);
    Native.hold(card, id, props.getBoolean("holdable"));
    showChevron(props.getBoolean("chevron"));
    JSONArray actions = props.getJSONArray("swipes");
    if (!actions.toString().equals(swipes)) {
      swipes = actions.toString();
      showSwipes(actions);
    }
  }

  private void showChevron(boolean show) {
    if (show && chevron == null) {
      chevron = new ImageView(host.context());
      chevron.setImageDrawable(Palette.icon(host.context(), "rnp_chevron_right"));
      chevron.setColorFilter(Palette.color(host.context(), "secondary"));
      content.addView(chevron);
    } else if (!show && chevron != null) {
      content.removeView(chevron);
      chevron = null;
    }
  }

  private void showSwipes(JSONArray actions) throws JSONException {
    if (reveal != null) {
      root.removeView(reveal);
      reveal = null;
    }
    for (int action : accessibilityActions) {
      ViewCompat.removeAccessibilityAction(card, action);
    }
    accessibilityActions.clear();
    card.setSwipeEnabled(actions.length() > 0);
    if (actions.length() == 0) {
      return;
    }
    Context context = host.context();
    reveal = new ListItemRevealLayout(context);
    for (int i = actions.length() - 1; i >= 0; i--) {
      JSONObject action = actions.getJSONObject(i);
      int slot = Native.SWIPE + i;
      boolean destructive = action.getString("role").equals("destructive");
      MaterialButton button = new MaterialButton(context, null, R.attr.materialButtonStyle);
      button.setText(action.getString("title"));
      button.setInsetTop(0);
      button.setInsetBottom(0);
      if (destructive) {
        button.setBackgroundColor(Palette.color(context, "destructive"));
        button.setTextColor(Palette.attr(context, R.attr.colorOnError));
      }
      button.setOnClickListener(
          pressed -> {
            root.setSwipeState(ListItemCardView.STATE_CLOSED, Gravity.END);
            Native.send(id, slot);
          });
      reveal.addView(button);
      button.getLayoutParams().height = ViewGroup.LayoutParams.MATCH_PARENT;
      accessibilityActions.add(
          ViewCompat.addAccessibilityAction(
              card,
              action.getString("title"),
              (view, arguments) -> {
                Native.send(id, slot);
                return true;
              }));
    }
    root.addView(
        reveal,
        new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.WRAP_CONTENT,
            FrameLayout.LayoutParams.MATCH_PARENT,
            Gravity.END));
  }

  @Override
  void setChildren(List<Element> children) {
    if (chevron != null) {
      content.removeView(chevron);
    }
    StackElement.arrange(content, children);
    if (chevron != null) {
      content.addView(chevron);
    }
  }
}

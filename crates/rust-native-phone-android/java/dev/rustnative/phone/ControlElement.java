package dev.rustnative.phone;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Paint;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.Menu;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.TextView;
import androidx.appcompat.widget.PopupMenu;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.android.material.R;
import com.google.android.material.button.MaterialButton;
import com.google.android.material.button.MaterialButtonToggleGroup;
import com.google.android.material.datepicker.MaterialDatePicker;
import com.google.android.material.divider.MaterialDivider;
import com.google.android.material.materialswitch.MaterialSwitch;
import com.google.android.material.progressindicator.CircularProgressIndicator;
import com.google.android.material.progressindicator.LinearProgressIndicator;
import com.google.android.material.slider.Slider;
import com.google.android.material.textfield.TextInputEditText;
import com.google.android.material.textfield.TextInputLayout;
import java.io.IOException;
import java.io.InputStream;
import java.text.DateFormat;
import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.TimeZone;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Elements without children. */
abstract class ControlElement extends Element {
  ControlElement(Host host, int id, String growth) {
    super(host, id);
    this.growth = growth;
  }

  static Element create(Host host, int id, String kind, boolean inRow) {
    switch (kind) {
      case "label":
        return new LabelControl(host, id);
      case "icon":
        return new IconControl(host, id);
      case "image":
        return new ImageControl(host, id);
      case "button":
        return new ButtonControl(host, id);
      case "text_field":
        return new FieldControl(host, id, inRow, false);
      case "text_area":
        return new FieldControl(host, id, inRow, true);
      case "toggle":
        return new ToggleControl(host, id);
      case "slider":
        return new SliderControl(host, id);
      case "picker":
        return new PickerControl(host, id);
      case "date_picker":
        return new DateControl(host, id);
      case "progress":
        return new ProgressControl(host, id);
      case "divider":
        return new PlainControl(host, id, new MaterialDivider(host.context()), "fixed");
      case "native":
        return new PlainControl(host, id, new FrameLayout(host.context()), "flexible");
      default:
        return new PlainControl(host, id, new Gap(host.context()), "spacer");
    }
  }

  /** Takes no space of its own, where a plain view would take all it is offered. */
  private static final class Gap extends View {
    Gap(Context context) {
      super(context);
    }

    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
      setMeasuredDimension(resolveSize(0, widthSpec), resolveSize(0, heightSpec));
    }
  }

  /** A view without settings, or a frame around one made by app code. */
  static final class PlainControl extends ControlElement {
    private final View view;

    PlainControl(Host host, int id, View view, String growth) {
      super(host, id, growth);
      this.view = view;
    }

    void fill(View content) {
      ((FrameLayout) view)
          .addView(
              content,
              new FrameLayout.LayoutParams(
                  FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
    }

    @Override
    View view() {
      return view;
    }

    @Override
    void apply(JSONObject props) {}
  }

  private static final class LabelControl extends ControlElement {
    private final TextView label;

    LabelControl(Host host, int id) {
      super(host, id, "flexible");
      label = new TextView(host.context());
    }

    @Override
    View view() {
      return label;
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      Palette.textStyle(
          label,
          props.getString("style"),
          props.isNull("weight") ? null : props.getString("weight"));
      label.setTextColor(Palette.color(host.context(), props.getString("color")));
      String text = props.getString("text");
      if (!label.getText().toString().equals(text)) {
        label.setText(text);
      }
      int lines = props.getInt("lines");
      label.setMaxLines(lines == 0 ? Integer.MAX_VALUE : lines);
      label.setEllipsize(lines == 0 ? null : android.text.TextUtils.TruncateAt.END);
      String align = props.getString("align");
      label.setGravity(
          align.equals("center")
              ? Gravity.CENTER_HORIZONTAL
              : align.equals("end") ? Gravity.END : Gravity.START);
      int struck = Paint.STRIKE_THRU_TEXT_FLAG;
      label.setPaintFlags(
          props.getBoolean("strikethrough")
              ? label.getPaintFlags() | struck
              : label.getPaintFlags() & ~struck);
    }
  }

  private static final class IconControl extends ControlElement {
    private final FrameLayout frame;
    private final ImageView image;

    IconControl(Host host, int id) {
      super(host, id, "fixed");
      frame = new FrameLayout(host.context());
      image = new ImageView(host.context());
      frame.addView(image, new FrameLayout.LayoutParams(0, 0, Gravity.CENTER));
    }

    @Override
    View view() {
      return frame;
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      int size = Palette.dp(host.context(), props.getDouble("size"));
      image.setLayoutParams(new FrameLayout.LayoutParams(size, size, Gravity.CENTER));
      image.setImageDrawable(Palette.icon(host.context(), props.getString("icon")));
      image.setColorFilter(Palette.color(host.context(), props.getString("color")));
    }
  }

  private static final class ImageControl extends ControlElement {
    private final ImageView image;
    private String asset = "";

    ImageControl(Host host, int id) {
      super(host, id, "fixed");
      image = new ImageView(host.context());
      image.setAdjustViewBounds(true);
    }

    @Override
    View view() {
      return image;
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      String next = props.getString("asset");
      if (!next.equals(asset)) {
        asset = next;
        image.setImageBitmap(load(next));
      }
      image.setScaleType(
          props.getString("fit").equals("cover")
              ? ImageView.ScaleType.CENTER_CROP
              : ImageView.ScaleType.FIT_CENTER);
      StackElement.clip(image, Palette.dp(host.context(), props.getDouble("radius")));
    }

    private Bitmap load(String path) {
      try (InputStream file = host.context().getAssets().open(path)) {
        return BitmapFactory.decodeStream(file);
      } catch (IOException missing) {
        return null;
      }
    }
  }

  private static final class ButtonControl extends ControlElement {
    private final FrameLayout frame;
    private MaterialButton button;
    private int style;

    ButtonControl(Host host, int id) {
      super(host, id, "fixed");
      frame = new FrameLayout(host.context());
    }

    @Override
    View view() {
      return frame;
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      String title = props.getString("title");
      boolean iconOnly = title.isEmpty();
      String look = props.getString("style");
      int next = attr(look, iconOnly);
      if (button == null || next != style) {
        style = next;
        frame.removeAllViews();
        button = new MaterialButton(host.context(), null, style);
        button.setOnClickListener(pressed -> Native.send(id, Native.PRESS));
        if (!iconOnly && !look.equals("plain")) {
          button.setMinHeight(Palette.dp(host.context(), 52));
          button.setInsetTop(0);
          button.setInsetBottom(0);
        }
        frame.addView(
            button,
            new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT));
      }
      button.setText(title);
      if (props.isNull("icon")) {
        button.setIcon(null);
      } else {
        button.setIcon(Palette.icon(host.context(), props.getString("icon")));
        button.setIconGravity(MaterialButton.ICON_GRAVITY_TEXT_START);
      }
      button.setContentDescription(frame.getContentDescription());
      button.setEnabled(props.getBoolean("enabled"));
      if (props.getString("role").equals("destructive")) {
        int red = Palette.color(host.context(), "destructive");
        if (look.equals("filled")) {
          button.setBackgroundTintList(ColorStateList.valueOf(red));
          button.setTextColor(Palette.attr(host.context(), R.attr.colorOnError));
        } else {
          button.setTextColor(red);
          button.setIconTint(ColorStateList.valueOf(red));
        }
      }
    }

    private static int attr(String look, boolean iconOnly) {
      switch (look) {
        case "tonal":
          return iconOnly ? R.attr.materialIconButtonFilledTonalStyle : R.attr.materialButtonTonalStyle;
        case "plain":
          return iconOnly ? R.attr.materialIconButtonStyle : androidx.appcompat.R.attr.borderlessButtonStyle;
        case "outlined":
          return iconOnly ? R.attr.materialIconButtonOutlinedStyle : R.attr.materialButtonOutlinedStyle;
        default:
          return iconOnly ? R.attr.materialIconButtonFilledStyle : R.attr.materialButtonStyle;
      }
    }
  }

  private static final class FieldControl extends ControlElement {
    private final boolean multiline;
    private final TextInputLayout box;
    private final EditText field;
    private boolean applying;
    private boolean submits;

    FieldControl(Host host, int id, boolean inRow, boolean multiline) {
      super(host, id, "fill");
      this.multiline = multiline;
      Context context = host.context();
      if (inRow) {
        box = null;
        field = new EditText(context);
        field.setBackground(null);
        field.setPadding(0, 0, 0, 0);
        Palette.textStyle(field, "body", null);
      } else {
        box = new TextInputLayout(context, null, R.attr.textInputOutlinedStyle);
        float radius = Palette.dp(context, 14);
        box.setBoxCornerRadii(radius, radius, radius, radius);
        field = new TextInputEditText(box.getContext());
        box.addView(field);
      }
      field.addTextChangedListener(
          new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable text) {
              if (!applying) {
                Native.input(id, Native.CHANGE, Native.TEXT, 0, text.toString());
              }
            }
          });
      field.setOnEditorActionListener(
          (view, action, event) -> {
            if (multiline) {
              return false;
            }
            if (submits) {
              Native.send(id, Native.SUBMIT);
            } else {
              hideKeyboard(field);
            }
            return true;
          });
    }

    @Override
    View view() {
      return box == null ? field : box;
    }

    @Override
    void focus() {
      field.requestFocus();
      field.post(() -> ViewCompat.getWindowInsetsController(field).show(WindowInsetsCompat.Type.ime()));
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      applying = true;
      String text = props.getString("text");
      if (!field.getText().toString().equals(text)) {
        field.setText(text);
        field.setSelection(text.length());
      }
      String hint = props.getString("placeholder");
      if (box == null) {
        field.setHint(hint);
      } else {
        box.setHint(hint);
      }
      if (multiline) {
        setInputType(
            InputType.TYPE_CLASS_TEXT
                | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        field.setMinLines(4);
        field.setGravity(Gravity.TOP | Gravity.START);
      } else {
        submits = props.getBoolean("submits");
        boolean secure = props.getBoolean("secure");
        setInputType(inputType(props.getString("keyboard"), secure));
        field.setImeOptions(EditorInfo.IME_ACTION_DONE);
        field.setEnabled(props.getBoolean("enabled"));
        if (box != null) {
          int mode =
              secure ? TextInputLayout.END_ICON_PASSWORD_TOGGLE : TextInputLayout.END_ICON_NONE;
          if (box.getEndIconMode() != mode) {
            box.setEndIconMode(mode);
          }
        }
      }
      applying = false;
    }

    private void setInputType(int type) {
      if (field.getInputType() != type) {
        field.setInputType(type);
      }
    }

    private static int inputType(String keyboard, boolean secure) {
      if (secure) {
        return InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD;
      }
      switch (keyboard) {
        case "number":
          return InputType.TYPE_CLASS_NUMBER;
        case "decimal":
          return InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_FLAG_DECIMAL;
        case "email":
          return InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS;
        case "phone":
          return InputType.TYPE_CLASS_PHONE;
        case "url":
          return InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI;
        default:
          return InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
      }
    }
  }

  static void hideKeyboard(View view) {
    ViewCompat.getWindowInsetsController(view).hide(WindowInsetsCompat.Type.ime());
    view.clearFocus();
  }

  private static final class ToggleControl extends ControlElement {
    private final MaterialSwitch toggle;
    private boolean applying;

    ToggleControl(Host host, int id) {
      super(host, id, "flexible");
      toggle = new MaterialSwitch(host.context());
      Palette.textStyle(toggle, "body", null);
      toggle.setTextColor(Palette.color(host.context(), "primary"));
      toggle.setOnCheckedChangeListener(
          (view, on) -> {
            if (!applying) {
              Native.input(id, Native.CHANGE, Native.BOOL, on ? 1 : 0, null);
            }
          });
    }

    @Override
    View view() {
      return toggle;
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      applying = true;
      String title = props.getString("title");
      growth = title.isEmpty() ? "fixed" : "flexible";
      toggle.setText(title);
      toggle.setChecked(props.getBoolean("on"));
      toggle.setEnabled(props.getBoolean("enabled"));
      applying = false;
    }
  }

  private static final class SliderControl extends ControlElement {
    private final Slider slider;

    SliderControl(Host host, int id) {
      super(host, id, "fill");
      slider = new Slider(host.context());
      slider.addOnChangeListener(
          (view, value, byUser) -> {
            if (byUser) {
              Native.input(id, Native.CHANGE, Native.NUMBER, value, null);
            }
          });
    }

    @Override
    View view() {
      return slider;
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      float min = (float) props.getDouble("min");
      float max = (float) props.getDouble("max");
      float step = (float) props.getDouble("step");
      float value = (float) props.getDouble("value");
      if (step > 0) {
        value = min + Math.round((value - min) / step) * step;
      }
      slider.setStepSize(0);
      slider.setValueFrom(min);
      slider.setValueTo(max);
      slider.setValue(Math.max(min, Math.min(max, value)));
      slider.setStepSize(step);
    }
  }

  /** A title on one side and a control on the other. */
  private abstract static class TitledControl extends ControlElement {
    final StackLayout row;
    final TextView title;

    TitledControl(Host host, int id) {
      super(host, id, "flexible");
      row = new StackLayout(host.context(), true);
      row.spacing = Palette.dp(host.context(), 12);
      title = new TextView(host.context());
      Palette.textStyle(title, "body", null);
      title.setTextColor(Palette.color(host.context(), "primary"));
      add(title, "flexible");
    }

    void add(View view, String growth) {
      row.addView(view);
      ((StackLayout.Params) view.getLayoutParams()).growth = growth;
    }

    void setTitle(String text) {
      title.setText(text);
      title.setVisibility(text.isEmpty() ? View.GONE : View.VISIBLE);
    }

    MaterialButton menuButton() {
      MaterialButton button =
          new MaterialButton(
              host.context(), null, androidx.appcompat.R.attr.borderlessButtonStyle);
      button.setIcon(Palette.icon(host.context(), "rnp_arrow_drop_down"));
      button.setIconGravity(MaterialButton.ICON_GRAVITY_END);
      button.setPaddingRelative(button.getPaddingStart(), 0, 0, 0);
      return button;
    }

    @Override
    View view() {
      return row;
    }
  }

  private static final class PickerControl extends TitledControl {
    private final MaterialButton menu;
    private final MaterialButtonToggleGroup segments;
    private JSONArray options = new JSONArray();
    private boolean applying;

    PickerControl(Host host, int id) {
      super(host, id);
      menu = menuButton();
      menu.setOnClickListener(pressed -> open());
      add(menu, "fixed");
      segments = new MaterialButtonToggleGroup(host.context());
      segments.setSingleSelection(true);
      segments.setSelectionRequired(true);
      segments.addOnButtonCheckedListener(
          (group, button, on) -> {
            if (on && !applying) {
              int index = group.indexOfChild(group.findViewById(button));
              Native.input(id, Native.CHANGE, Native.INDEX, index, null);
            }
          });
      add(segments, "fill");
    }

    private void open() {
      PopupMenu popup = new PopupMenu(host.context(), menu, Gravity.END);
      for (int i = 0; i < options.length(); i++) {
        popup.getMenu().add(Menu.NONE, i, i, options.optString(i));
      }
      popup.setOnMenuItemClickListener(
          item -> {
            Native.input(id, Native.CHANGE, Native.INDEX, item.getItemId(), null);
            return true;
          });
      popup.show();
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      boolean segmented = props.getString("style").equals("segmented");
      JSONArray next = props.getJSONArray("options");
      int selected = props.getInt("selected");
      setTitle(segmented ? "" : props.getString("title"));
      menu.setVisibility(segmented ? View.GONE : View.VISIBLE);
      segments.setVisibility(segmented ? View.VISIBLE : View.GONE);
      menu.setText(next.optString(selected));
      menu.setContentDescription(props.getString("title") + ", " + next.optString(selected));
      applying = true;
      if (segmented && !next.toString().equals(options.toString())) {
        segments.removeAllViews();
        for (int i = 0; i < next.length(); i++) {
          MaterialButton button =
              new MaterialButton(host.context(), null, R.attr.materialButtonOutlinedStyle);
          button.setId(View.generateViewId());
          button.setText(next.getString(i));
          segments.addView(
              button,
              new MaterialButtonToggleGroup.LayoutParams(
                  0, MaterialButtonToggleGroup.LayoutParams.WRAP_CONTENT, 1));
        }
      }
      options = next;
      if (segmented && selected < segments.getChildCount()) {
        segments.check(segments.getChildAt(selected).getId());
      }
      applying = false;
    }
  }

  private static final class DateControl extends TitledControl {
    private final MaterialButton button;
    private final TimeZone utc = TimeZone.getTimeZone("UTC");
    private long date;

    DateControl(Host host, int id) {
      super(host, id);
      button = menuButton();
      button.setOnClickListener(pressed -> open());
      add(button, "fixed");
    }

    private void open() {
      MaterialDatePicker<Long> picker =
          MaterialDatePicker.Builder.datePicker()
              .setTitleText(title.getText())
              .setSelection(date)
              .build();
      picker.addOnPositiveButtonClickListener(
          chosen -> {
            Calendar day = new GregorianCalendar(utc);
            day.setTimeInMillis(chosen);
            int packed =
                day.get(Calendar.YEAR) * 10000
                    + (day.get(Calendar.MONTH) + 1) * 100
                    + day.get(Calendar.DAY_OF_MONTH);
            Native.input(id, Native.CHANGE, Native.DATE, packed, null);
          });
      picker.show(host.activity().getSupportFragmentManager(), "date");
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      setTitle(props.getString("title"));
      JSONObject parts = props.getJSONObject("date");
      Calendar day = new GregorianCalendar(utc);
      day.clear();
      day.set(parts.getInt("year"), parts.getInt("month") - 1, parts.getInt("day"));
      date = day.getTimeInMillis();
      DateFormat format = DateFormat.getDateInstance(DateFormat.MEDIUM);
      format.setTimeZone(utc);
      button.setText(format.format(new Date(date)));
    }
  }

  private static final class ProgressControl extends ControlElement {
    private static final int STEPS = 1000;

    private final FrameLayout frame;
    private final LinearProgressIndicator bar;
    private final CircularProgressIndicator spinner;

    ProgressControl(Host host, int id) {
      super(host, id, "fill");
      frame = new FrameLayout(host.context());
      bar = new LinearProgressIndicator(host.context());
      bar.setMax(STEPS);
      spinner = new CircularProgressIndicator(host.context());
      spinner.setIndeterminate(true);
      spinner.setIndicatorSize(Palette.dp(host.context(), 28));
      frame.addView(
          bar,
          new FrameLayout.LayoutParams(
              FrameLayout.LayoutParams.MATCH_PARENT,
              FrameLayout.LayoutParams.WRAP_CONTENT,
              Gravity.CENTER));
      frame.addView(
          spinner,
          new FrameLayout.LayoutParams(
              FrameLayout.LayoutParams.WRAP_CONTENT,
              FrameLayout.LayoutParams.WRAP_CONTENT,
              Gravity.CENTER));
    }

    @Override
    View view() {
      return frame;
    }

    @Override
    void apply(JSONObject props) throws JSONException {
      boolean unknown = props.isNull("value");
      bar.setVisibility(unknown ? View.GONE : View.VISIBLE);
      spinner.setVisibility(unknown ? View.VISIBLE : View.GONE);
      growth = unknown ? "fixed" : "fill";
      if (!unknown) {
        bar.setProgressCompat((int) (props.getDouble("value") * STEPS), bar.isLaidOut());
      }
    }
  }
}

package dev.rustnative.phone;

import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Toast;
import androidx.activity.OnBackPressedCallback;
import androidx.appcompat.app.AlertDialog;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import com.google.android.material.dialog.MaterialAlertDialogBuilder;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.GeneralSecurityException;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Carries out what the Rust code asks for. Rust calls every method on the main thread. */
final class Host {
  private static final Handler MAIN = new Handler(Looper.getMainLooper());
  static final ExecutorService NETWORK = Executors.newCachedThreadPool();
  private static final int ROOT = 1;

  private final AppCompatActivity activity;
  private final android.util.SparseArray<Element> elements = new android.util.SparseArray<>();
  private final Set<ListElement> changedLists = new LinkedHashSet<>();
  private final List<SheetElement> sheets = new ArrayList<>();
  private final List<AlertDialog> dialogs = new ArrayList<>();
  private final OnBackPressedCallback back;
  private boolean closed;
  String titleWeight;

  Host(AppCompatActivity activity) {
    this.activity = activity;
    back =
        new OnBackPressedCallback(false) {
          @Override
          public void handleOnBackPressed() {
            NavigationElement navigation = backTarget();
            if (navigation != null) {
              navigation.goBack();
            }
          }
        };
    activity.getOnBackPressedDispatcher().addCallback(activity, back);
  }

  Context context() {
    return activity;
  }

  AppCompatActivity activity() {
    return activity;
  }

  Element get(int id) {
    return elements.get(id);
  }

  /**
   * Whether a view is on the open page of every tab around it. Unlike {@link View#isShown}, this
   * also works while the activity is being made and nothing is on the screen yet.
   */
  boolean isOpen(View view) {
    View root = elements.get(ROOT).view();
    for (View part = view; part.getVisibility() == View.VISIBLE; part = (View) part.getParent()) {
      if (part == root) {
        return true;
      }
      if (!(part.getParent() instanceof View)) {
        return false;
      }
    }
    return false;
  }

  private NavigationElement backTarget() {
    for (int i = elements.size() - 1; i >= 0; i--) {
      Element element = elements.valueAt(i);
      if (element instanceof NavigationElement && ((NavigationElement) element).canGoBack()) {
        return (NavigationElement) element;
      }
    }
    return null;
  }

  void configure(String weight) {
    titleWeight = weight;
  }

  void create(int id, String props, boolean inRow) throws JSONException {
    JSONObject node = new JSONObject(props);
    Element element = make(id, node.getJSONObject("element").getString("kind"), inRow);
    elements.put(id, element);
    if (id == ROOT) {
      activity.setContentView(
          element.view(),
          new ViewGroup.LayoutParams(
              ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }
    apply(element, node);
  }

  private Element make(int id, String kind, boolean inRow) {
    switch (kind) {
      case "root":
      case "tab":
        return new PageElement(this, id);
      case "column":
        return new StackElement(this, id, false);
      case "row":
        return new StackElement(this, id, true);
      case "scroll":
        return new ScrollElement(this, id);
      case "list":
        return new ListElement(this, id);
      case "section":
        return new SectionElement(this, id);
      case "list_row":
        return new RowElement(this, id);
      case "navigation":
        return new NavigationElement(this, id);
      case "screen":
        return new ScreenElement(this, id);
      case "action":
        return new ActionElement(this, id);
      case "tabs":
        return new TabsElement(this, id);
      case "sheet":
        return new SheetElement(this, id);
      default:
        return ControlElement.create(this, id, kind, inRow);
    }
  }

  private static void apply(Element element, JSONObject node) throws JSONException {
    element.applyCommon(node.getJSONObject("common"));
    element.apply(node.getJSONObject("element"));
  }

  void update(int id, String props, int parent) throws JSONException {
    Element element = elements.get(id);
    if (element == null) {
      return;
    }
    apply(element, new JSONObject(props));
    Element container = elements.get(parent);
    if (element instanceof PageElement && container instanceof TabsElement) {
      ((TabsElement) container).show();
    } else if (element instanceof SectionElement && container instanceof ListElement) {
      changedLists.add((ListElement) container);
    } else if (element instanceof SheetElement) {
      ((SheetElement) element).show();
    }
  }

  void children(int id, int[] ids) {
    Element element = elements.get(id);
    if (element == null) {
      return;
    }
    List<Element> shown = new ArrayList<>();
    for (int child : ids) {
      Element found = elements.get(child);
      if (found instanceof SheetElement) {
        if (!sheets.contains(found)) {
          sheets.add((SheetElement) found);
        }
      } else if (found != null) {
        shown.add(found);
      }
    }
    element.setChildren(shown);
  }

  void sections(int id, int[] flat) {
    Element element = elements.get(id);
    if (element instanceof ListElement) {
      ((ListElement) element).setSections(flat);
      changedLists.add((ListElement) element);
    }
  }

  void attach(int id, View view) {
    Element element = elements.get(id);
    if (element instanceof ControlElement.PlainControl) {
      ((ControlElement.PlainControl) element).fill(view);
    }
  }

  void remove(int id) {
    Element element = elements.get(id);
    elements.remove(id);
    if (element == null) {
      return;
    }
    element.close();
    if (element instanceof ListElement) {
      changedLists.remove(element);
    } else if (element instanceof SheetElement) {
      sheets.remove(element);
    }
  }

  void commit() {
    List<ListElement> lists = new ArrayList<>(changedLists);
    changedLists.clear();
    for (ListElement list : lists) {
      list.commit();
    }
    for (SheetElement sheet : sheets) {
      sheet.show();
    }
    back.setEnabled(backTarget() != null);
  }

  void focus(int id) {
    Element element = elements.get(id);
    if (element != null) {
      element.view().post(element::focus);
    }
  }

  /** The activity is going away. The app's state lives on in Rust. */
  void close() {
    closed = true;
    for (SheetElement sheet : sheets) {
      sheet.close();
    }
    for (AlertDialog dialog : dialogs) {
      dialog.setOnCancelListener(null);
      dialog.dismiss();
    }
  }

  void wake() {
    MAIN.post(Native::wake);
  }

  void dialog(int token, String props) throws JSONException {
    JSONObject dialog = new JSONObject(props);
    JSONArray choices = dialog.getJSONArray("choices");
    MaterialAlertDialogBuilder builder =
        new MaterialAlertDialogBuilder(activity).setTitle(dialog.getString("title"));
    String message = dialog.getString("message");
    if (!message.isEmpty()) {
      builder.setMessage(message);
    }
    String cancel = dialog.getString("cancel");
    boolean fits = choices.length() <= 2;
    if (choices.length() == 0) {
      builder.setPositiveButton(cancel, (shown, which) -> shown.cancel());
    } else {
      builder.setNegativeButton(cancel, (shown, which) -> shown.cancel());
    }
    if (fits && choices.length() > 0) {
      builder.setPositiveButton(title(choices, 0), (shown, which) -> pick(token, 0));
    }
    if (choices.length() == 2) {
      builder.setNeutralButton(title(choices, 1), (shown, which) -> pick(token, 1));
    }
    if (!fits) {
      CharSequence[] titles = new CharSequence[choices.length()];
      for (int i = 0; i < titles.length; i++) {
        titles[i] = title(choices, i);
      }
      builder.setItems(titles, (shown, which) -> pick(token, which));
    }
    AlertDialog shown = builder.create();
    dialogs.add(shown);
    shown.setOnCancelListener(gone -> Native.reply(token, Native.CANCELLED, 0, null));
    shown.setOnDismissListener(gone -> dialogs.remove(shown));
    shown.show();
    int red = Palette.color(activity, "destructive");
    if (fits && isDestructive(choices, 0)) {
      shown.getButton(AlertDialog.BUTTON_POSITIVE).setTextColor(red);
    }
    if (choices.length() == 2 && isDestructive(choices, 1)) {
      shown.getButton(AlertDialog.BUTTON_NEUTRAL).setTextColor(red);
    }
  }

  private static void pick(int token, int index) {
    Native.reply(token, Native.PICKED, index, null);
  }

  private static String title(JSONArray choices, int index) throws JSONException {
    return choices.getJSONObject(index).getString("title");
  }

  private static boolean isDestructive(JSONArray choices, int index) {
    JSONObject choice = choices.optJSONObject(index);
    return choice != null && choice.optString("role").equals("destructive");
  }

  void haptic(String kind) {
    Haptics.play(activity.getWindow().getDecorView(), kind);
  }

  private ClipboardManager clipboard() {
    return (ClipboardManager) activity.getSystemService(Context.CLIPBOARD_SERVICE);
  }

  void copy(String text) {
    clipboard().setPrimaryClip(ClipData.newPlainText(null, text));
  }

  String paste() {
    ClipData clip = clipboard().getPrimaryClip();
    if (clip == null || clip.getItemCount() == 0) {
      return null;
    }
    CharSequence text = clip.getItemAt(0).coerceToText(activity);
    return text == null ? null : text.toString();
  }

  boolean openUrl(String url) {
    try {
      activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
      return true;
    } catch (ActivityNotFoundException | SecurityException refused) {
      return false;
    }
  }

  void share(String text) {
    Intent send = new Intent(Intent.ACTION_SEND);
    send.setType("text/plain");
    send.putExtra(Intent.EXTRA_TEXT, text);
    activity.startActivity(Intent.createChooser(send, null));
  }

  void notify(int token, String props, long time) throws JSONException {
    Notifications.show(activity, token, props, time);
  }

  void cancelNotification(String id) {
    Notifications.cancel(activity, id);
  }

  void pickPhoto(int token) {
    Photos.pick(activity, token);
  }

  void takePhoto(int token) {
    Photos.take(activity, token);
  }

  /** The app's own folder, which stays when the app closes. */
  String folder() {
    return activity.getFilesDir().getPath();
  }

  void after(int token, long delay) {
    MAIN.postDelayed(() -> Native.reply(token, Native.DONE, 0, null), delay);
  }

  void hideKeyboard() {
    View focused = activity.getCurrentFocus();
    if (focused != null) {
      ControlElement.hideKeyboard(focused);
    } else {
      WindowCompat.getInsetsController(activity.getWindow(), activity.getWindow().getDecorView())
          .hide(WindowInsetsCompat.Type.ime());
    }
  }

  void toast(String text) {
    Toast.makeText(activity, text, Toast.LENGTH_SHORT).show();
  }

  void fetch(
      int token, String method, String url, String[] headers, byte[] body, int timeout) {
    NETWORK.execute(
        () -> {
          try {
            HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
            connection.setConnectTimeout(timeout);
            connection.setReadTimeout(timeout);
            connection.setRequestMethod(method);
            for (int i = 0; i + 1 < headers.length; i += 2) {
              connection.setRequestProperty(headers[i], headers[i + 1]);
            }
            if (body.length > 0) {
              connection.setDoOutput(true);
              try (OutputStream out = connection.getOutputStream()) {
                out.write(body);
              }
            }
            int status = connection.getResponseCode();
            InputStream in =
                status >= 400 ? connection.getErrorStream() : connection.getInputStream();
            byte[] answer = in == null ? new byte[0] : read(in);
            connection.disconnect();
            MAIN.post(() -> Native.response(token, status, answer, null));
          } catch (IOException | RuntimeException failure) {
            String reason = failure.getMessage() == null ? failure.toString() : failure.getMessage();
            MAIN.post(() -> Native.response(token, 0, new byte[0], reason));
          }
        });
  }

  static byte[] read(InputStream in) throws IOException {
    try (InputStream source = in) {
      ByteArrayOutputStream out = new ByteArrayOutputStream();
      byte[] chunk = new byte[16 * 1024];
      for (int count = source.read(chunk); count >= 0; count = source.read(chunk)) {
        out.write(chunk, 0, count);
      }
      return out.toByteArray();
    }
  }

  private SharedPreferences preferences() {
    return activity.getSharedPreferences("app", Context.MODE_PRIVATE);
  }

  String load(String key) {
    return preferences().getString(key, null);
  }

  void save(String key, String value) {
    preferences().edit().putString(key, value).apply();
  }

  void forget(String key) {
    preferences().edit().remove(key).apply();
  }

  String loadSecret(String key) throws GeneralSecurityException, IOException {
    return Secrets.load(activity, key);
  }

  void saveSecret(String key, String value) throws GeneralSecurityException, IOException {
    Secrets.save(activity, key, value);
  }

  void forgetSecret(String key) {
    Secrets.forget(activity, key);
  }

  String device(int part) {
    switch (part) {
      case 0:
        return Build.VERSION.RELEASE;
      case 1:
        return Build.MODEL;
      case 2:
        return Locale.getDefault().toLanguageTag();
      default:
        return String.valueOf(Haptics.isAvailable(activity));
    }
  }
}

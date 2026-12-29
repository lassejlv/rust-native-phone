package dev.rustnative.phone;

import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.view.View;
import android.widget.ImageView;
import com.google.android.material.R;
import java.io.File;
import java.io.IOException;
import org.json.JSONException;
import org.json.JSONObject;

/** A picture from the app's assets, the web or a file. */
final class ImageElement extends ControlElement {
  private final ImageView image;

  /** What the view shows or waits for. */
  private String wanted = "";

  ImageElement(Host host, int id) {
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
    boolean cover = props.getString("fit").equals("cover");
    image.setScaleType(
        cover ? ImageView.ScaleType.CENTER_CROP : ImageView.ScaleType.FIT_CENTER);
    StackElement.clip(image, Palette.dp(host.context(), props.getDouble("radius")));
    int screen = host.context().getResources().getDisplayMetrics().widthPixels;
    Pictures.Frame frame = new Pictures.Frame(width, height, screen, cover);
    JSONObject source = props.getJSONObject("source");
    if (source.has("asset")) {
      String path = source.getString("asset");
      if (want("asset " + path)) {
        show(asset(path, frame));
      }
      return;
    }
    boolean isFile = source.has("file");
    String address = source.getString(isFile ? "file" : "web");
    // A file can change while its name stays the same.
    long changed = isFile ? new File(address).lastModified() : 0;
    String name = frame + " " + changed + " " + address;
    if (!want(name)) {
      return;
    }
    Bitmap kept = Pictures.kept(name);
    show(kept);
    if (kept == null) {
      image.setBackgroundColor(Palette.attr(host.context(), R.attr.colorSurfaceContainerHighest));
      Pictures.load(
          name,
          isFile
              ? () -> ImageDecoder.createSource(new File(address))
              : () -> Pictures.download(address),
          frame,
          this);
    }
  }

  /** Whether this is something new. */
  private boolean want(String name) {
    if (name.equals(wanted)) {
      return false;
    }
    Pictures.forget(wanted, this);
    wanted = name;
    return true;
  }

  private void show(Bitmap picture) {
    image.setImageBitmap(picture);
    image.setBackground(null);
  }

  /** A picture arrived, or didn't when it is null. */
  void receive(Bitmap picture) {
    if (picture == null) {
      // The next time the view changes or scrolls into sight tries again.
      wanted = "";
    } else {
      show(picture);
    }
  }

  @Override
  void close() {
    Pictures.forget(wanted, this);
  }

  private Bitmap asset(String path, Pictures.Frame frame) {
    try {
      return Pictures.decode(
          ImageDecoder.createSource(host.context().getAssets(), path), frame);
    } catch (IOException missing) {
      return null;
    }
  }
}

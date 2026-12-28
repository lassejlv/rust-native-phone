package dev.rustnative.phone;

import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.provider.MediaStore;
import androidx.activity.result.PickVisualMediaRequest;
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia;
import androidx.appcompat.app.AppCompatActivity;
import androidx.core.content.FileProvider;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.UUID;

/**
 * Photos from the user's library and camera. They become JPEG files without the place they were
 * taken, so an app doesn't share more than the user expects.
 */
final class Photos {
  private static final int PICK = 0x5250;
  private static final int TAKE = 0x5251;

  /** The longest side of a photo in pixels. */
  private static final int LONGEST = 4096;

  private static final int QUALITY = 90;

  /** Reasons that Rust knows by number. */
  private static final int FOUND = 0;

  private static final int CANCELLED = 1;
  private static final int NOT_ALLOWED = 2;
  private static final int NO_CAMERA = 3;
  private static final int FAILED = 4;

  private static final Handler MAIN = new Handler(Looper.getMainLooper());

  /** Who waits for a photo. This outlives the activity, which Android may remake meanwhile. */
  private static Integer waiting;

  /** Where the camera puts its photo. */
  private static File taken;

  private Photos() {}

  static void pick(AppCompatActivity activity, int token) {
    PickVisualMediaRequest images =
        new PickVisualMediaRequest.Builder()
            .setMediaType(PickVisualMedia.ImageOnly.INSTANCE)
            .build();
    expect(token);
    open(activity, new PickVisualMedia().createIntent(activity, images), PICK);
  }

  static void take(AppCompatActivity activity, int token) {
    expect(token);
    taken = new File(folder(activity, "camera"), UUID.randomUUID() + ".jpg");
    Uri target =
        FileProvider.getUriForFile(activity, activity.getPackageName() + ".rnp.camera", taken);
    Intent camera = new Intent(MediaStore.ACTION_IMAGE_CAPTURE);
    camera.putExtra(MediaStore.EXTRA_OUTPUT, target);
    camera.setClipData(ClipData.newRawUri(null, target));
    camera.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_READ_URI_PERMISSION);
    open(activity, camera, TAKE);
  }

  private static void expect(int token) {
    answer(stopWaiting(), CANCELLED, null);
    waiting = token;
  }

  private static Integer stopWaiting() {
    Integer token = waiting;
    waiting = null;
    return token;
  }

  @SuppressWarnings("deprecation") // The newer way loses the answer when Android remakes the activity.
  private static void open(AppCompatActivity activity, Intent intent, int request) {
    try {
      activity.startActivityForResult(intent, request);
    } catch (ActivityNotFoundException missing) {
      answer(stopWaiting(), request == TAKE ? NO_CAMERA : FAILED, "no app can show photos");
    } catch (SecurityException refused) {
      answer(stopWaiting(), NOT_ALLOWED, null);
    }
  }

  static void result(Context context, int request, int code, Intent data) {
    if (request != PICK && request != TAKE) {
      return;
    }
    Integer token = stopWaiting();
    Context app = context.getApplicationContext();
    File original = request == TAKE ? taken : null;
    Uri photo =
        request == PICK
            ? new PickVisualMedia().parseResult(code, data)
            : code == AppCompatActivity.RESULT_OK && original != null
                ? Uri.fromFile(original)
                : null;
    if (photo == null) {
      delete(original);
      answer(token, CANCELLED, null);
      return;
    }
    Host.NETWORK.execute(
        () -> {
          int reason = FOUND;
          String text;
          try {
            text = save(app, photo).getPath();
          } catch (IOException | RuntimeException failure) {
            reason = FAILED;
            text = failure.toString();
          }
          delete(original);
          int found = reason;
          String about = text;
          MAIN.post(() -> answer(token, found, about));
        });
  }

  private static void delete(File file) {
    if (file != null) {
      file.delete();
    }
  }

  private static void answer(Integer token, int reason, String text) {
    if (token != null) {
      Native.reply(token, Native.PHOTO, reason, text);
    }
  }

  private static File save(Context context, Uri photo) throws IOException {
    Bitmap picture =
        ImageDecoder.decodeBitmap(
            ImageDecoder.createSource(context.getContentResolver(), photo),
            (decoder, info, source) -> {
              int across = info.getSize().getWidth();
              int down = info.getSize().getHeight();
              double shrink = Math.min(1, LONGEST / (double) Math.max(across, down));
              decoder.setTargetSize(
                  Math.max(1, (int) Math.round(across * shrink)),
                  Math.max(1, (int) Math.round(down * shrink)));
              decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
            });
    File file = new File(folder(context, "photos"), UUID.randomUUID() + ".jpg");
    try (OutputStream out = new FileOutputStream(file)) {
      picture.compress(Bitmap.CompressFormat.JPEG, QUALITY, out);
    } finally {
      picture.recycle();
    }
    return file;
  }

  /** A folder that Android empties when it needs the space. */
  private static File folder(Context context, String name) {
    File folder = new File(context.getCacheDir(), name);
    folder.mkdirs();
    return folder;
  }
}

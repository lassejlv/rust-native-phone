package dev.rustnative.phone;

import android.graphics.Bitmap;
import android.graphics.ImageDecoder;
import android.os.Handler;
import android.os.Looper;
import android.util.LruCache;
import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;

/**
 * Pictures from the web and from files. They load in the background, shrink to the size they are shown at and stay
 * in memory for the next time. Everything but the loading happens on the main thread.
 */
final class Pictures {
  private static final int TIMEOUT = 30_000;
  private static final int AT_ONCE = 6;
  private static final Handler MAIN = new Handler(Looper.getMainLooper());
  private static final ExecutorService LOADERS = Executors.newFixedThreadPool(AT_ONCE);
  private static final Map<String, Loading> LOADING = new HashMap<>();
  private static final LruCache<String, Bitmap> KEPT =
      new LruCache<String, Bitmap>((int) (Runtime.getRuntime().maxMemory() / 8)) {
        @Override
        protected int sizeOf(String name, Bitmap picture) {
          return picture.getAllocationByteCount();
        }
      };

  private Pictures() {}

  /** A picture on its way, and the elements that wait for it. */
  private static final class Loading {
    final List<ImageElement> waiting = new ArrayList<>();
    Future<?> work;
  }

  /** The space a picture gets, in pixels. A side the app didn't set is negative. */
  static final class Frame {
    private final int width;
    private final int height;
    private final int screen;
    private final boolean cover;

    Frame(int width, int height, int screen, boolean cover) {
      this.width = width;
      this.height = height;
      this.screen = screen;
      this.cover = cover;
    }

    /** How much smaller a picture can get without looking worse. Never more than 1. */
    private double shrinks(double across, double down) {
      double factor = (width < 0 ? screen : width) / across;
      if (height >= 0) {
        factor = cover ? Math.max(factor, height / down) : Math.min(factor, height / down);
      }
      return Math.min(1, factor);
    }

    @Override
    public String toString() {
      return width + "x" + height + (cover ? " cover" : " contain");
    }
  }

  static Bitmap kept(String name) {
    return KEPT.get(name);
  }

  static void load(String name, Origin origin, Frame frame, ImageElement element) {
    Loading same = LOADING.get(name);
    if (same != null) {
      same.waiting.add(element);
      return;
    }
    Loading loading = new Loading();
    loading.waiting.add(element);
    LOADING.put(name, loading);
    loading.work =
        LOADERS.submit(
            () -> {
              Bitmap picture = decode(origin, frame);
              MAIN.post(() -> finish(name, loading, picture));
            });
  }

  /** Stop waiting. A picture that nobody waits for doesn't start to load. */
  static void forget(String name, ImageElement element) {
    Loading loading = LOADING.get(name);
    if (loading != null && loading.waiting.remove(element) && loading.waiting.isEmpty()) {
      loading.work.cancel(false);
      LOADING.remove(name);
    }
  }

  private static void finish(String name, Loading loading, Bitmap picture) {
    if (picture != null) {
      KEPT.put(name, picture);
    }
    LOADING.remove(name, loading);
    for (ImageElement element : loading.waiting) {
      element.receive(picture);
    }
  }

  /** Something that can take a while to open. */
  interface Origin {
    ImageDecoder.Source open() throws IOException;
  }

  private static Bitmap decode(Origin origin, Frame frame) {
    try {
      return decode(origin.open(), frame);
    } catch (IOException | RuntimeException failure) {
      return null;
    }
  }

  static ImageDecoder.Source download(String address) throws IOException {
    HttpURLConnection connection = (HttpURLConnection) new URL(address).openConnection();
    connection.setConnectTimeout(TIMEOUT);
    connection.setReadTimeout(TIMEOUT);
    int status = connection.getResponseCode();
    if (status / 100 != 2) {
      connection.disconnect();
      throw new IOException("the server answered with status " + status);
    }
    return ImageDecoder.createSource(ByteBuffer.wrap(Host.read(connection.getInputStream())));
  }

  /**
   * Decode a picture at the size it is shown at. A photo from a camera would otherwise take around
   * 50 MB.
   */
  static Bitmap decode(ImageDecoder.Source source, Frame frame) throws IOException {
    return ImageDecoder.decodeBitmap(
        source,
        (decoder, info, from) -> {
          int across = info.getSize().getWidth();
          int down = info.getSize().getHeight();
          double factor = frame.shrinks(across, down);
          decoder.setTargetSize(
              Math.max(1, (int) Math.round(across * factor)),
              Math.max(1, (int) Math.round(down * factor)));
        });
  }
}

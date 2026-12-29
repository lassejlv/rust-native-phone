package dev.rustnative.phone;

/** Calls into the app's Rust code. Everything here runs on the main thread. */
final class Native {
  static final int PRESS = 0;
  static final int CHANGE = 1;
  static final int SUBMIT = 2;
  static final int DISMISS = 3;
  static final int BACK = 4;
  static final int REFRESH = 5;
  static final int LONG_PRESS = 6;
  static final int SWIPE = 16;

  static final int NONE = 0;
  static final int TEXT = 1;
  static final int BOOL = 2;
  static final int NUMBER = 3;
  static final int INDEX = 4;
  static final int DATE = 5;

  static final int DONE = 0;
  static final int CANCELLED = 1;
  static final int PICKED = 2;
  static final int READ = 3;
  static final int FLAG = 4;
  static final int PHOTO = 5;

  static {
    System.loadLibrary("app");
  }

  private Native() {}

  static native void start(Host host);

  static native void input(int id, int slot, int type, double number, String text);

  static native void mount(int id);

  static native void reply(int token, int kind, int index, String text);

  static native void response(int token, int status, byte[] body, String error);

  static native void lifecycle(boolean foreground);

  static native void link(String link);

  static native void wake();

  /** Make a view send an event when it is held down, or stop it from doing so. */
  static void hold(android.view.View view, int id, boolean enabled) {
    view.setOnLongClickListener(
        enabled
            ? held -> {
              send(id, LONG_PRESS);
              return true;
            }
            : null);
    view.setLongClickable(enabled);
  }

  static void send(int id, int slot) {
    input(id, slot, NONE, 0, null);
  }
}

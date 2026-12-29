# rust-native-phone

Write a phone app once in Rust. It gets UIKit controls on iOS and Material controls on Android, not drawings of them.

```rust
use rust_native_phone::{App, ButtonStyle, Commands, Haptic, View, android, ios, platform};

enum Msg {
    Add,
}

fn view(count: &u32, v: &mut View<Msg>) {
    v.label(format!("Count: {count}"));
    v.button("Add", Msg::Add).style(platform! {
        ios => ButtonStyle::Glass,
        android => ButtonStyle::Tonal,
    });
    ios! {
        v.label("Only iPhones get this line");
    }
    android! {
        v.label("Only Android phones get this line");
    }
}

fn update(count: &mut u32, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Add => {
            *count += 1;
            commands.haptic(Haptic::Light);
        }
    }
}

fn main() {
    rust_native_phone::run(App::new(0, view, update));
}
```

`view` describes the screen for a state. `update` changes the state after a tap, an edit or a finished request. Then only the native views that differ are changed.

## Start an app

```sh
cargo install --git https://github.com/lassejlv/rust-native-phone cargo-phone
cargo phone doctor
cargo phone new my-app
cd my-app
cargo phone run ios
cargo phone run android
```

`doctor` says what is missing without installing anything. On a Mac with Xcode, `cargo phone run ios` asks before downloading a missing runtime, creating a simulator or installing a Rust target. It opens the [selected simulator](docs/guide.md#running-on-an-ios-simulator) in Device Hub on Xcode 27 or Simulator on older versions.

Android needs the Android SDK, the NDK and a JDK (17 or later), which Android Studio includes. Gradle compiles the framework's Kotlin code without a separate Kotlin installation.

If you installed `cargo-phone` before the Android backend switched to Kotlin, rerun the install command above before building an updated app. Older versions of the CLI don't include Kotlin sources in the APK.

| Command | What it does |
| --- | --- |
| `cargo phone run` | Build, open on a phone or simulator, and show what the app prints |
| `cargo phone run --watch` | Do it again whenever a file changes |
| `cargo phone build` | Build for every platform this computer can build for |
| `cargo phone export ios` | Sign a distribution build and write an IPA locally |
| `cargo phone submit ios app.ipa` | Ask Apple to validate an IPA; add `--upload` to upload after validation |
| `cargo phone check` | Type-check for both platforms on any computer |
| `cargo phone devices` | List phones, simulators and emulators |

Apps are ordinary Cargo packages. The app bundle and the Gradle files are generated in `target/phone`, so there is no Xcode or Android project to keep.

## Code for one platform

`ios!`, `android!` and `platform!` pick code while compiling. Options that only one platform has don't exist in builds for the other: `ButtonStyle::Glass` in an Android build is a compile error. Dependencies can be for one platform too, with Cargo's own `[target.'cfg(target_os = "ios")'.dependencies]`.

If something is missing, show any `UIView` or `android.view.View` made from Rust with `v.native(…)`.

## Tests

`cargo test` runs apps without a phone:

```rust,ignore
let mut app = Tester::new(App::new(0, view, update));
app.tap("Add");
assert!(app.shows("Count: 1"));
```

## More

- [Guide](docs/guide.md): controls, screens and links, data from a server, commands, settings, security and limits
- [Today](examples/today): a small tasks app with a router, tabs, sheets, swipe actions and saved data
- [Journey](examples/journey): a trip planner with a sample timetable, a home screen widget and localized permission text
- [Gallery](examples/gallery): every control and phone feature

This is version 0.1, so expect the API to change.

## License

[MIT](LICENSE). The Android icons are Google's Material Symbols, which have [their own license](crates/rust-native-phone-android/NOTICE.md), Apache 2.0.

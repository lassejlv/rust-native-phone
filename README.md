# rust-native-phone

Write a phone app once in Rust. It gets real UIKit controls on iOS and real Material controls on Android.

```rust
use rust_native_phone::{App, ButtonStyle, Commands, View, android, ios, platform};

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
        v.label("Only compiled for iOS");
    }
    android! {
        v.label("Only compiled for Android");
    }
}

fn update(count: &mut u32, msg: Msg, _: &mut Commands<Msg>) {
    match msg {
        Msg::Add => *count += 1,
    }
}

fn main() {
    rust_native_phone::run(App::new(0, view, update));
}
```

## Try it

```sh
cargo install --git https://github.com/lassejlv/rust-native-phone cargo-phone
cargo phone doctor
cargo phone new my-app
cd my-app
cargo phone run ios
cargo phone run android
```

iOS needs a Mac with Xcode. Android needs the Android SDK, the NDK and Java 17 or later. There is no Xcode or Gradle project to look after.

This is an early version and still changing. The [Today](examples/today) app shows a small real app, and the [Gallery](examples/gallery) shows every control.

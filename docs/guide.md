# Guide

## Screens

| Call | What it shows |
| --- | --- |
| `v.column(\|v\| …)`, `v.row(\|v\| …)` | Children below or beside each other |
| `v.scroll(\|v\| …)` | A column that scrolls |
| `v.spacer()`, `v.divider()` | Spare space, a line |
| `v.label("Hi")` | Text, sized from the platform's type scale |
| `v.rich_label(\|text\| …)` | A label with several styles and inline links |
| `v.drawing(40.0, \|d\| …)` | Paths and shapes in a view 40 points tall |
| `v.icon(Icon::Star)` | A symbol |
| `v.image("photo.png")`, `v.image(&user.picture_url)` | A picture from the assets folder, the web or a file |
| `v.button("Save", Msg::Save)` | A button |
| `v.text_field(&s.name, Msg::Name)`, `v.text_area(…)` | Editable text |
| `v.toggle("Wi-Fi", s.on, Msg::On)` | A switch |
| `v.slider(s.volume, 0.0..=1.0, Msg::Volume)` | A slider |
| `v.picker("Size", ["S", "M"], s.size, Msg::Size)` | A menu, or `.segmented()` |
| `v.date_picker("Due", s.due, Msg::Due)` | The platform's calendar |
| `v.progress(0.4)`, `v.spinner()` | Progress |
| `v.list(\|list\| …)` | Grouped rows with swipe actions and pull to refresh |
| `v.router(&s.router, Msg::Back, \|route, nav\| …)` | A stack of screens with a bar and a way back |
| `v.tabs(s.tab, Msg::Tab, \|tabs\| …)` | Pages with a tab bar |
| `v.sheet(Msg::Close, \|v\| …)` | A page that slides over the app |
| `v.native(view)` | A view you made with the platform's toolkit |

Each call returns the element, so settings follow it: `v.label("Total").weight(Weight::Medium).color(Color::Secondary)`.

Controls show the state. If `update` ignores an edit, the old value comes back.

Events are messages too: `.on_tap(Msg::Open)` and `.on_long_press(Msg::Copy)` on rows, columns and list rows, `.on_submit(Msg::Save)` on text fields. To make an image or icon tappable, put it in a row with `.on_tap`.

A page without a list or scroll view gets padding and spacing by itself. With one, the list reaches the edges and the other elements need their own `.padding(16.0)`.

In a row, spacers take the spare width, then fields and sliders, then the first text.

### Lists

```rust,ignore
v.list(|list| {
    list.section("To do", |rows| {
        for task in &s.tasks {
            rows.row(task.id, |v| {
                v.label(&task.title);
            })
            .on_tap(Msg::Open(task.id))
            .swipe("Delete", Role::Destructive, Msg::Delete(task.id));
        }
    });
});
```

Give each row a key from the data, not its position, so it animates correctly. A row's native views are made when it first scrolls into sight. The `view` function still describes every row on every update. That took 1.4 ms for 5,000 rows on an iPhone simulator and about 8 ms on an Android emulator. For far longer lists, keep a window of the data in the state.

### Going between screens

List the places in your app and keep a `Router` in the state:

```rust,ignore
routes! {
    enum Route {
        Tasks => "/",
        Task { id: u64 } => "/tasks/{id}",
    }
}

struct State {
    router: Router<Route>,      // Router::new(Route::Tasks)
}
```

Show it with one screen for each route. A route without a screen is a compile error:

```rust,ignore
v.router(&s.router, Msg::Back, |route, nav| match route {
    Route::Tasks => {
        nav.screen("Tasks", |v| tasks(s, v)).large_title();
    }
    Route::Task { id } => {
        nav.screen("Task", |v| details(s, *id, v))
            .action(Action::new("Share").icon(Icon::Share), Msg::Share(*id));
    }
});
```

Move around in `update`. `Msg::Back` arrives after the back button or gesture:

```rust,ignore
Msg::Open(id) => s.router.push(Route::Task { id }),
Msg::Back => { s.router.back(); }
```

`replace` swaps the current place, `home` goes all the way back, and `retain` closes the places of something that was deleted. Give each tab that has screens of its own a router.

`v.navigation(Msg::Back, |nav| …)` does the same without routes, for a couple of fixed screens.

### Links

Set `scheme = "notes"` under `[package.metadata.phone]`, and links such as `notes://tasks/5` open the app:

```rust,ignore
App::new(state, view, update).on_link(Msg::Link)

Msg::Link(link) => { s.router.open(&link); }
```

`open` puts home behind the new place, and returns `false` for links that don't match a route. Any app or website can send a link, so only open screens from one. Don't delete, send or buy anything until the user confirms. Web links that start with `https://` aren't supported yet.

## Styling and drawing

### Fonts and custom icons

Set `assets = "assets"` under `[package.metadata.phone]`. Put a TTF or OTF file and a transparent PNG in that folder. Use paths relative to it:

```rust,ignore
v.label("09:12")
    .style(TextStyle::Display)
    .font("platform-digits.ttf")
    .letter_spacing(0.8);
v.image("line-four.png")
    .width(32.0).height(32.0)
    .tint(Color::adaptive(0x11585b, 0xa6f7df))
    .accessibility("Line 4");
```

The style sets the size, including the phone's text size setting. The file supplies the face and weight. If it won't load, the label uses the platform font. Letter spacing is in points and can be negative. `tint` uses the picture's transparency as a mask and accepts any `Color`.

Gallery and Journey include an original number face, Platform Digits, and a line mark made with it. Like Journey's sample strip, they're under the repo's MIT license.

### Mixed text and links

```rust,ignore
v.rich_label(|text| {
    text.span("26 min ").weight(Weight::Medium);
    text.span("via ").color(Color::Secondary);
    text.link("Museum Square", Msg::ShowStop);
    text.span(" · ").style(TextStyle::Caption);
    text.link("All stops", Msg::ShowTrip);
});
```

Runs wrap together. Include spaces and punctuation yourself. Each link sends its own message, not a URL. In a test, `app.tap_link("All stops")` taps that run. `app.shows` accepts either one run or the whole line.

### Surfaces, opacity and blur

```rust,ignore
v.column(|v| {
    v.label("Central Station");
    v.image("sample-strip.png").height(44.0).blur(4.0).opacity(0.7);
})
.padding(16.0)
.gradient(Gradient::Vertical(Color::Surface, Color::Background))
.corners([16.0, 16.0, 6.0, 6.0])
.border(Color::Tertiary, 1.0)
.shadow(Shadow {
    color: Color::rgb(0x001923), opacity: 0.16,
    radius: 8.0, offset: [0.0, 4.0],
})
.key("ticket");
```

Stack corners go clockwise from the top left. `radius` sets all four at once. `Gradient::Horizontal`, `Vertical` and `Diagonal` replace the solid fill. The border sits inside the background; leave space outside for the shadow. The offset is right, then down. Opacity runs from 0 to 1 and affects children too. `blur` softens an image; use 0 for the original. To check a style in a test, inspect `app.node("ticket")` by key.

Use `backdrop_blur` on a row, column or scroll view to soften what's behind its children. Text and controls stay sharp and interactive:

```rust,ignore
v.row(|v| {
    v.label("Preview");
    v.button("Close", Msg::Close).style(ButtonStyle::Plain);
})
.padding(12.0)
.radius(16.0)
.backdrop_blur(BlurStyle::Regular);
```

`Thin` shows more of the backdrop. `Thick` gives the content more contrast. Leave the fill unset to see what's behind the panel, or add a gradient to blur that instead. iOS uses a system material. Android 12 and later use a hardware blur of the views behind the panel in the same window; older versions and software rendering use the theme's opaque surface.

### Drawing

```rust,ignore
v.drawing(40.0, |d| {
    d.path(Path::new(0.05, 0.5).line_to(0.45, 0.5).quad_to(0.7, 0.0, 0.95, 0.5))
        .stroke(Color::Accent, 2.0).dash(5.0, 3.0);
    d.circle(0.05, 0.5, 5.0).fill(Color::Primary);
    d.rect(0.93, 0.4, 0.97, 0.6).fill(Color::Primary);
}).accessibility("Two stops connected by a walking route");
```

Positions scale with the view. `(0, 0)` is the top left and `(1, 1)` the bottom right. The first pair in `quad_to` is the control point. `move_to` starts another contour and `close` joins the ends. Circle radii, line widths and the two dash lengths (ink, gap) stay in points. Shapes paint in order, fill before stroke.

### App appearance

In `update`, call `commands.appearance(Appearance::Dark)` or `Appearance::Light` to override the phone's setting. `Appearance::System` follows it again. This lasts for the process, not forever. To remember a choice, save it and apply it in the start message. `Tester::take_effects` includes `EffectKind::Appearance` for each change.

## Pictures from the web

Give `v.image` an address that starts with `https://`:

```rust,ignore
v.image(&user.picture_url)
    .fit(Fit::Cover)
    .width(56.0)
    .height(56.0)
    .radius(28.0)
    .accessibility(&user.name);
```

A quiet background shows until the picture arrives, and stays if it doesn't. Set the size, so the page doesn't move. Without a height, a picture keeps its own proportions once it is there.

Pictures load in the background, shrink to the size they are shown at, and stay in memory while there is room. Rows that scroll away stop loading theirs. Like other answers, pictures aren't saved on the phone, so they load again after a restart.

## Photos

```rust,ignore
// in update
Msg::Choose => commands.pick_photo(Msg::Photo),
Msg::Photo(Ok(photo)) => s.photo = Some(photo),
Msg::Photo(Err(error)) => s.problem = Some(error.to_string()),

// in view
v.image(photo).height(240.0);
```

`pick_photo` opens the phone's own picker and needs no permission, because the app only gets the photo the user picks. `take_photo` opens the camera. iOS asks the user first, so say why the app needs it:

```toml
[package.metadata.phone.ios.info-plist]
NSCameraUsageDescription = "To add a picture to a task."
```

Android uses the phone's camera app, so it needs nothing. Leave `android.permission.CAMERA` out unless your own code uses the camera, because Android then refuses until the user allows it.

A photo arrives as an upright JPEG of at most 4096 pixels on its longest side, without the place it was taken. The phone deletes it some time after the app closes. Copy it to keep it:

```rust,ignore
fs::copy(photo.path(), files::folder().join("avatar.jpg"))?;
```

To upload it, send `fs::read(photo.path())?` as the `body` of a request.

## Notifications

An app can remind the user of something later, even when it is closed:

```rust,ignore
let reminder = Notification::new("task-5", "Water the plants")
    .after(Duration::from_secs(60 * 60))
    .link("/tasks/5");
commands.notify(reminder, Msg::Allowed)
```

`Msg::Allowed` says whether the user lets the app show notifications. The phone asks the first time, so wait until they do something that needs one. A tap opens the app and sends the link through `App::on_link`, where a router can open it.

The name, `task-5` here, lets a newer notification replace this one, and `commands.cancel_notification("task-5")` take it back. Use `.at(time)` with a `SystemTime` for an exact time. Android may be some minutes late to save power.

Android needs this setting:

```toml
[package.metadata.phone]
notifications = true
```

These come from the app itself. Push notifications from a server aren't supported yet.

## Data from a server

Keep a `Query` in the state for data that a screen shows. It decodes JSON into your own types:

```rust,ignore
#[derive(serde::Deserialize)]
struct Post {
    title: String,
}

struct State {
    posts: Query<Vec<Post>>,
}

// in update
Msg::Load => s.posts.fetch(Request::get(URL), commands, Msg::Posts),
Msg::Posts(answer) => { s.posts.receive(answer); }

// in view
v.list(|list| {
    list.query(&s.posts, Msg::Load, |posts, list| show(posts, list));
})
.on_refresh(s.posts.is_loading(), Msg::Load);
```

Load the first time with `App::on_start(Msg::Load)` or when the screen opens. `list.query` shows a spinner until there is data, or a row to try again. `v.query` does the same for a page without a list. The old data stays while newer data loads and when a refresh fails, which `s.posts.error()` tells you.

Only the answer to the latest request counts, so a slow answer can't replace a newer one. Add `serde` with its `derive` feature to your app for the types.

Requests can carry more:

```rust,ignore
Request::post("https://example.com/posts")
    .bearer(&token)
    .json(&NewPost { title })
    .timeout(Duration::from_secs(10))
```

For a single answer that isn't kept, such as after saving a form, use `commands.fetch_json(request, Msg::Saved)`, or `commands.fetch` for the raw response. JSON is read on the UI thread. For very large answers, take the raw response and read it in `commands.run`.

Answers and cookies aren't saved on the phone. To show something before the first answer arrives, save it with `storage` and start with `Query::with_data`. Apps that don't need JSON can leave it out with `default-features = false`.

## Commands

`update` asks for effects through `commands`. Answers come back as messages.

| Call | What it does |
| --- | --- |
| `alert`, `confirm` | Tell or ask the user |
| `fetch(request, Msg::Loaded)`, `fetch_json(…)` | Send an HTTPS request with the platform's networking |
| `run(move \|\| Msg::Done(work()))` | Do slow work on another thread |
| `sender()` | Get a handle for sending messages from any thread, for sockets and sync loops |
| `after(delay, Msg::Tick)` | Wait |
| `haptic(Haptic::Success)` | Tap the user's finger |
| `appearance(Appearance::System)` | Follow the system again after forcing light or dark mode |
| `notify(notification, Msg::Allowed)`, `cancel_notification("id")` | Show a notification now or later, or take it back |
| `pick_photo(Msg::Photo)`, `take_photo(Msg::Photo)` | Get a photo from the user's library or camera |
| `copy`, `paste`, `share`, `open_url` | Work with other apps |
| `focus("name")`, `hide_keyboard()` | Move the keyboard to the field with that key, or close it |
| `toast("Saved")` | Show a short message, only in Android builds |

`App::on_start` sends a message at launch, before the first screen shows. `App::on_lifecycle` sends a message when the app comes back or leaves the screen.

`device()` describes the phone. `device().has_haptics` is false on iPads, some tablets and simulators, where `haptic` does nothing.

## Keeping data

`storage` keeps small values, unencrypted. `files::folder()` is the app's own folder, for photos and documents. `secrets` keeps passwords and tokens in the Keychain on iOS, and encrypts them with a Keystore key on Android. Secrets don't move to another phone in a backup.

### Databases

SQLite works through the [`rusqlite`](https://docs.rs/rusqlite) crate. Its `bundled` feature compiles SQLite into the app, so every phone gets the same version:

```sh
cargo add rusqlite --features bundled
```

```rust,ignore
let database = Connection::open(files::folder().join("app.db"))?;
```

Open it in `main`, keep the connection in the state and use it in `update`. Move slow queries to `commands.run`, with a connection of their own. The database isn't encrypted, so keep passwords in `secrets`.

The app gets about 1.7 MB larger for each processor type. `cargo phone check ios` then needs a Mac, because SQLite is written in C.

## Settings

```toml
[package.metadata.phone]
id = "com.example.notes"          # required
name = "Notes"
scheme = "notes"                  # links such as notes://tasks/5
notifications = true              # lets Android show them
build = 1                         # raise it for every store upload
accent = { light = "#171717", dark = "#ededed" }   # or one color
icon = "icon.png"                 # square, at least 1024 pixels
assets = "assets"

[package.metadata.phone.ios]
minimum = "17.0"
info-plist = { NSCameraUsageDescription = "To scan receipts" }
identity = "Apple Development"    # certificate for real iPhones
profile = "app.mobileprovision"   # defaults to an installed one that fits

[package.metadata.phone.android]
min-sdk = 28
target-sdk = 36
permissions = ["android.permission.CAMERA"]
dependencies = ["com.google.zxing:core:3.5.3"]
signing = { keystore = "release.jks", key = "upload" }
```

Without an accent, iOS uses its blue and Android 12 and later take colors from the wallpaper.

The key store's password comes from `PHONE_KEYSTORE_PASSWORD`, and the key's from `PHONE_KEY_PASSWORD` if it differs. Without `signing`, release builds get a debug key and a warning. Extra Android resources go in `android/res`, and extra shrinker rules in `android/rules.pro`. Add rules for library classes that only Rust uses, because the shrinker can't see those calls.

`cargo phone build android --release --bundle` makes the file Google Play wants. `cargo phone run ios --device --on <id>` runs on a real iPhone.

## Security

- Both platforms refuse unencrypted `http://` requests.
- Requests use the phone's own certificate checks, so security updates arrive with the system.
- Release builds for Android are shrunk, and Gradle's download is checked against a known checksum.
- Requests leave header values and bodies out of `{:?}`, so tokens don't end up in logs.
- `open_url` opens whatever app handles the link. Check links that come from other people first.

## Limits

Fonts take one face per asset, not a font collection. Stack corners shape the background, not a crop for child views. Gradients have two colors. Blur isn't a way to hide sensitive data. Android backdrop blur doesn't capture separate windows or `SurfaceView` content. Drawings have one accessibility label and no hit testing per shape. The headless tester checks properties and messages, not pixels.

There is no location, push notification or video support yet, and no way to upload to the App Store: `cargo phone` signs iOS apps for development only. Rows can't be reordered by dragging. There is no help for translating an app, and the default OK and Cancel buttons are in English.

## How it works

`rust-native-phone-core` turns the view function into a tree and finds what changed. `rust-native-phone-ios` applies the changes to UIKit through `objc2`, all in Rust. `rust-native-phone-android` sends them through JNI to a Kotlin layer that owns the activity, Material views and platform services. `cargo-phone` builds that layer into each app using the Android Gradle plugin's built-in Kotlin support. App code stays in Rust.

# Guide

## Screens

| Call | What it shows |
| --- | --- |
| `v.column(\|v\| …)`, `v.row(\|v\| …)` | Children below or beside each other |
| `v.layers(\|v\| …)` | Children on top of each other, back to front |
| `v.scroll(\|v\| …)` | A column that scrolls |
| `v.horizontal_scroll(\|v\| …)`, `v.grid(3, \|v\| …)` | A sideways scrolling row, a three-column grid |
| `v.spacer()`, `v.divider()` | Spare space, a line |
| `v.label("Hi")` | Text, sized from the platform's type scale |
| `v.rich_label(\|text\| …)` | A label with several styles and inline links |
| `v.drawing(40.0, \|d\| …)` | Paths and shapes in a view 40 points tall |
| `v.icon(Icon::Star)` | A symbol |
| `v.image("photo.png")`, `v.image(&user.picture_url)` | A picture from the assets folder, the web or a file |
| `v.video(key, source, Msg::Playback)`, `v.audio(…)` | Inline video or audio without a surface, with the `media` feature |
| `v.map(style, \|map\| …)` | A native map with lines and tappable marker views |
| `v.button("Save", Msg::Save)` | A button |
| `v.menu_button("More", [("Copy", Msg::Copy)])` | A button that opens a menu |
| `v.apple_sign_in_button(Msg::Apple)` | Apple's localized sign-in button, on iOS |
| `v.text_field(&s.name, Msg::Name)`, `v.text_area(…)` | Editable text |
| `v.toggle("Wi-Fi", s.on, Msg::On)` | A switch |
| `v.slider(s.volume, 0.0..=1.0, Msg::Volume)` | A slider |
| `v.picker("Size", ["S", "M"], s.size, Msg::Size)` | A menu, or `.segmented()` |
| `v.date_picker("Due", s.due, Msg::Due)` | The platform's calendar |
| `v.time_picker("At", s.time, Msg::Time)`, `v.date_time_picker("Start", s.start, Msg::Start)` | A clock, or both a day and a time |
| `v.progress(0.4)`, `v.spinner()` | Progress |
| `v.list(\|list\| …)` | Grouped rows with swipe actions and pull to refresh |
| `v.router(&s.router, Msg::Back, \|route, nav\| …)` | A stack of screens with a bar and a way back |
| `v.tabs(s.tab, Msg::Tab, \|tabs\| …)` | Pages with a tab bar |
| `v.sheet(Msg::Close, \|v\| …)` | A page that slides over the app |
| `v.drag_sheet([120, 320], s.height, Msg::Resize, \|v\| …)` | A sheet inside a stack of layers, with the page still usable |
| `v.full_screen_cover(\|v\| …)` | A page covering the window until the app closes it |
| `v.native(view)` | A view you made with the platform's toolkit |

Each call returns the element, so settings follow it: `v.label("Total").weight(Weight::Medium).color(Color::Secondary)`.

Controls show the state. If `update` ignores an edit, the old value comes back.

Events are messages too: `.on_tap(Msg::Open)` and `.on_long_press(Msg::Copy)` on rows, columns and list rows, `.on_submit(Msg::Save)` on text fields. To make an image or icon tappable, put it in a row with `.on_tap`.

A page without a list or scroll view gets padding and spacing by itself. With one, the list reaches the edges and the other elements need their own `.padding(16.0)`.

In a row, spacers take the spare width, then fields and sliders, then the first text. To choose the split yourself, set `.width_weight(2.0)` on one child and `.width_weight(1.0)` on another. They get two thirds and one third of the width left after padding, gaps and unweighted siblings, ahead of automatic spacers. The last valid `width` or `width_weight` wins. Weights must be positive and finite; the range is 0.001 to 1000.

### Window size and split views

`v.window()` returns `None` until the first layout, then a `WindowMetrics`. The view updates when the window resizes, rotates, changes size class or gets new safe area insets. Use `app.on_window(Msg::Resized)` if `update` also needs those measurements.

- `screen` is the display size. `window` is the space the app actually occupies, which can be smaller during multitasking.
- `available()` subtracts `safe_area` from the window. All measurements use points on iOS and dp on Android. `start` and `end` follow the reading direction.
- `width_class` and `height_class` use UIKit traits on iOS and Android window size breakpoints on Android. Both have `SizeClass::Compact`. `Regular` is iOS-only. `Medium`, `Expanded`, `Large` and `ExtraLarge` are Android-only.

Use `v.adaptive_stack(480.0, |v| …)` for a column that becomes a row at 480 points of safe window width. For a list and its selection, use a split view at the root or inside a tab:

```rust,ignore
v.split_view(
    s.pane,
    Msg::Back,
    |nav| {
        nav.screen("Notes", |v| {
            for note in &s.notes {
                v.button(&note.title, Msg::Select(note.id));
            }
        });
    },
    |nav| {
        nav.screen("Note", |v| {
            v.label(s.selected_text().unwrap_or("Select a note"));
        });
    },
);
```

On selection, save the ID and set `s.pane = SplitPane::Detail`. On `Msg::Back(SplitPane::Detail)`, set it to `SplitPane::Primary` when leaving the first detail screen. A compact window pushes the detail onto the primary stack. With at least 600 safe points across and neither axis compact or unspecified, both stacks appear side by side in `UISplitViewController` or AndroidX `SlidingPaneLayout`. Resizing doesn't change the selection.

Try **Adaptive layout** in Gallery. Select **Safe area**, narrow the window, then widen it again. In tests, call `app.resize(metrics)` and check `app.is_split()`. `WindowMetrics::android(screen, window, insets)` calculates Android classes on Android and in host tests.

### VoiceOver and TalkBack

Controls already have native roles and names. Use `.accessibility("Save")` for an icon-only button, `.accessibility_value(...)` for a changing value and `.accessibility_hint(...)` to explain what activation does. Keep the name stable.

```rust
v.label("Reading list").accessibility_header(true);
v.row(|v| {
    v.icon(Icon::Bookmark).accessibility_hidden(true);
    v.label("A walk by the sea");
    v.label("Unread");
})
.key("article")
.accessibility_group("A walk by the sea")
.accessibility_value("Unread")
.accessibility_selected(saved)
.accessibility_hint("Toggles the bookmark")
.accessibility_actions([("Mark as read", Msg::Read)])
.on_tap(Msg::ToggleBookmark);
```

`accessibility_group` reads a row, column or list row with static contents as one item. The label replaces the children's text, so include any important details in the name or value. With controls, links, headings, nested groups or interactive descendants it keeps a container instead. Put focus and custom actions on the individual controls in that case. Scroll views always stay containers. `accessibility_hidden(true)` hides a whole subtree from screen readers, so use it only for decoration.

Give actions distinct titles and a visible alternative. The screen reader's actions menu sends the same messages as buttons. A row keeps its swipe actions; a swipe title takes precedence over a custom action of the same name. `accessibility_disabled(true)` reports unavailability and removes custom actions. It doesn't change touch handling: use `.enabled(false)` on a control or omit the tap handler too.

In `update`, use `commands.accessibility_focus("article")` to move the reading cursor after the view changes, or `commands.announce("Article saved")` for a short status update. Neither opens the keyboard. Try both in [Gallery → Accessibility](../examples/gallery/src/accessibility.rs).

`Tester` exposes the overrides through `app.semantics("article")`. Call `app.accessibility_action("article", "Mark as read")`, inspect `app.accessibility_focused()` and check `app.take_effects()` for `EffectKind::Announce`.

### Layers and pinned bars

Draw the background first. Children fill the safe area unless you place them with `.layer(horizontal, vertical)` or let them reach behind system bars with `.ignore_safe_area()`. Both settings go on the direct children of `v.layers`.

```rust,ignore
v.layers(|v| {
    v.scroll(|v| items(s, v)).ignore_safe_area();
    v.row(|v| {
        v.label("Selection");
        v.spacer();
        v.label(s.count.to_string());
    }).padding(16.0).background(Color::Surface).pin(Bar::Top);
    v.button("Save", Msg::Save).pin(Bar::Bottom);
    v.icon(Icon::Bookmark).layer(Align::End, Align::Center);
});
```

Use `Align::Start`, `Center`, `End` or `Fill` on either axis. A bar stays put. A scroll view or list in the same layers can slide behind it, with enough space to reach the first and last items. Give `v.layers` a `.height(…)` inside a scroll view.

### Three kinds of sheet

For details that leave the page usable, put this after the content inside `v.layers`:

```rust,ignore
v.drag_sheet([140, 280, 420], s.height, Msg::Resize, |v| {
    v.label("Selection");
    v.button("Edit", Msg::Edit);
}).key("details");
```

Keep the selected **index** in state (`Msg::Resize(index) => s.height = index`). Give heights in increasing order, starting at 44 points or more, including the handle. The body scrolls on its own. Drag the handle, catch it while it settles, or tap it to cycle heights. Only the selection goes through `update`, not each frame. The sheet fits between pinned bars.

For a modal page, `v.sheet(Msg::Close, body).detent(Detent::Height(260))` requests 260 points, capped to fit. `Detent::Medium` and `Detent::Large` use the platform's usual sizes. To cover the whole window without swipe dismissal, use `if s.open { v.full_screen_cover(body); }`. Put a button inside that sets `s.open` to `false`.

To open at 480 points and let the user drag up to full height:

```rust,ignore
v.sheet(Msg::Close, body).detents([Detent::Height(480), Detent::Large]);
```

Use two increasing point heights, or a point height or `Medium` followed by `Large`. `.detent(Detent::Medium)` also allows expansion to large. A single custom height stays fixed. The system manages dragging between the stops.

`Tester` can inspect `layer("key")`, `sheet_detent()` (opening height) and `sheet_detents()` (all stops), move an in-page sheet with `drag_sheet("details", 1)` and try to dismiss a modal with `dismiss_sheet()`. A full-screen cover stays open.

### Following an in-page sheet

Put `.above_sheet()` on a map or another filling layer to resize it with the sheet. On a bottom-aligned control it moves the control instead. The native layout follows the actual top edge, including during a drag, a spring and a change of direction. No frame messages are needed.

```rust,ignore
let text = v.strings();
let expanded = s.height == 1;
let action = if expanded { "Collapse samples" } else { "Expand samples" };
v.layers(|v| {
    v.column(|v| preview(s, v)).key("preview").above_sheet();
    v.row(|v| {
        v.button("Next ink", Msg::Next);
    }).padding(16.0).layer(Align::End, Align::End).above_sheet();

    v.drag_sheet([184, 412], s.height, Msg::Resize, |v| samples(s, v))
        .key("inks")
        .background(Color::Background)
        .top_radius(22.0)
        .shadow(Shadow {
            color: Color::rgb(0), opacity: 0.18, radius: 12.0, offset: [0.0, -3.0],
        })
        .header_height(30.0)
        .grip(46.0, 5.0)
        .scroll_to_top_on_change(true)
        .accessibility(text.get("Ink samples"))
        .accessibility_value(text.get(if expanded { "Expanded" } else { "Collapsed" }))
        .accessibility_actions([(text.get(action), Msg::Resize(1 - s.height))]);
});
```

The header is part of the height. Below 44 points, only the center of its hit target extends into the body. The corners round at the top only. The body normally keeps its scroll position. Opt in to reset it when the selected index changes, including through a named action or an app update.

The label, value and actions go on the handle, leaving the rows accessible. Try [Linked sheet in Gallery](../examples/gallery/src/sheet.rs). In tests use `app.tap_sheet_handle("inks")`, `app.accessibility_action("inks", "Expand samples")` or inspect `app.node("preview").unwrap().common.above_sheet` on a keyed layer.

### Updating your own native views

`ios::native_view` and `android::native_view` make a control once per mount. For a control driven by state, build a new description in `view` with the platform's `native_view_with_update(make, update)`:

```rust,ignore
v.native(pin_switch(s.pinned))
    .key("pin-switch")
    .on_event(Msg::PinEvent);
```

`make` creates the native view and installs its listener. `update` gets the same control on mount and on each new description. Capture the current state there, and only send events for user actions. Change the key to replace the control instead.

On iOS, `make(mtm, events)` can capture `events` in a UIKit action and call `events.send("click")`. On Android, `make(env, context, events)` gets a JNI object implementing `View.OnClickListener` that sends `"click"`. A custom listener can call `events.send(String)` on the main thread. `on_event` maps that text to the current app message. Tests use `NativeView::placeholder()` on the host and `app.native_event("pin-switch", "click")`. See [Gallery's switch](../examples/gallery/src/layers.rs) for both implementations.
### Motion

Changing the state normally changes the view at once. Add `.animate` to the view that should move, including a sibling that moves over when something disappears:

```rust,ignore
v.number(s.minutes)
    .key("minutes")
    .style(TextStyle::Title)
    .animate(Animation::Spring);

if s.loading {
    v.placeholder().key("loading").transition(Animation::EaseOut);
}

v.button("Refresh", Msg::Refresh)
    .key("refresh")
    .pressed(Pressed::Scale)
    .opacity(if s.loading { 0.6 } else { 1.0 })
    .animate(Animation::Spring);
```

`.animate` follows changes in position and size within the parent, opacity (0 to 1), and the whole number in `v.number`. `Animation::Spring` keeps its speed if you change the target halfway through. `Animation::EaseOut` takes 200 ms. Neither delays an update or sends messages for individual frames.

`.transition` fades a view in and out of a stack. Give changing siblings distinct keys so the framework knows which view left. `v.placeholder()` is a rounded bar that pulses until you remove it. Set its width, height, radius or background like a column.

Use `.pressed(Pressed::Dim)` or `.pressed(Pressed::Scale)` on a button or a stack or list row with `.on_tap` or `.on_long_press`. Lifting or cancelling releases it. Opacity alone doesn't disable a control.

With Reduce Motion on iOS or animations turned off on Android, updates are immediate, placeholders are still and presses dim instead of scaling. `Tester::motion("minutes")` returns the requested settings and target number without waiting. Call `.reduced()` on the settings to check the reduced variant. Try **Motion** in Gallery or **Departure updates** in Journey.

### Sliding and press feedback

```rust,ignore
v.button("Move", Msg::Move)
    .translate(if moved { 12.0 } else { 0.0 }, 0.0)
    .animate(Animation::Spring)
    .spring(0.32, 0.8)
    .press_feedback(0.97, 0.85);

if moved {
    v.label("Moved").key("notice").slide(0.0, 8.0, Animation::EaseOut);
}
```

`translate(x, y)` shifts the view right and down in points without moving its siblings. `slide` replaces a fade with a fade plus movement from that extra offset on insertion and back to it on removal. Reinsert the same key in the same stack before the exit finishes to reverse from the current offset and opacity. With reduced motion the target translation still applies, but the slide is skipped.

`spring(response, damping_ratio)` tunes the view's springs, including press feedback. Response is the undamped period in seconds (0.1 to 2); a shorter period moves faster. Damping ranges from 0.2 to 1, where 1 stops without bouncing. `press_feedback(scale, opacity)` sets the size and opacity relative to the resting view, not a new tap handler. Use it instead of `pressed` on the same controls.

### Dates and times

```rust,ignore
let first = Date { year: 2027, month: 5, day: 1 };
let last = Date { day: 31, ..first };
v.date_picker("Day", s.start.date, Msg::Day).min_date(first).max_date(last);
v.time_picker("At", s.start.time, Msg::Time);
v.date_time_picker("Start", s.start, Msg::Start).min_date(first).max_date(last);
```

`DateTime { date: first, time: Time { hour: 9, minute: 12 } }` means 09:12 on that day, without a time zone. The phone chooses a 12- or 24-hour clock. Both bounds are optional and include the entire day. A selection outside them displays the nearest allowed day without changing app state. The minimum must not exceed the maximum.

By default iOS edits either part of the combined picker in place. Android asks for the day, then the time. Cancelling either dialog leaves the value alone. In tests use `pick_date`, `pick_time` or `pick_date_time` with the control's title and the new value.

#### Wheels and local minutes

For a lower bound one hour ago, subtract the hour **before** converting to local time. On a spring clock change, an hour before 03:15 can be 01:15.

```rust,ignore
use std::time::{Duration, SystemTime};
use rust_native_phone::{DatePickerStyle, DateTime};

let zone = "Europe/Copenhagen";
let now = SystemTime::now();
let first = DateTime::from_system_time(now - Duration::from_secs(3600), zone).unwrap();
let last = DateTime::from_system_time(now + Duration::from_secs(86400), zone).unwrap();
v.date_time_picker("Local time", s.start, Msg::Start)
    .style(DatePickerStyle::Wheels)
    .locale("da-DK")
    .time_zone(zone)
    .min_date_time(first)
    .max_date_time(last);
```

The bounds apply to the displayed value and to change messages, down to the minute, including both endpoints. Recompute them when the view updates, or store them when opening the sheet to keep them fixed. There's no automatic timer. Use `.min_time(first.time)` and `.max_time(last.time)` for a standalone clock range within one day.

All three controls accept `.locale(…)` and `.style(DatePickerStyle::Wheels)` for inline native wheels. `Compact` is the default. The date and combined controls take an IANA `.time_zone(…)`. The fields and messages are still wall time in that zone. `value.to_system_time(zone)` resolves the start of that minute. The conversion helpers return `None` for unknown zones or invalid dates. Try [Gallery → Dates and times → Try the wheels](../examples/gallery/src/controls/wheels.rs).

### Scrolling and grids

```rust,ignore
v.horizontal_scroll(|v| {
    for day in 1..=14 {
        v.button(day.to_string(), Msg::Day(day)).key(format!("day-{day}"));
    }
}).height(56.0);
v.grid(3, |v| {
    for color in &s.colors {
        v.button(&color.name, Msg::ChooseColor(color.id));
    }
}).spacing(12.0);
```

The grid gives each column the same width and leaves the end of a short last row empty. Put it inside `v.scroll` for a long page. Use `.dismiss_keyboard_on_drag()` on a scroll view or list to close the keyboard as soon as the drag begins. Without it, iOS follows the drag interactively and Android leaves the keyboard open.

In `update`, `commands.scroll_to("day-14")` reveals a keyed child in its nearest scroll view after the new screen renders. Use a unique key. List row keys work even before the row has a native view. A missing key does nothing. In tests, `scrolled_to()` returns the last resolved key, `grid_columns("key")` checks the column count and `drag("key")` starts a drag.

### Menus and navigation search

```rust,ignore
nav.screen("Colors", |v| {
    v.menu_button("Sort", [("By name", Msg::ByName), ("By hue", Msg::ByHue)]);
    for color in &s.matches {
        v.row(|v| { v.label(&color.name); })
            .on_tap(Msg::Open(color.id))
            .context_menu([("Copy name", Msg::Copy(color.id))]);
    }
}).search("Find a color", &s.query, Msg::SearchColors);
```

`search` puts a field in the navigation bar. Save each edit, including an empty string when cleared, and filter the results in your app. Test it with `type_text("Find a color", "Blue")`.

`menu_button` opens on tap. `context_menu` opens on a long press on an ordinary button, stack or list row, instead of `on_long_press`. Give each command a distinct title and offer important actions somewhere visible too. `choose_menu("Sort", "By hue")` chooses a command in either kind of menu.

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

### Gestures, local drops and reordering

Attach gestures to a row or column. A single tap waits for the double-tap interval only if you request both. A recognized double tap sends just `Reset`. A swipe reports a physical `SwipeDirection` (`Left`, `Right`, `Up` or `Down`); a list row's `.swipe(...)` still reveals actions instead.

```rust,ignore
v.column(|v| { v.label(&s.caption); })
    .padding(32.0)
    .key("print")
    .on_tap(Msg::Next)
    .on_double_tap(Msg::Reset)
    .on_swipe(Msg::Swipe)
    .on_pinch(Msg::Zoom)
    .on_rotation(Msg::Turn)
    .on_drop("ink", Msg::Paint);

v.row(|v| { v.label("Moss"); })
    .draggable(DragItem::new("ink", "moss"))
    .on_tap(Msg::UseMoss);
```

Pinch and rotation can run together. Each sends `Gesture::Began(value)`, `Changed(value)`, then `Ended(value)` or `Cancelled`. Pinch reports a scale factor starting at 1, rotation an angle in radians starting at 0, positive clockwise. Preview against the original value rather than accumulating every sample:

```rust,ignore
match gesture {
    Gesture::Began(f) | Gesture::Changed(f) => s.preview = Some(s.scale * f),
    Gesture::Ended(f) => {
        s.scale *= f;
        s.preview = None;
    }
    Gesture::Cancelled => s.preview = None,
}
```

Hold and drag **Moss** onto the print to receive `Msg::Paint(DragItem { kind, id })`. Only matching types land. Use nonempty strings and look up the item in your own data. Dropping elsewhere, cancelling or removing the source doesn't send a message. Keep a visible alternative for actions people can't discover or perform by touch.

To let people reorder a list, attach `on_reorder` to a section with unique, nonempty row keys:

```rust,ignore
v.list(|list| {
    list.section("Steps", |rows| {
        for step in &s.steps {
            rows.row(step.id, |v| { v.label(&step.title); });
        }
    }).on_reorder(Msg::Move);
});

// In update:
if let Msg::Move(change) = msg {
    let step = s.steps.remove(change.from);
    s.steps.insert(change.to, step);
}
```

`Reorder` names the dragged `key`, the `target` key under the finger, and their zero-based positions at drop time. `to` is the final index, even when moving down. The framework sends one request on drop, never when rendering. Ignore it to keep the current order. For a filtered section, use the keys to update the underlying collection instead of indexing it directly.

Try **Gestures** and **Reorder a list** in Gallery. In `Tester`, use `double_tap("print")`, `swipe_direction("print", SwipeDirection::Left)`, `pinch("print", Gesture::Cancelled)` and `rotate("print", Gesture::Ended(1.0))`. `drag_and_drop("Moss", "print")` or `drag_and_drop("Sketch", "Review")` returns whether a drop was accepted.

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

### Floating controls instead of a navigation bar

Hide the bar on just one screen. Put the map behind the system bars and leave the buttons inside the safe area. Two separate rows keep the space between them open for panning.

```rust,ignore
nav.screen("Trees", |v| {
    let style = platform! {
        ios => ButtonStyle::Glass,
        android => ButtonStyle::Tonal,
    };
    v.layers(|v| {
        v.map(map_style, |_| {}).ignore_safe_area();
        v.row(|v| {
            v.button("", Msg::Back)
                .icon(platform! {
                    ios => Icon::Symbol("chevron.backward"),
                    android => Icon::Drawable("rnp_arrow_back"),
                })
                .style(style).accessibility("Back")
                .width(48.0).height(48.0);
            v.image("mark.png").width(32.0).height(32.0);
        }).padding(12.0).layer(Align::Start, Align::Start);
        v.row(|v| {
            v.menu_button("", [("Fit markers", Msg::Fit)])
                .icon(Icon::More).style(style).accessibility("Map options")
                .width(48.0).height(48.0);
        }).padding(12.0).layer(Align::End, Align::Start);
    });
}).navigation_bar_hidden(true);
```

Use the same `Msg::Back` as the stack. The iOS edge swipe and Android system Back still work. Pass a state value instead of `true` to switch the bar on and off without replacing the screen. Give each icon button a spoken name and a square target of at least 48 points.

Try [Floating map controls](../examples/gallery/src/map_controls.rs) in Gallery. In a test, `app.navigation_bar_hidden("Trees")` returns `Some(true)` by title or screen key. Use `app.choose_menu("Map options", "Fit markers")`, `app.tap("Back")` or `app.go_back()`.

### Links

Set `scheme = "notes"` under `[package.metadata.phone]`, and links such as `notes://tasks/5` open the app:

```rust,ignore
App::new(state, view, update).on_link(Msg::Link)

Msg::Link(link) => { s.router.open(&link); }
```

`open` puts home behind the new place, and returns `false` for links that don't match a route. Any app or website can send a link, so only open screens from one. Don't delete, send or buy anything until the user confirms.

#### Universal Links and Android App Links

To open the same screen from a website, reinstall `cargo-phone` when upgrading and add `https-links` to the app's `Cargo.toml`. The custom scheme is optional.

```toml
[package.metadata.phone]
id = "com.example.notes"
scheme = "notes"
https-links = [
    "https://links.example.org/tasks/*",
    "https://links.example.org/about",
]
```

`/about` is exact. `/tasks/*` matches `/tasks/` and everything under it, not `/tasks` or `/tasks-old`. Add `/tasks` separately to include it. Use `/*` for all paths on a host. Use lowercase DNS names and case-sensitive paths made of ASCII letters, digits, `/`, `-`, `.`, `_` and `~`. List each subdomain separately.

`cargo phone` adds `applinks:` entries to the app's Associated Domains entitlement and generates a separate Android `autoVerify` filter per rule. The same rules check incoming URLs before `App::on_link`. The callback gets the full URL, including any query and fragment, after startup or when the app is already running. `Router::open` matches the path only. It doesn't verify the host if you call it directly.

Both platforms need proof that the site belongs to the app. Replace the example host and placeholders below with your own values. Serve both files as JSON over HTTPS without redirects on each host.

**iOS:** Enable Associated Domains for the app ID and use a matching provisioning profile. In `/.well-known/apple-app-site-association` (no filename extension), use the signed application identifier, including its App ID prefix. Match the paths in `Cargo.toml`:

```json
{
  "applinks": {
    "details": [{
      "appIDs": ["APP_ID_PREFIX.com.example.notes"],
      "components": [{ "/": "/tasks/*" }, { "/": "/about" }]
    }]
  }
}
```

**Android:** In `/.well-known/assetlinks.json`, use the package name and colon-separated SHA-256 fingerprint of the certificate that signed the installed app. For Play App Signing use the app signing certificate, not the upload certificate.

```json
[{
  "relation": ["delegate_permission/common.handle_all_urls"],
  "target": {
    "namespace": "android_app",
    "package_name": "com.example.notes",
    "sha256_cert_fingerprints": ["APP_SIGNING_CERTIFICATE_SHA256"]
  }
}]
```

After verification, tap a matching link from another app with the receiving app closed, then again with it in the background. A plain resume shouldn't repeat the last link. On Android 12 and later, `adb shell pm get-app-links com.example.notes` shows domain verification status.

For a headless test, pass the same rules explicitly. `open_https_link` returns whether a rule matched. `open_link` injects an already accepted link, including a local notification path.

```rust,ignore
let rules = [HttpsLink::parse("https://links.example.org/tasks/*").unwrap()];
assert!(app.open_https_link("https://links.example.org/tasks/5?from=mail", &rules));
assert!(!app.open_https_link("https://other.example.org/tasks/5", &rules));
```

[Gallery → App links](../examples/gallery/src/links.rs) previews matching locally. Its `.example` host is reserved and can't verify. Use `gallery://items/7` to try a real custom-scheme handoff without a website.

## Maps

Use MapKit on iOS and give MapLibre your own style URL on Android. Add `dependencies = ["org.maplibre.gl:android-sdk:11.13.5"]` under `[package.metadata.phone.android]` and build with the updated `cargo phone`. Apps without that dependency don't package the map SDK.

```rust,ignore
let style = platform! {
    ios => MapStyle::Muted,
    android => MapStyle::Url("https://tiles.openfreemap.org/styles/positron".into()),
};
let a = Coordinate::new(55.6725, 12.5648);
let b = Coordinate::new(55.6796, 12.5945);
v.map(style, |map| {
    map.line(MapLine::new([a, b], Color::rgb(0x1759c7), 4.0).dashes([8.0, 4.0]));
    map.marker("end", b, |v| {
        v.label("Harbour");
    }).padding(10.0).background(Color::Background).radius(20.0).on_tap(Msg::Harbour);
    if let Some(point) = s.position {
        map.user_position(point);
    }
})
.key("route")
.height(320.0)
.gestures(!s.locked)
.camera(if s.following {
    MapCamera::Follow
} else {
    MapCamera::Fit {
        points: vec![a, b],
        insets: Insets { top: 32.0, start: 56.0, bottom: 48.0, end: 56.0 },
        revision: s.revision,
    }
});
```

A marker is a normal row centered on the coordinate. Give it a stable key. Lines are solid unless you supply alternating dash and gap lengths in points. Disabling gestures still lets people tap markers. The native map stays in place as data changes. Change `revision` to fit the same points again after a pan. `Follow` moves with the position you pass in; it doesn't start location services.

### Map controls

On iOS, choose `MapStyle::Standard`, `Muted`, `Satellite` or `Hybrid` (imagery with roads and labels). Android takes `MapStyle::Url` with an HTTPS or `asset://` style document. [Journey](../examples/journey) uses OpenFreeMap for streets and a bundled style for [EOxCloudless imagery](https://maps.eox.at/) by EOX IT Services GmbH (contains modified Copernicus Sentinel data 2017, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). Neither needs a key. Check your provider's terms and attribution requirements. Tile requests reveal the area being viewed to the provider.

Anchor a pin by its tip and let people pan and zoom without turning or tilting the map:

```rust,ignore
let map = v.map(style, |map| {
    map.anchored_marker("pin", point, MarkerAnchor::Bottom, |v| {
        v.icon(platform! { ios => Icon::Symbol("mappin"), android => Icon::Location });
    }).on_tap(Msg::SelectPin);
})
.height(300.0)
.gestures(MapGestures { pan: true, zoom: true, rotate: false, pitch: false })
.shows_compass(true);
ios! {
    map.shows_scale(true).shows_points_of_interest(false);
}
```

The compass normally appears when rotated. MapKit decides when to show its scale. Omit `shows_points_of_interest` for the style default, or pass `true` or `false` to include or exclude all categories on labeled maps. On Android, choose the labels and places in the style document. [Gallery → Map controls](../examples/gallery/src/map_controls.rs) uses sample positions and never asks for location.

### User dot and recentering

`map.user_position(point)` supplies a pin on iOS and a MapLibre dot on Android. For a one-time recenter, use `MapCamera::Fit` with `points: vec![point]` and increment `revision` on each tap.

After foreground access is granted, use `.camera(MapCamera::Track { heading: true, revision: s.revision })` to follow the native dot. Pass `false` for position alone. A pan can interrupt tracking; increment `revision` to resume. Switch back to `Fit` or omit the camera to stop.

On iOS, `Track` uses MapKit's own location while the map is attached and the app is active. It replaces the supplied pin with the blue dot. Use `.shows_user_location(true)` without `Track` for the dot alone. Neither asks for permission. On Android, keep passing `map.user_position(point)` as fixes arrive. MapLibre's location engine stays off. If your app must approve every position before showing it, use the supplied pin and `Follow` instead of MapKit tracking.

## Foreground location

For iOS, explain why the app asks. On Android, declare both permissions for a precise fix; the user can still allow only approximate access. MapLibre also declares these permissions in its manifest. Showing a map doesn't request them.

```toml
[package.metadata.phone.ios.info-plist]
NSLocationWhenInUseUsageDescription = "Show where you are along the route."

[package.metadata.phone.android]
permissions = ["android.permission.ACCESS_COARSE_LOCATION", "android.permission.ACCESS_FINE_LOCATION"]
```

```rust,ignore
// in update
Msg::Check => commands.location_permission(Msg::Permission),
Msg::Locate => commands.location(Duration::from_secs(15), Msg::Position),
Msg::Position(Ok(point)) => s.position = Some(point),
Msg::Position(Err(error)) => {
    s.following = false;
    s.problem = Some(error.to_string());
}

// in the screen's view
if s.following {
    v.watch_location(Msg::Position);
}
```

`location_permission` checks without asking: `LocationPermission` is `NotDetermined`, `Granted` or `Denied`. Android remembers if the app has asked before. A single request or watch asks when needed, so start one after a user action. A request's timeout includes the prompt. Errors are `LocationError::Denied`, `Unavailable` or `Timeout` (single requests only).

The last watch on an open screen or selected tab receives updates. Omit the call to stop. Navigating away or backgrounding the app pauses the watch. On error, turn it off before trying again.

### Horizontal accuracy

Use `commands.location_fix(Duration::from_secs(15), Msg::Fix)` for one fix or `v.watch_location_fix(Msg::Fix)` for the same foreground watch with accuracy. Both send `Result<LocationFix, LocationError>`. `fix.coordinate` is the point; `fix.horizontal_accuracy_meters` is an estimated radius, not a guarantee. `None` means unknown, not zero. Choose a threshold in your app:

```rust,ignore
Msg::Fix(Ok(fix)) => {
    if fix.horizontal_accuracy_meters.is_some_and(|meters| meters <= 50.0) {
        s.position = Some(fix.coordinate);
    }
}
```

Test with `let fix = LocationFix::new(point, Some(24.0));` and `app.reply(Reply::LocationFix(Ok(fix)))` or `app.location_fix(Ok(fix))`. Pass `None` instead of `Some(24.0)` to test an unknown estimate.

In `Tester`, use `app.reply(Reply::LocationPermission(…))` and `app.reply(Reply::Location(…))` for commands, `app.location(Ok(point))` for a live update, `app.is_watching_location()` to check cleanup, `app.tap("end")` for a marker and `app.map("route")` for the current map.

## Bluetooth accessories and NFC tags

Both are foreground commands. Start them from a button, not `on_start` or `view`. Opening the [Gallery pages](../examples/gallery/src/radios.rs) doesn't prompt or scan. **Bluetooth accessories** uses the standard Battery Service. **NFC tags** reads text and asks before replacing a sample tag's contents.

### Opt in

Enable only what you use. Add `features = ["bluetooth", "nfc"]` to the existing `rust-native-phone` dependency to include the iOS frameworks. Add the matching metadata under the app package, merging with existing sections:

```toml
[package.metadata.phone.android]
bluetooth = true
nfc = true

[package.metadata.phone.ios.info-plist]
NSBluetoothAlwaysUsageDescription = "Find your accessory and show its battery level."
NFCReaderUsageDescription = "Read or replace a message on your sample tag."

[package.metadata.phone.ios.device-entitlements]
"com.apple.developer.nfc.readersession.formats" = ["TAG"]

[package.metadata.phone.ios.store-entitlements]
"com.apple.developer.nfc.readersession.formats" = ["TAG"]
```

For Bluetooth alone, omit the NFC feature, flag, description and both `TAG` entries. For NFC alone omit the Bluetooth feature, flag and description. NFC device builds need the Near Field Communication Tag Reading capability on the App ID and a profile allowing `TAG`. Don't put this entitlement in simulator settings. No Swift bridge, background mode or NFC launch filter is needed.

`cargo-phone` marks hardware optional. Android 12+ asks for Nearby devices (`BLUETOOTH_SCAN` and `BLUETOOTH_CONNECT`) on the first scan. The scan declares `neverForLocation`: don't use it to derive location; Android may filter some beacons. Older Android versions need Bluetooth, Bluetooth admin, fine location and location services enabled. The generated legacy permissions stop at API 30 unless you separately declare them. Leave radio permissions out of the manual `permissions` list. Android NFC uses the normal `NFC` permission, with no runtime prompt or system scanning sheet. Keep a visible cancel action on screen.

### Bluetooth Low Energy

```rust,ignore
Msg::Find => commands.ble_scan("180f", Msg::Found),
Msg::Found(Ok(devices)) => s.devices = devices,
Msg::Select(index) => commands.ble_connect(&s.devices[index], Msg::Link),
Msg::Link(Ok(BleEvent::Connected(services))) => s.services = services,
Msg::Read(attribute) => commands.ble_read(attribute, Msg::Value),
Msg::Write(attribute, bytes) => commands.ble_write(attribute, bytes, Msg::Written),
Msg::Watch(attribute) => commands.ble_subscribe(attribute, Msg::Watching),
Msg::Link(Ok(BleEvent::Notification(attribute, value))) => s.changed(attribute, value.0),
Msg::StopWatching(attribute) => commands.ble_unsubscribe(attribute, Msg::Stopped),
Msg::Leave => commands.ble_close(),
```

Pass a 16-, 32- or canonical 128-bit service UUID. Scans last five seconds and return up to 64 distinct `BleDevice`s, not persistent addresses. Ask the user to choose a device; its name isn't proof of identity. A new scan, connection, close or background transition invalidates the previous results.

`ble_connect` delivers `Result<BleEvent, RadioError>` repeatedly. `Connected` includes `BleService`s and their `BleCharacteristic`s. Compare canonical UUIDs with `ble_uuid("2a19")` and use the characteristic's `attribute` handle, not its UUID, for operations. Check `readable`, `writable` and `notifiable`. Reads return `Vec<u8>`; writes and subscription changes return `()`, all wrapped in `Result`. Wait for the previous operation to finish. Unsubscribe before reading a subscribed characteristic. The connection's first error is terminal; discard its handles. `ble_close` cancels pending work, ends subscriptions and disconnects.

### NFC Data Exchange Format

```rust,ignore
Msg::Read => commands.read_ndef(Msg::Records),
Msg::Records(Ok(records)) => {
    s.text = records.iter().find_map(NdefRecord::as_text).map(str::to_owned);
}
Msg::ConfirmedReplace => commands.write_ndef(vec![NdefRecord::text("Hello")], Msg::Written),
Msg::Cancel => commands.cancel_ndef(),
```

Use one already formatted NDEF tag you own. Read returns the records of one message; `as_text` recognizes UTF-8 Text RTD. For other records use `tnf`, `kind`, `id` and `payload`. Treat all inputs as untrusted; don't log payloads or open links automatically. Writing **replaces the entire message**. Confirm first. `Ok(())` means the platform acknowledged the write. Cancellation or a lost connection cannot undo a write already sent.

Handle `RadioError` in each reply: for example, `Unavailable` for missing hardware, iOS simulator or absent configuration, `Disabled` for a radio that's off, `Denied` for access restrictions, `Busy`, `Timeout` or `Cancelled`. Stop both services on leaving the relevant page. Backgrounding cancels active work; Android also ends reader mode on pause. Nothing restarts automatically.

In `Tester`, use `app.take_radio_requests()` to inspect `EffectKind::Radio` and `app.answer(&effect, Reply::Radio(…))` for synthetic results. Reuse the connect effect for `RadioReply::Bluetooth` notifications and a final `Err(RadioError::Disconnected)`. See the [headless tests](../crates/rust-native-phone-core/tests/radios.rs).

## Background location and geofences

A session continues a walk the user started while the app was open. A geofence reports entry and exit without a continuous session. Neither changes `v.watch_location`. The [Gallery example](../examples/gallery/src/background_location.rs) uses `Tester` and a sample garden, so you can try both without sharing a location.

Enable only what the app uses. Omit `UIBackgroundModes` and `background-location` for geofences alone. Omit the Always description and `geofencing` for sessions alone. On Android both options include coarse and fine permissions; only geofencing adds `ACCESS_BACKGROUND_LOCATION`.

```toml
[package.metadata.phone.ios.info-plist]
NSLocationWhenInUseUsageDescription = "Show where you are on your walk."
UIBackgroundModes = ["location"]
NSLocationAlwaysAndWhenInUseUsageDescription = "Tell you when you enter or leave a garden you chose, even when the app is closed."

[package.metadata.phone.android]
background-location = true
geofencing = true
```

Install one app-wide handler. It doesn't ask for permission or start anything.

```rust,ignore
App::new(state, view, update).on_background_location(Msg::LocationEvent)

// In update, in response to separate user actions:
Msg::Check => commands.background_location_status(Msg::Status),
Msg::StartWalk => commands.start_background_location(Msg::Status),
Msg::EndWalk => commands.stop_background_location(Msg::Status),
Msg::AskAlways => commands.request_background_location_permission(Msg::Status),
Msg::WatchGarden => {
    let circle = Geofence::new("garden", Coordinate::new(51.5, -0.1), 200.0);
    match circle {
        Ok(fence) => commands.monitor_geofence(fence, Msg::Status),
        Err(error) => s.problem = Some(error.to_string()),
    }
}
Msg::RemoveGarden => commands.stop_geofence("garden", Msg::Status),
Msg::Status(Ok(status)) => {
    s.permission = status.permission;
    s.walking = status.updating;
    s.regions = status.geofences;
}
Msg::Status(Err(error)) => s.problem = Some(error.to_string()),
Msg::LocationEvent(event) => match event {
    BackgroundLocationEvent::Position(point) => s.position = Some(point),
    BackgroundLocationEvent::Entered(id) => s.inside = Some(id),
    BackgroundLocationEvent::Exited(_) => s.inside = None,
    BackgroundLocationEvent::Stopped => s.walking = false,
    BackgroundLocationEvent::Failed(error) => {
        s.problem = Some(error.to_string());
        commands.background_location_status(Msg::Status);
    }
}
```

1. Explain the feature, then obtain foreground access first with `location` or `watch_location`. Check `BackgroundLocationPermission`: `NotDetermined`, `Denied`, `WhenInUse` or `Always`. Checking never prompts.
2. For a walk, offer Start and Stop. Start only in the foreground. `WhenInUse` is enough. iOS shows its location indicator. Android uses a location foreground service with an ongoing notification and a Stop action. Request notification permission separately with `request_notification_permission` before starting on Android 13+. A blocked notification or channel gives `NotificationsDisabled` on Android.
3. For a geofence, explain why access is needed outside a walk. Ask for the upgrade separately. Android 10 asks directly; Android 11+ opens app settings, where the user can select **Permissions → Location → Allow all the time**. Android 9 already covers background access. iOS may defer or suppress a repeated upgrade prompt. Check the returned snapshot and recheck on return to the app. A completed request doesn't mean the user agreed.
4. Monitor only after explicit consent, with `Always` and precise location. Use `background_location_status` to list registered names even when no session is running. Stop each region separately; stopping the walk leaves geofences in place. Use opaque names, not addresses. `Busy` means a registration is pending or a name is taken. `Limit`, `InvalidRegion`, `Denied` and `Unavailable` distinguish capacity, bad input, authorization and service or configuration failures.

In `Tester`, answer with `app.reply(Reply::BackgroundLocation(Ok(status)))` or an error. Send `app.background_location_event(BackgroundLocationEvent::Entered("garden".into()))` even before the first tap to test cold delivery.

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

### Point size and line height

`v.label` and `v.number` can override either metric. `line_height` sets the height of each line, not the whole view. Explicit values stay fixed unless you add `scale_with`:

```rust,ignore
v.label("08:45")
    .font("platform-digits.ttf")
    .font_size(28.0)
    .line_height(36.5)
    .letter_spacing(-0.5);

v.label("Birch and beech\nBirk og bøg")
    .font_size(19.5)
    .line_height(26.25)
    .scale_with(TextStyle::Body);
```

The second label follows the Body Dynamic Type curve on iOS and the phone's font scale on Android. Letter spacing stays in points. Omit `font_size` to keep the native style's scalable size. Omit `line_height` for the font's natural spacing. Nonpositive or nonfinite sizes restore those defaults.

Open **Text and images** in Gallery and change the phone's text size to compare them. In `Tester`, inspect `font_size`, `line_height` and `scale_with` on `Element::Label` for the values before scaling.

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

For more than two colors, or to fade the background without dimming the content, give each stop a position, color and alpha. Add `clip()` on the parent to cut its children to the same outline as the fill:

```rust,ignore
v.row(|v| {
    v.column(|_| {}).height(80.0).width_weight(2.0)
        .linear_gradient(GradientDirection::Horizontal, [
            GradientStop::new(0.0, Color::Accent, 1.0),
            GradientStop::new(0.4, Color::Accent, 0.5),
            GradientStop::new(1.0, Color::Secondary, 0.2),
        ]);
    v.spacer().width(12.0);
    v.column(|_| {}).height(80.0).width_weight(1.0).background(Color::Accent);
})
.spacing(4.0)
.corners([20.0, 4.0, 20.0, 4.0])
.clip();
```

`GradientDirection` also has `Vertical` and `Diagonal`. Positions and alpha are clamped to 0–1. Stops are sorted and the outer colors extend to the edges. One stop fills the stack; an empty set falls back to its background. See [Gallery → Color balance](../examples/gallery/src/surface.rs) for reusable swatches.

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
## Web pages and sign-in

`commands.open_web_page("https://www.rust-lang.org", Msg::Opened)` opens Safari View Controller on iOS and a Custom Tab on Android. `Opened(bool)` says whether the page could be presented, not whether it loaded. This is for HTTPS pages the user reads. For sign-in, use the dedicated commands below.

### Browser sign-in with PKCE

Register a custom redirect such as `com.example.notes://login` with the provider. Set `scheme = "com.example.notes"` under `[package.metadata.phone]`. Make a fresh request on each press:

```rust,ignore
let request = OAuth::new(authorization_url, public_client_id, "com.example.notes://login", "openid email")?;
commands.sign_in_with_browser(request, Msg::BrowserResult);
```

`OAuth::new` adds `response_type=code`, a random state and an S256 challenge. Extra provider parameters can go in the HTTPS authorization URL. The verifier stays in memory. iOS uses `ASWebAuthenticationSession`; Android uses a Custom Tab and consumes the matching link before `App::on_link`.

`BrowserResult(Result<OAuthCallback, SignInError>)` gets the full `link`, decoded `code` and `verifier` only after the redirect and state match. Exchange the code with the same redirect URI and `code_verifier`. Never put a client secret in a phone app. A user dismissal returns `Cancelled`, an OAuth error `Denied`, and a mismatched or ambiguous answer `InvalidCallback`.

### Apple and Google

```rust,ignore
// In view
ios! { v.apple_sign_in_button(Msg::Apple); }
android! { v.button("Sign in with Google", Msg::Google); }

// In update, in the corresponding press handler
ios! { commands.sign_in_with_apple(nonce, Msg::AppleResult); }
android! { commands.sign_in_with_google(web_client_id, nonce, Msg::GoogleResult); }
```

Use a fresh nonce from your server or `sign_in_nonce()?`. Both commands pass the supplied string unchanged. Have your server verify the token's signature, issuer, audience, expiry and nonce before treating anyone as signed in. Don't print the link, code, verifier or tokens.

On iOS, enable Sign in with Apple for the app ID and sign with a provisioning profile that includes it. `AppleResult(Result<AppleCredential, SignInError>)` carries the user identifier, identity token, authorization code and any shared name and email. Apple may only send those details once. Keep the user identifier and call `commands.apple_credential_state(user, Msg::AppleState)` on later launches. The result is `Authorized`, `Revoked`, `NotFound`, `Transferred` or a service error.

On Android, register the app's package and signing certificate with Google. Pass the **web** client ID for your server, not the Android client ID. `GoogleResult(Result<GoogleCredential, SignInError>)` carries the ID token returned by Credential Manager. Reinstall `cargo-phone` when upgrading so Gradle includes the browser and credential libraries.

Try this with your own public client settings on Gallery's Sign-in and preferences page. See [the account example](../examples/journey/src/account.rs) for build-time configuration. The examples discard credentials rather than creating a server session.

On a computer, `Tester` supports both platforms' controls and replies. `take_sign_ins()` returns the pending requests. For a browser request, copy `state` from its URL into a test callback and `answer` with `Reply::BrowserSignIn(Ok(BrowserLink(link)))`.

## Biometrics

Use local authentication to ask the phone to verify its owner before an action. Opt in on each platform. Add the Android permission to any you already declare. Reinstall `cargo-phone` when upgrading: it removes biometric permissions contributed by AndroidX from apps that haven't requested them.

```toml
[package.metadata.phone.ios.info-plist]
NSFaceIDUsageDescription = "Verify the device owner before showing a private note."

[package.metadata.phone.android]
permissions = ["android.permission.USE_BIOMETRIC"]
```

`AuthenticationPolicy::BiometricsOnly` requires Face ID or Touch ID on iOS, or a strong (Class 3) biometric on Android. `BiometricsOrDeviceCredential` also accepts the device passcode, PIN, pattern or password. It can succeed **without** a biometric enrolled. Check the same policy you intend to use.

```rust,ignore
// In update, with s.prompt: Option<AuthenticationId>
let policy = AuthenticationPolicy::BiometricsOnly;
match msg {
    Msg::Check => commands.authentication_availability(policy, Msg::Availability),
    Msg::Availability(result) => s.available = result.is_ok(),
    Msg::ShowNote => {
        s.prompt = Some(commands.authenticate(policy, "Show the private note", Msg::Verified));
    }
    Msg::Verified(result) => {
        s.prompt = None;
        s.show_note = result.is_ok();
    }
    Msg::Leave => {
        s.show_note = false;
        if let Some(id) = s.prompt.take() {
            commands.cancel_authentication(id);
        }
    }
}
```

Both messages carry `Result<(), AuthenticationError>`. The availability check never prompts or verifies anyone. Call `authenticate` after a user action with a nonblank, localized reason. LocalAuthentication on iOS and AndroidX BiometricPrompt on Android own the prompt and retries. `NotConfigured` means the app didn't opt in. `NotEnrolled`, `LockedOut`, `Denied` and `Unavailable` describe different failures. iOS may report disabled Face ID access as `Unavailable`. Don't silently retry with a weaker policy.

User dismissal returns `Cancelled`; a system interruption can return `Interrupted`. An overlapping prompt returns `Busy`. Cancelling by id suppresses the message, including a late success. See [Gallery → Biometrics](../examples/gallery/src/biometrics.rs) for both policies. In `Tester`, use `reply(Reply::AuthenticationAvailability(Ok(())))` for a check and `reply(Reply::Authentication(Err(AuthenticationError::LockedOut)))` for a failed prompt. `take_authentications()` lets you inspect and `answer` them individually.

## Purchases and subscriptions

Update `cargo-phone` alongside the framework, configure your products in the stores, then opt in:

```toml
[package.metadata.phone]
purchases = true
```

This links the Swift-only StoreKit 2 API on iOS and includes Google Play Billing 9.2.1 on Android. The Play library supplies its billing permission. Without the setting the commands report `StoreError::Unsupported`. Gallery’s **Purchases and subscriptions** page only reads the catalog or owned items after a tap. Its sample identifiers need not exist in a store; it can't start checkout.

Register `app.on_purchase_update(Msg::Updates)` at launch, even if checkout is on a different screen. Use the same verification path for purchases returned directly, in updates and after a restore. In `update`:

```rust,ignore
Msg::Prices => commands.store_products(ProductKind::Subscription, ["sample.studio"], Msg::Products),
Msg::Buy(option) => commands.purchase(&option, Msg::Checkout),
Msg::Refresh => commands.owned_purchases(Msg::Owned),
Msg::Restore => commands.restore_purchases(Msg::Owned),
```

`Products(Result<Vec<StoreProduct>, StoreError>)` contains the available options. Use `ProductKind::OneTime` for consumables and permanent unlocks. Query up to 20 IDs of one kind at a time. Show the store's localized `name` and `price`, and explain the subscription `period` (for example `P1M` means one month). Play can return multiple base plans for one product; keep the selected option. Checkout looks it up again. Refresh stale prices on `ProductUnavailable`.

`Checkout(Result<PurchaseOutcome, StoreError>)` distinguishes `Cancelled`, `Pending`, `Purchased(purchase)` and, on iOS, `Unverified(purchase)`. Pending payments and Ask to Buy can complete outside the app. Don't retry checkout automatically.

`Updates` and `Owned` take `Result<Vec<Purchase>, StoreError>`. Updates can repeat and aren't a replacement for a full refresh. StoreKit listens for transactions and replays unfinished work. Play listens for changes and queries purchases on resume. `owned_purchases` reads current StoreKit entitlements or Play purchases (including pending and suspended items). Reserve `restore_purchases` for a Restore button: it also calls `AppStore.sync()` on iOS, which can prompt for authentication. Consumed items aren't restored.

### Verification and delivery

**No client result grants access.** Check `PurchaseState`, then send `purchase.proof` over an authenticated connection to your server. Never log proofs or put store credentials in an app. Match `PurchaseProof` variants inside `ios!` or `android!` as appropriate:

- `StoreKit { signed_transaction, verified, .. }`: reject a failed local check. Verify the signed JWS with Apple's App Store Server Library and check the app, environment, product, transaction, quantity, expiry and revocation. `ios! { commands.subscription_status("sample.studio", Msg::Owned); }` returns the group's latest transactions, including inactive plans. `subscription` distinguishes subscribed, grace period, billing retry, expiration and revocation when available.
- `Play { token, acknowledged }`: verify the purchase token with the Google Play Developer API for your package and products. Check payment and subscription state, quantities and linked replacements. Play's renewal flag and `Suspended` are hints. `NotRenewing` doesn't mean expired. Use the server for grace, pause, hold and expiry dates.

Bind purchases to the authenticated account and record delivery idempotently. Multiple Play items can share one token; check and deliver them together. Reconcile renewals, refunds and revocations with the store servers. Never grant or finish pending, rejected or revoked purchases.

Only **after verification and durable delivery**, call `commands.finish_purchase(&purchase, Msg::Finished)` to finish an unfinished StoreKit transaction or acknowledge an unacknowledged Play purchase. For a Play consumable use `commands.consume_purchase` instead, inside `android!`. Prefer server-side Play acknowledgement or consumption when available; don't do both. Acknowledge within Play's deadline (normally three days after payment completes). Both commands return `Err(StoreError::NotFinishable)` immediately for ineligible local states; if queued, `Finished(Result<(), StoreError>)` reports the native result. Reconcile failures before retrying and don't deliver twice.

Test without accounts using `Tester::take_store_requests` and `answer` with `Reply::Store(StoreReply::…)`. Inject delayed transactions with `purchase_update`. See the [synthetic flows](../crates/rust-native-phone-core/tests/purchases.rs).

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

## Audio and video

Add `features = ["media"]` to the `rust-native-phone` dependency. For bundled files set `assets = "assets"` under `[package.metadata.phone]`. The player uses AVPlayer on iOS and MediaPlayer on Android. Nothing plays or contacts a server until you call `play`.

```rust
use rust_native_phone::{Commands, MediaEvent, MediaSource, View};
use std::time::Duration;

enum Msg { Play, Pause, Jump, Playback(MediaEvent) }

fn view(last: &Option<MediaEvent>, v: &mut View<Msg>) {
    v.video("clip", MediaSource::asset("sunrise.mp4"), Msg::Playback)
        .height(200.0)
        .accessibility("Sunrise over rolling hills");
    v.button("Play", Msg::Play);
    v.button("Pause", Msg::Pause);
    v.button("Go to 3 seconds", Msg::Jump);
    if let Some(event) = last {
        v.label(format!("{} seconds", event.position.as_secs()));
    }
}

fn update(last: &mut Option<MediaEvent>, msg: Msg, commands: &mut Commands<Msg>) {
    match msg {
        Msg::Play => commands.play("clip"),
        Msg::Pause => commands.pause("clip"),
        Msg::Jump => commands.seek("clip", Duration::from_secs(3)),
        Msg::Playback(event) => *last = Some(event),
    }
}
```

For audio, replace the video with `v.audio("clip", MediaSource::asset("sample.m4a"), Msg::Playback);`. Use `MediaSource::file(path)` for an absolute path the app can read, or `MediaSource::https(url)` for a trusted HTTPS URL without embedded credentials. The server sees the request, including any query string. Check links from other people. Neither player needs microphone or photo permissions.

Give each player a unique, nonempty key. Commands target the mounted player after rendering. Seeking before play sets the start position. `MediaEvent` reports `position`, `duration` (`None` if unknown) and `state`: `Loading`, `Playing`, `Paused`, `Completed` or `Failed(MediaError)`. Expect progress about four times a second during playback. Play again to replay or retry. Label the video and provide accessible buttons, a transcript or captions as appropriate.

The system can pause playback when the app leaves the foreground, another app needs audio or headphones disconnect. Resume explicitly. Removing the player or changing its source releases it. Pause it yourself when keeping it mounted behind a different screen.

Try **Audio and video** in Gallery. The clips are an original silent sunrise and a low-volume noise signal. **Error** opens a deliberately missing file. `Tester::media(key)` inspects a player, `take_effects()` records commands, and `media_event(key, event)` delivers a snapshot without opening the file.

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

## Documents

Let the user choose files or save a new copy. No storage permission or manifest setting is needed. Try **Documents** in [Gallery](../examples/gallery/src/documents.rs): save two text samples locally, then open them together.

```rust,ignore
// In update
Msg::Open => {
    let picker = DocumentPicker::new(["text/plain", "application/pdf"])
        .expect("valid MIME types")
        .multiple();
    commands.pick_documents(picker, Msg::Opened);
}
Msg::Save => {
    let file = DocumentExport::new("notes.txt", "text/plain", "Notes\n")
        .expect("small text file");
    commands.export_document(file, Msg::Saved);
}
Msg::Opened(Ok(files)) => s.files = files,
Msg::Saved(Ok(())) => s.status = "Saved".into(),
Msg::Opened(Err(DocumentError::Cancelled)) | Msg::Saved(Err(DocumentError::Cancelled)) => {}
Msg::Opened(Err(error)) | Msg::Saved(Err(error)) => s.status = error.to_string(),
```

`DocumentPicker::default()` accepts any one file. `new` takes concrete MIME types without parameters. Skip `.multiple()` for one selection. Filters help the user browse; check the bytes yourself before using them. For dynamic names, types and data, handle the constructors’ `Result` rather than calling `expect`.

`Opened` receives `Result<Vec<Document>, DocumentError>`. Each `document.path()` points to a private temporary copy, not the original. Keep the `Document` alive while reading it. Dropping the last clone removes the copy. To keep one, use `commands.run` to copy it to `files::folder()` under a name you choose. Treat `document.name()` as an untrusted display label, never a path.

Android uses the system’s Open and Create Document actions and streams `content:` URIs through `ContentResolver`. iOS coordinates reads while the selected URL’s security scope is open. It exports a staged copy using the suggested name’s extension, so match the extension to the MIME type. `Saved` receives `Result<(), DocumentError>`; neither platform returns a permanent grant or destination path.

Use `Tester::reply` with `Reply::Documents(Ok(vec![Document::new("notes.txt", path)]))` or `Reply::DocumentExported(Err(DocumentError::Cancelled))`. Test files passed to `Document::new` aren’t deleted. `take_document_requests()` lets you inspect the requests and `answer` each by token.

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

### Permission and push

You can check permission without prompting or ask without scheduling anything:

```rust,ignore
Msg::Check => commands.notification_permission(Msg::Status),
Msg::Allow => commands.request_notification_permission(Msg::Decided),
Msg::Status(status) => s.permission = status,
Msg::Decided(status) => {
    s.permission = status;
    if status.is_authorized() {
        commands.register_push();
    }
}
```

`NotificationPermission` distinguishes `NotDetermined`, `Denied`, `Authorized` and `Unavailable`. On iOS, quiet (`Provisional`) and temporary (`Ephemeral`) permission also count as authorized. Android 13 and later can prompt. Android doesn't distinguish a first request from every kind of refusal, so the app remembers whether the user has answered.

For notifications from a server, subscribe once, not on each screen:

```rust,ignore
App::new(state, view, update).on_push(Msg::Push)

// in update
Msg::Push(PushEvent::Registered { service, token }) => {
    // Send both to your server over HTTPS whenever the token changes.
    s.registration = Some((service, token));
}
Msg::Push(PushEvent::RegistrationFailed(error)) => s.problem = Some(error.to_string()),
Msg::Push(PushEvent::Received(json)) => s.latest = Some(json),
Msg::Push(PushEvent::Opened(json)) => open_alert(s, &json),
```

`on_push` registers again at launch if permission is already granted. It never prompts. `register_push()` retries explicitly. An unconfigured build reports `PushError::NotConfigured`; local notifications still work. `Received` is for deliveries while the app is open. `Opened` is for taps, even when the tap starts the app. Both carry JSON, not just a link. Treat it as untrusted input. Don't log payloads or tokens.

On iOS, enable Push Notifications for the app ID and sign with a matching profile and `aps-environment` entitlement. `PushService::ApnsSandbox` and `PushService::ApnsProduction` follow the signing environment, not the Rust build profile. APNs tokens are lowercase hex. The payload is the complete `userInfo` dictionary, including `aps`.

On Android, download the matching Android **client** configuration from Firebase. Keep it out of version control. Never put server credentials in the app.

```toml
[package.metadata.phone.android]
google-services = "android/google-services.json"
```

Only this setting adds Firebase Messaging, its Gradle plugin and service. It also enables notifications. `PushService::Fcm` tokens are opaque strings. Send FCM **data messages** with `title`, `body` and any other string fields, for example `{"data":{"title":"Line 4","body":"Use platform 2","trip":"4"}}`. Journey shows the body. The framework shows a notification if either title or body is present and passes the full data through on a tap, along with FCM metadata. If you send a separate `notification` block, Firebase itself handles background display and removes display fields before the tap reaches the app. Put everything the app needs in `data`.

In a test, answer permission commands with `app.reply(Reply::NotificationPermission(NotificationPermission::Authorized))`. Use `app.push_event(PushEvent::Opened(json))` to simulate a tap. See [Journey's trip alerts](../examples/journey/src/alerts.rs).

## Live Activities and ongoing notifications

See [Gallery](../examples/gallery/src/activities.rs) for a transfer with a progress bar, and [Journey](../examples/journey/src/tracking.rs) for a trip that can resume after launch.

### iOS

Keep your `ActivityAttributes` and SwiftUI `ActivityConfiguration` in the widget extension. Point `sources` at the shared Swift files that define the attributes and their dependencies, **not** the widget's `@main`. Paths start at the app's `Cargo.toml`. The same attributes file compiles into both targets, without a generated replacement.

```toml
[package.metadata.phone.ios.live-activity]
attributes = "TransferAttributes"
sources = ["widget/TransferAttributes.swift"]

[[package.metadata.phone.ios.extensions]]
name = "TransferWidget"
id = "com.example.transfer.widget"
folder = "widget"
```

`cargo phone` links the ActivityKit bridge and sets `NSSupportsLiveActivities`. Use iOS 16.2 or later. Pass JSON that decodes as your own Swift types with the default `JSONDecoder` (including its date format). For [this model](../examples/gallery/widget/TransferAttributes.swift):

```rust,ignore
ios! {
    let content = ActivityContent::new(r#"{"percent":25}"#)
        .stale_at(SystemTime::now() + Duration::from_secs(300));
    commands.start_activity(r#"{"title":"Photo transfer"}"#, content, false, Msg::Started);
}
```

Start in the foreground. `Msg::Started` receives `Result<String, String>`: save the id on success. Later, call `commands.update_activity(&id, content, Msg::Updated)` with the entire new state, or `commands.end_activity(&id, Msg::Ended)` to dismiss it immediately. Both return the id or an error. A stale date marks information out of date, not finished.

`commands.list_activities(Msg::Listed)` returns `Result<Vec<LiveActivity>, String>` with ids, attributes, current content and stale status. Use it on launch or when returning to the app. To test, use `Tester::reply` with `Reply::Activities` for lists and `Reply::Activity` for changes.

For APNs updates, sign with the push entitlement and a matching profile, pass `true` instead of `false` when starting, and register `app.on_activity_token(Msg::ActivityToken)`. It sends `ActivityToken { id, token }` for existing activities at launch and when a token changes. Replace that id's token on your server over HTTPS. Never log it. `Tester::activity_token` simulates this event. Journey only shows whether a token arrived; it sends nothing.

### Android

Set `notifications = true` under `[package.metadata.phone]`. Reuse the same id for each update:

```rust,ignore
android! {
    let item = Notification::new("transfer", "Photo transfer")
        .body("25 of 100 photos").ongoing(25);
    commands.notify(item, Msg::Allowed);
}
```

`commands.ongoing_progress("transfer", Msg::Progress)` reads the current percentage or `None` if dismissed. In tests, reply with `Reply::OngoingProgress(Some(25))`. Call `commands.cancel_notification("transfer")` to remove it.

Android 16 uses `Notification.ProgressStyle`; older versions use a standard ongoing progress bar. For eligible user-initiated live updates, add `android.permission.POST_PROMOTED_NOTIFICATIONS` to `permissions` under `[package.metadata.phone.android]`. The system and user decide whether to promote it.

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

A new fetch cancels that query's previous request, so a slow answer can't replace a newer one. Call `s.posts.cancel(commands)` to stop a refresh and keep the old data. Add `serde` with its `derive` feature to your app for the types.

Requests can carry more:

```rust,ignore
Request::post("https://example.com/posts")
    .bearer(&token)
    .json(&NewPost { title })
    .timeout(Duration::from_secs(10))
```

For a single answer that isn't kept, such as after saving a form, use `commands.fetch_json(request, Msg::Saved)`, or `commands.fetch` for the raw response. JSON is read on the UI thread. For very large answers, take the raw response and read it in `commands.run`.

Answers and cookies aren't saved on the phone. To show something before the first answer arrives, save it with `storage` and start with `Query::with_data`. Apps that don't need JSON can leave it out with `default-features = false`.

### Headers and cancellation

`commands.fetch` returns a `RequestId`. Keep it in the state if the user can stop the request. `fetch_json` and `stream_lines` return one too.

```rust,ignore
Msg::Load => {
    s.loading = Some(commands.fetch(Request::get(URL), Msg::Loaded));
}
Msg::Loaded(answer) => {
    s.loading = None;
    if let Ok(response) = answer {
        s.etag = response.header("ETag").map(str::to_owned);
    }
}
Msg::Stop => {
    if let Some(id) = s.loading.take() {
        commands.cancel_request(id);
    }
}
```

`header` finds the first value without caring about case. `response.headers` holds all the name and value pairs the phone reports, including those on a 404. A cancellation stops the native task and drops queued replies. It sends no message and can't undo work the server has already done.

### Server-sent events

`stream_lines` sends messages while the connection is still open. For a feed with one `data:` field per event:

```rust,ignore
Msg::Listen => {
    let request = Request::get(URL).header("Accept", "text/event-stream");
    s.feed = Some(commands.stream_lines(request, Msg::Feed));
}
Msg::Feed(StreamEvent::Opened(response)) => {
    if !response.is_success() {
        if let Some(id) = s.feed.take() {
            commands.cancel_request(id);
        }
    }
}
Msg::Feed(StreamEvent::Line(line)) => {
    if let Some(data) = line.strip_prefix("data:") {
        s.pending = Some(data.strip_prefix(' ').unwrap_or(data).to_owned());
    } else if line.is_empty() {
        if let Some(data) = s.pending.take() {
            s.latest = Some(data);
        }
    }
}
Msg::Feed(StreamEvent::Finished | StreamEvent::Failed(_)) => {
    s.feed = None;
    s.pending = None;
}
```

`Opened` has the status, headers and an empty body. Lines keep their spaces and lose just the line ending (CR, LF or CRLF). One leading UTF-8 byte order mark is ignored. Split characters stay intact and invalid bytes become `�`. A clean end sends any last unterminated line, then `Finished`. A connection error sends `Failed` instead and drops the partial line.

In `Tester`, answer the same stream with `Reply::Response(Ok(Response { status: 200, headers: vec![], body: vec![] }))`, then `Reply::Chunk(b"data: hello\n\n".to_vec())` and `Reply::Done`. Use `take_requests` and `answer` to interleave requests or simulate a late reply after cancellation. [Journey](../examples/journey/src/live_updates.rs) shows how to stop a feed when leaving its screen.

## Async tasks

Add `"async"` to the `features` of your `rust-native-phone` dependency. `spawn` polls a future on shared Tokio workers, then wakes the UI thread and sends the returned message to `update`. It needs no app-owned runtime.

```rust
Msg::Start => {
    s.task = Some(commands.spawn(async move {
        rust_native_phone::sleep(Duration::from_secs(3)).await;
        Msg::Loaded(load().await)
    }));
}
Msg::Stop => {
    if let Some(id) = s.task.take() {
        commands.cancel_task(id);
    }
}
Msg::Loaded(result) => {
    s.task = None;
    s.result = Some(result);
}
```

Keep the `TaskId` if you want to cancel. A future and its message must be `Send + 'static`. Move owned inputs into the future, not a reference to app state. Carry failures in the message, for example `Loaded(Result<Data, LoadError>)`. For slow blocking code, use `commands.run` instead.

Cancellation suppresses even an answer waiting in the inbox. The future is dropped when it next yields. Tasks belong to the running app, not to a page. Cancel on Back or in `on_lifecycle` if the work should stop there. In a test, `app.wait_for_wake(timeout)` waits for a worker and processes the inbox. `app.receive()` drains it without waiting.

## Background jobs

Use this for a short refresh the OS can start even if your app isn't open. Enable the `"background-jobs"` Cargo feature (includes `"async"`) and set `background-jobs = true` under `[package.metadata.phone]`. Update `cargo-phone` along with the library. Register one worker at module scope:

```rust
use rust_native_phone::{JobContext, JobError, background_job};

background_job!(refresh);

async fn refresh(job: JobContext) -> Result<(), JobError> {
    let data = load().await.map_err(|_| JobError::Failed)?;
    std::fs::write(job.folder.join("summary"), data).map_err(|_| JobError::Failed)
}
```

In `update`, call `commands.schedule_job(Duration::from_secs(900), Msg::Scheduled)` or `commands.cancel_job(Msg::Cancelled)`. Both answers are `Result<(), JobError>`. Scheduling replaces the pending request. `Ok(())` means the OS accepted it, not that the refresh happened. The delay is the earliest start, not an alarm. `Unavailable`, `Denied` and `Rejected` distinguish missing configuration, restrictions and a refused request.

`App::on_background_job(Msg::Finished)` reports the worker's result in the same process. Save results in `job.folder`, the app's private files directory. A cold Android start runs the worker **without** `main`, an Activity or the UI. Don't use `files::folder()`, platform storage or UI APIs from the worker. Check `job.deadline` and yield regularly. The framework gives it 20 seconds at most; the OS can stop it earlier (`Expired`). Cancelling active work reports `Cancelled`.

On iOS, `cargo-phone` adds the `fetch` background mode and a bundle-scoped `BGTaskScheduler` identifier. Android uses `JobScheduler` with a service protected by `BIND_JOB_SERVICE`, not a foreground service. Neither asks for notification permission. In `Tester`, answer the request with `app.reply(Reply::Job(Ok(())))` and separately deliver the outcome with `app.background_job(Err(JobError::Expired))`.

## WebSockets

Set `websockets = true` under `[package.metadata.phone]` to include OkHttp on Android. Without it Android reports `SocketError::Unavailable`. iOS uses `URLSession` without another dependency. Use `wss://` with normal certificate checks. Redirects, embedded credentials and fragments aren't supported.

```rust
Msg::Connect => {
    s.socket = Some(commands.web_socket(&s.address, Msg::Socket));
}
Msg::Socket(SocketEvent::Opened) => {
    if let Some(id) = s.socket {
        commands.send_socket(id, SocketMessage::Text("Hello".into()));
    }
}
Msg::Socket(SocketEvent::Message(message)) => s.last = Some(message),
Msg::Socket(SocketEvent::Closed { .. } | SocketEvent::Failed(_)) => s.socket = None,
```

Wait for `Opened` before sending text or `SocketMessage::Binary(bytes)`. `commands.close_socket(id)` requests a normal close and keeps listening for a final `Closed { code, reason }` or `Failed(error)`. `commands.cancel_socket(id)` aborts without another message. For several connections, take `app.take_sockets()` in a test and use `app.answer(&socket, Reply::WebSocket(event))` for each event.

## Commands

`update` asks for effects through `commands`. Answers come back as messages.

| Call | What it does |
| --- | --- |
| `alert`, `confirm` | Tell or ask the user |
| `fetch(request, Msg::Loaded)`, `fetch_json(…)` | Send an HTTPS request with the platform's networking |
| `stream_lines(request, Msg::Feed)` | Get the status and headers, then one message per line |
| `cancel_request(id)` | Stop a fetch or stream without another message |
| `run(move \|\| Msg::Done(work()))` | Do slow work on another thread |
| `spawn`, `cancel_task` | Run or cancel an async task in this process |
| `schedule_job`, `cancel_job` | Ask the OS to run a short refresh, or cancel it |
| `web_socket`, `send_socket`, `close_socket`, `cancel_socket` | Exchange messages on a secure WebSocket |
| `sender()` | Get a handle for sending messages from any thread, for sockets and sync loops |
| `after(delay, Msg::Tick)` | Wait |
| `haptic(Haptic::Success)` | Tap the user's finger |
| `play(key)`, `pause(key)`, `seek(key, position)` | Control an audio or video player (`media` feature) |
| `appearance(Appearance::System)` | Follow the system again after forcing light or dark mode |
| `notify(notification, Msg::Allowed)`, `cancel_notification("id")` | Show a notification now or later, or take it back |
| `notification_permission`, `request_notification_permission`, `register_push` | Check permission, ask for it, or register for remote notifications |
| `pick_photo(Msg::Photo)`, `take_photo(Msg::Photo)` | Get a photo from the user's library or camera |
| `pick_documents(picker, Msg::Opened)`, `export_document(file, Msg::Saved)` | Import selected files or save a copy |
| `location_permission(Msg::Permission)`, `location(timeout, Msg::Position)`, `location_fix(timeout, Msg::Fix)` | Check permission or get one position with or without accuracy |
| `ble_scan`, `ble_connect`, `ble_read`, `ble_write`, `ble_subscribe`, `ble_unsubscribe`, `ble_close` | Discover and use a foreground Bluetooth LE accessory |
| `read_ndef`, `write_ndef`, `cancel_ndef` | Read or replace one NFC tag's NDEF message |
| `copy`, `paste`, `share`, `open_url` | Work with other apps |
| `open_web_page`, `sign_in_with_browser` | Show a page or start an OAuth authorization code flow |
| `sign_in_with_apple`, `apple_credential_state`, `sign_in_with_google` | Use Apple on iOS or Google Credential Manager on Android |
| `authentication_availability`, `authenticate`, `cancel_authentication` | Check, request or cancel [local authentication](#biometrics) |
| `read_preference(key, Msg::Loaded)` | Read a typed value saved by this app |
| `focus("name")`, `hide_keyboard()` | Move the keyboard to the field with that key, or close it |
| `accessibility_focus("article")`, `announce("Saved")` | Request screen reader focus or an announcement |
| `scroll_to("day-14")` | Bring a keyed child or list row into view |
| `toast("Saved")` | Show a short message, only in Android builds |

`App::on_start` sends a message at launch, before the first screen shows. `App::on_lifecycle` sends a message when the app comes back or leaves the screen.

`device()` describes the phone. `device().has_haptics` is false on iPads, some tablets and simulators, where `haptic` does nothing.

## Translations

Put one UTF-8 `.strings` file per language in `assets`. Keys can be whole sentences. For example, `da.strings`:

```text
"Next departure" = "Næste afgang";
"Line %d to %@" = "Linje %d til %@";
"OK" = "Okay";
"Cancel" = "Annuller";
```

Load the files once. `include_str!` puts the text in the binary on both phones, so the app doesn't need to read a file while drawing a screen.

```rust,ignore
let app = App::new(state, view, update)
    .translations([
        ("en", include_str!("../assets/en.strings")),
        ("da", include_str!("../assets/da.strings")),
    ])?;

// in view
let text = v.strings();
v.label(text.get("Next departure"));
v.label(text.format("Line %d to %@", &[&4, &destination]));

// in update
Msg::Danish => commands.set_language(Some("da")),
Msg::FollowPhone => commands.set_language(None),
```

The phone's first language wins. The app tries `da-DK` before `da`, then the first file if neither matches. Switching languages redraws the screen without resetting state. Use `text.language()` for the matched tag and `text.follows_device()` for the switch. Save a preference yourself if it should survive a restart.

`get` and `format` return a missing key verbatim, even if another file has it. Put formatted sentences in every file, including English. `%@` and `%d` insert arguments in order, `%%` prints `%`. Quotes and backslashes can be escaped, and `//` and `/* … */` comments are allowed. A syntax error names the language and line.

Use `commands.strings()` for text in `update`. `alert` and `confirm` look up `OK` and `Cancel` automatically. An explicit `Confirm::cancel` wins. Test a launch with `Tester::with_device_language(app, "da-DK")`, then call `set_device_language("en")` on the tester.

### iOS permission prompts

iOS chooses the language for permission prompts, not `commands.set_language`. Keep the usage description in `info-plist` as a fallback. Include `resources/en.lproj` and `resources/da.lproj` in `[package.metadata.phone.ios]`'s `resources` list so each folder lands at the root of the app bundle. In each folder, put the translated descriptions in `InfoPlist.strings`, for example:

```text
"NSCameraUsageDescription" = "Tag et billede af din billet.";
```

## Keeping data

`storage` keeps small values, unencrypted. `files::folder()` is the app's own folder, for photos and documents. `secrets` keeps passwords and tokens in the Keychain on iOS, and encrypts them with a Keystore key on Android. Secrets don't move to another phone in a backup.

### Reading preferences from an earlier version

```rust,ignore
Msg::Restore => commands.read_preference("favorites", Msg::Favorites),
Msg::Favorites(Some(Preference::List(items))) => restore(items),
Msg::Favorites(_) => {}
```

On iOS this reads `UserDefaults.standard` directly, including values saved by Swift under the same bundle ID. `Preference` distinguishes `Bool`, `Integer` (`i64`), `Real` (`f64`), `Text`, `List`, `Dictionary` and `Data` (raw bytes). Lists and dictionaries may contain other values. Decode `Data` yourself using the format the old app wrote. A missing key or unsupported value returns `None`.

On Android the source is the `app` SharedPreferences file. Booleans, integers, floats and strings keep their types, and string sets become sorted lists. SharedPreferences has no dictionaries or byte arrays. Use a string starting with `json:` for a JSON list or dictionary, or `base64:` for bytes in standard padded Base64. These prefixes only apply to `read_preference`. `storage::get` still reads strings as written. No migration writes or renames anything in the Keychain.

Use `tester.reply(Reply::Preference(Some(Preference::Bool(false))))` to test a saved switch separately from a missing key.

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

## Rebuilds, previews and inspection

`cargo phone run --watch` rebuilds, installs and restarts the app when a file changes. It reports the time through installation, not time to first frame. Editing existing `.rs` files reuses Cargo package metadata and already scaled icons. Cargo still checks dependencies and rebuilds changed code. Adding or removing files, changing a manifest or editing resources refreshes the project.

Try [Gallery](../examples/gallery/src/devtools.rs) from this workspace with a matching version of `cargo-phone`:

```sh
cargo phone run ios -p gallery --preview buttons --watch --reload --inspect
cargo phone run android -p gallery --preview choices --inspect
```

`buttons` opens just the native Buttons controls with three presses. Tap **Filled**, edit a label in `pages.rs` and save. After the new app starts, the count should still be four. Without `--preview`, Gallery restores the same counter only if you left the Buttons page open. `choices` opens Switches and pickers with sample values and no reload hook.

`--inspect` prints the Rust view tree to the local run console when its structure or reported layout changes. Match input lines such as `#4 Press` to the numbered views. Indentation shows parents; `keyed` means a key exists. Text, key strings, accessibility labels, input values and message contents stay out of this report.

Register a separate `App` factory for each preview. Names take 1–64 ASCII letters, digits, hyphens or underscores. Use the main app's state and message types, but give it its own sample state, view and update function. Only the selected app runs its launch hooks. Code in `main` before `run` still executes, and commands issued by the preview are **real**. Use local sample data and keep service calls out of preview setup and updates. Unknown names show the available previews instead of starting the main app.

```rust
use rust_native_phone::{App, Commands, View};

enum Msg { Add, Restore(u8) }

fn view(n: &u8, v: &mut View<Msg>) {
    v.label(format!("Count: {n}"));
    v.button("Add", Msg::Add);
}

fn update(n: &mut u8, msg: Msg, _: &mut Commands<Msg>) {
    *n = match msg {
        Msg::Add => n.saturating_add(1),
        Msg::Restore(value) => value,
    };
}

fn main() {
    let app = App::new(0, view, update);
    #[cfg(debug_assertions)]
    let app = app.preview("counter", || {
        App::new(3, view, update).on_reload(
            |n| Some(vec![1, *n]),
            |bytes| match bytes {
                [1, n] => Some(Msg::Restore(*n)),
                _ => None,
            },
        )
    });
    rust_native_phone::run(app);
}
```

`--reload` requires `--watch` and `on_reload` on the **selected** app. After each render, the first function chooses up to 4096 bytes of non-sensitive state. Use a format version (here `1`) and save only what you need, never tokens, passwords, user input or a dump of the whole model. Return `None` to clear the checkpoint. Changed bytes are written to the app's private cache, not sent to the computer. After a restart the second function can reject the bytes with `None`, or return a message sent after `on_start` and before the first render.

In debug tests, `Tester::preview(app, "counter")` returns `None` for unknown names. `tester.inspect()` returns the redacted tree. `tester.reload(new_app)` constructs a new tester, passing the selected bytes in memory without touching disk.

## Running on an iOS simulator

On a Mac with Xcode, run `cargo phone run ios` from the app folder. The CLI uses the selected Xcode, including `DEVELOPER_DIR`. If only Command Line Tools are selected, it looks for Xcode in `/Applications`. It never changes the system selection.

On the first run, the CLI asks before each setup step it needs: downloading and installing a compatible iOS runtime (several GB), creating a simulator or adding the Rust simulator target with `rustup`. Press Return to decline. In CI or without an interactive terminal it prints the needed command instead. `cargo phone doctor` checks Xcode, the SDK, runtimes, available simulators and Rust targets without making changes.

```sh
cargo phone devices
cargo phone run ios --on "iPhone 18 Pro"
cargo phone run ios --on <UDID> --watch
```

Without `--on`, the CLI uses a booted simulator first, then prefers an iPhone on the newest available runtime that meets the app's `minimum`. Use a UDID to distinguish simulators with the same name. `--watch` keeps using that simulator without raising its window on each save.

Xcode 27 opens the selected simulator in Device Hub. Older versions use Simulator.app. If the window can't open, the CLI warns and continues installing and launching the app. A failed boot, install or launch is still an error.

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

## Shipping an iOS app

Use [Journey](../examples/journey) as a starting point. `assets` is still for files beneath `assets/`. Each file or folder in `ios.resources` goes into the root of the app bundle under its own name. For example, `resources/da.lproj/InfoPlist.strings` becomes `da.lproj/InfoPlist.strings` when you include the `da.lproj` folder. Only include files you intend to ship. The CLI refuses symlinks and names reserved for the build.

```toml
[package.metadata.phone]
id = "org.example.transit"
icon = "icon.png"
build = 12

[package.metadata.phone.ios]
resources = ["resources/PrivacyInfo.xcprivacy", "resources/en.lproj", "resources/da.lproj"]
entitlements = { aps-environment = "auto", "com.apple.developer.applesignin" = ["Default"] }

[[package.metadata.phone.ios.extensions]]
name = "Timetable"
id = "org.example.transit.timetable"
folder = "widget"
```

The CLI compiles a square, opaque PNG (at least 1024 pixels) with Apple's asset catalog compiler. It derives the SDK, build and Xcode fields from the selected Xcode. Review your privacy manifest against the APIs and data **your** app uses. Permission explanations belong in `ios.info-plist` with overrides in each language's `InfoPlist.strings`.

`entitlements` applies to every build. `simulator-entitlements`, `device-entitlements` and `store-entitlements` override individual values for that destination. `"auto"` for `aps-environment` selects `development` for the simulator and development devices and `production` for distribution. Configure the corresponding capabilities on your Apple App ID. Signing supplies the app and team identifiers.

Each extension is a separate Swift module. Its folder contains Swift sources, including one entry point. The default extension point is WidgetKit; set the extension's `info-plist.NSExtension` for another type. Extensions can have their own `resources`, `entitlements`, `profile` and `store-profile`. IDs must start with the app ID followed by a dot. Each extension is built into `PlugIns/` and signed before the containing app.

```sh
cargo phone build ios -p journey --release
cargo phone export ios -p journey --check
cargo phone export ios -p journey
```

The first command builds a simulator app. `--check` builds the distribution layout for a real device without signing, creating an IPA or contacting Apple. The last command requires distribution signing and produces a local IPA. Replace the sample app and extension IDs with ones you own. Use a new build number for each upload.

Install the distribution certificate with its private key in Keychain. Install an App Store profile for each ID in Xcode, or set `store-profile` to a path on the app and on each extension. Set `store-identity` on the app to choose a certificate by name or fingerprint. All nested bundles must match the app's team and certificate. The output is `target/phone/ios/app-store/<binary>.ipa`.

`cargo phone submit ios path/to/app.ipa` sends the IPA to Apple for validation. Adding `--upload` validates first, then uploads to App Store Connect. Neither command publishes an app to the store. Set `APP_STORE_CONNECT_KEY_ID` and `APP_STORE_CONNECT_ISSUER_ID` in the environment and put the matching `AuthKey_<key ID>.p8` in `~/.appstoreconnect/private_keys/` or the directory named by `API_PRIVATE_KEYS_DIR`. Use Xcode 27's `altool`. Keep private keys and profiles outside the repository.

## Security

- Both platforms refuse unencrypted `http://` requests.
- Requests use the phone's own certificate checks, so security updates arrive with the system.
- Release builds for Android are shrunk, and Gradle's download is checked against a known checksum.
- Requests and responses leave header values and bodies out of `{:?}`, so tokens don't end up in logs.
- `open_url` opens whatever app handles the link. Check links that come from other people first.

## Limits

Async tasks and sockets don't keep an app alive. Cancellation can't undo side effects or interrupt blocking code. WebSockets carry complete messages up to 1 MiB. Android checks incoming size after OkHttp assembles the message and closes connections when the Activity is destroyed. Reconnect in the app if needed.

Background refresh supports one pending, one-shot job per app. The OS may defer it indefinitely, particularly on simulators, after force-quitting or when background refresh is disabled. Android jobs don't survive reboot. A process kill can prevent a completion message. There is no automatic retry.

Developer tools require debug assertions and a debug `run`; `--release` rejects `--preview`, `--inspect` and `--reload`. Options are compiled into the installed debug app, not received over a socket. Reopening that build keeps them active. Run again without the flags to replace it. A new watch session ignores the old checkpoint. The cache can be evicted and is not secure storage. Reload restarts the process, not in-process code swapping: native focus, scrolling, pending work and unsaved state are lost. Inspection shows up to 200 declared views, including unmounted rows, not native frames or pixels. On desktop use `Tester`; native previews require the normal phone build tools.

Local authentication doesn't identify an app account, sign in to a server or protect a key or saved secret. Success only means the phone accepted the requested policy. Android requires API 28 or newer, and API 30 for device credential fallback. On older supported versions AndroidX can return `Indeterminate` for a check; the prompt can still be attempted. Lockout may only be reported when prompting.

One document picker at a time. Imports are all or nothing, up to 32 files and 64 MiB total. Exports take up to 8 MiB in memory. No folders, editing in place or resuming after process death. iOS needs a known file type. Providers can refuse access or leave a partial file after a failed save.

Bluetooth is foreground LE central only: one filtered scan or connection and one outstanding GATT operation. Writes require a response and are limited to 512 bytes or the platform's lower limit. No classic Bluetooth, advertising, background restoration or automatic reconnect. NFC supports one foreground NDEF session, not tag formatting, locking, card emulation or raw card protocols. The tag must be writable and have enough space. Physical hardware and system permissions are required. `Tester` exercises messages, not radio behavior.

Purchases need iOS 15+ or a compatible Google Play Store and a configured app catalog. The framework exposes regular one-time options and standard subscription plans, not promotional offer selection, installments, rentals, preorders, Apple non-renewing subscriptions or plan switching. Store updates aren't background jobs or complete purchase histories. Your server verifies transactions and maintains entitlements.

HTTPS links require a verified website association for normal browser handoff. Verification can be cached, and the user's settings may keep links in the browser. Neither `Tester` nor a matching URL proves verification or authenticates the sender. Host wildcards, ports, credentials in URLs, dot segments, encoded path separators and arbitrary path globs aren't supported.

Browser sign-in supports custom-scheme redirects with a query, not HTTPS redirects or a fragment. Restart sign-in if the system kills the app. Android needs a browser with Custom Tabs and a Google credential provider for Google sign-in. The framework doesn't exchange authorization codes or validate tokens for your server.

The phone may combine repeated response headers. Streaming is for UTF-8 text with lines up to 1 MiB. The app handles SSE fields, event boundaries and reconnection. A stream can time out when the server goes quiet or stop when the phone suspends the app.

Grids create all their cells up front. Use lists for thousands of items. Menus are flat lists of commands.

`DateTime` doesn't distinguish the two occurrences of a repeated minute. Converting to an instant picks the earlier one. Skipped minutes move forward by the size of the gap. Use valid zone names and existing local minutes for explicit limits; invalid bounds panic. Android clocks don't disable individual minutes: Rust clamps edits on change or confirmation. Android shows separate date and time wheels, so allow scrolling in a short sheet. Modal sheets have at most two stops. `Tester` checks requested sizes, not the position during a drag.

Window measurements describe the app window, not a sheet, pane or individual view. Safe area excludes the keyboard and app bars. Android reports the maximum window bounds as the screen size; the OS can restrict that area. Split views rebuild their native stacks when switching layouts. Keep selection and edits in Rust, not in native scroll position or focus.

Motion applies to individual stack children, not entire navigation, sheet or list transitions. Resizing scales the view’s contents while it moves. Animated numbers are signed 32-bit integers; use a separate label for units.

Width weights need a row with a bounded width, not a horizontal scrolling strip. Clipping is visual, not a custom hit area. Put shadows on an outer stack to keep them outside the clip. Gradients are linear, and changing the stops swaps the fill immediately. Use a native view for arbitrary masks, radial fills or custom transition paths.

Screen readers decide whether to move focus or speak a hint, value or announcement. Focus a visible keyed element, not a container or an offscreen list row. Native controls with multiple internal accessibility elements may expose them separately. `Tester` checks requests and properties, not spoken output or the native traversal order.

Pinned bars and draggable sheets are direct children of `v.layers`. Use one bar per edge. Drag the sheet by its handle, not by its scrolling content. `above_sheet()` follows the first sibling sheet on unpinned, vertically filling (no fixed height) or bottom-aligned layers. Without a sheet it has no effect. It resizes a filling map, so the map may reapply its camera target. It doesn't report numeric heights to Rust. `Tester` checks placement and events, not pixel positions or gesture physics.

Hiding a navigation bar hides its title, search field, actions and Back button together. Provide a visible way back on pushed screens. Layered controls belong to the page, not the native bar. They don't collapse on scroll or reserve space for each other.

Live Activities support one Swift attributes type per app and ActivityKit's 4 KB data limit. The app supplies the widget and any server for APNs updates. Android ongoing notifications don't start a background service.

Drags carry one in-app reference, not files, clipboard data or items from other apps. Reordering is by dropping on a visible row in the same section, not between sections or into an empty list. There is no guaranteed edge autoscroll. A context menu or long press takes precedence over lifting that surface. A scroll view can claim a swipe along its scrolling axis. Use a separate surface for gestures that compete with controls or scrolling.

Playback is foreground only. No background service, lock screen controls, DRM or picture in picture. Codec support, buffering and seek precision depend on the phone and source. Use uncompressed Android assets such as `.mp4` and `.m4a`; `content://` and `file://` URLs aren't file paths. Recreating the Android activity resets the native player. iOS leaves the audio category alone, so the default respects silent mode.

Background location isn't a general background worker. A session doesn't restart after process death. Removing the Android task stops the session. The OS can delay or drop fixes and crossings, especially with power saving, disabled location services, force quit or restricted background access. Allow for store review of background uses.

The framework supports 20 circles, 1–100,000 m subject to the device limit. iOS counts other monitored regions too, needs Background App Refresh for monitoring and accepts one registration at a time. Android uses `LocationManager` proximity alerts, not Play services. Its list reflects saved registrations with live pending intents, not a system query. Recheck after reboot or permission changes and let the user restore missing regions.

When the OS delivers a crossing before a window or activity exists, the framework saves up to 32 recent transitions locally for the next UI launch. It doesn't start a Rust worker or save a trail of positions. Delivery isn't guaranteed or exactly once.

Maps don't provide routing or offline tile downloads. Heading depends on the device compass. Only MapKit has a built-in scale here. Use a custom native view for a MapLibre scale bar or per-category MapKit filters. A map doesn't start a background session. Foreground accuracy can be missing or approximate; iOS discards negative accuracy because it marks the coordinate invalid.

Push doesn't run Rust work in the background or send notifications from a server for you. Translations don't handle plural rules or change the language of system UI.

Fonts take one face per asset, not a font collection. Exact sizes apply to labels and numbers, not rich text spans or text fields. Tight line heights can clip glyphs, especially with a scalable font and fixed line height. Android rounds line heights to pixels and has no per-style Dynamic Type curves.

Stack corners shape the background, not a crop for child views. Gradients have two colors. Blur isn't a way to hide sensitive data. Android backdrop blur doesn't capture separate windows or `SurfaceView` content. Drawings have one accessibility label and no hit testing per shape. The headless tester checks properties and messages, not pixels.

## How it works

`rust-native-phone-core` turns the view function into a tree and finds what changed. `rust-native-phone-ios` applies the changes to UIKit through `objc2` in Rust. Live Activities and purchases use optional Swift bridges to ActivityKit and StoreKit 2. `rust-native-phone-android` sends changes through JNI to a Kotlin layer that owns the activity, Material views and platform services. `cargo-phone` builds that layer into each app using the Android Gradle plugin's built-in Kotlin support.

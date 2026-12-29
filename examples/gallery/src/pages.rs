use rust_native_phone::{
    Action, Align, ButtonStyle, Color, Detent, Fit, Haptic, Icon, Keyboard, Role, Rows, TextAlign,
    TextStyle, View, Weight, android, device, ios, platform,
};

use crate::{
    native,
    state::{Crate, Msg, Page, State},
};

fn home(s: &State, nav: &mut rust_native_phone::NavigationBuilder<Msg>) {
    nav.screen("Gallery", |v| {
        v.list(|list| {
            list.section("", |rows| {
                for page in Page::ALL {
                    rows.row(page.title(), |v| {
                        v.label(page.title());
                    })
                    .chevron()
                    .on_tap(Msg::Open(page));
                }
            })
            .footer(format!("Opened {} times", s.times_opened));
        });
    })
    .large_title();
}

pub fn app(s: &State, v: &mut View<Msg>) {
    if s.open == Some(Page::Adaptive) {
        crate::adaptive::view(s.metric, v, |nav| home(s, nav));
        return;
    }
    v.navigation(Msg::Back, |nav| {
        home(s, nav);
        let Some(page) = s.open else { return };
        if page == Page::FloatingMap {
            s.floating_map.screen(nav);
            return;
        }
        if matches!(page, Page::Calendar | Page::Scrolling | Page::Menus) {
            crate::controls::screen(page, &s.controls, nav);
            return;
        }
        let screen = nav.screen(page.title(), |v| match page {
            Page::LongList => long_list(s, v),
            Page::Reorder => s.gestures.list(v),
            Page::Layers => crate::layers::view(&s.layers, v),
            Page::LinkedSheet => s.sheet_demo.view(v),
            Page::Search => search(s, v),
            Page::Photos => photos(s, v),
            _ => {
                v.scroll(|v| content(page, s, v))
                    .padding(16.0)
                    .spacing(12.0);
            }
        });
        if page == Page::LongList {
            screen
                .action(Action::new("Measure").icon(Icon::Clock), Msg::StartMeasure)
                .action(Action::new("Add a row").icon(Icon::Add), Msg::AddRow);
        }
    });
    if s.sheet {
        v.sheet(Msg::Sheet(false), |v| {
            v.label("A sheet").style(TextStyle::Title);
            v.label("Drag it down to close it.").color(Color::Secondary);
            v.spacer();
            v.button("Open another", Msg::SecondSheet(true))
                .style(ButtonStyle::Tonal);
            v.button("Close", Msg::Sheet(false));
        })
        .detent(Detent::Medium);
    }
    if s.second_sheet {
        v.sheet(Msg::SecondSheet(false), |v| {
            v.label("On top of the first").style(TextStyle::Title);
            v.button("Close both", Msg::Sheet(false));
        });
    }
}

fn content(page: Page, s: &State, v: &mut View<Msg>) {
    match page {
        Page::Bundle => bundle(v),
        Page::Text => text(v),
        Page::Styling => crate::styling::page(s, v),
        Page::Buttons => buttons(s, v),
        Page::Inputs => inputs(s, v),
        Page::Choices => choices(s, v),
        Page::Progress => progress(s, v),
        Page::Motion => s.motion.view(v),
        Page::Surface => crate::surface::view(s.warm, v),
        Page::Gestures => s.gestures.view(v),
        Page::Accessibility => s.accessibility.view(v),
        Page::Dialogs => dialogs(s, v),
        Page::Translations => crate::translations::view(&s.translations, v),
        Page::Phone => phone(s, v),
        Page::Links => crate::links::view(&s.links, v),
        Page::Push => crate::push::view(&s.push, v),
        Page::Activities => crate::activities::view(&s.activities, v),
        Page::Account => crate::account::view(&s.account, v),
        Page::Biometrics => s.biometrics.view(v),
        Page::Purchases => s.purchases.view(v),
        Page::Haptics => haptics(s, v),
        Page::Network => network(s, v),
        Page::Streaming => s.streaming.view(v),
        Page::Work => s.work.view(v),
        Page::WebSocket => s.web_socket.view(v),
        Page::Camera => camera(s, v),
        Page::Media => s.media.view(v),
        Page::Documents => crate::documents::view(&s.documents, v),
        Page::Native => native_views(v),
        Page::Maps => crate::maps::view(&s.maps, v),
        Page::MapControls => s.map_controls.view(v),
        Page::Bluetooth => s.radios.bluetooth(v),
        Page::Nfc => s.radios.nfc(v),
        Page::BackgroundLocation => s.background_location.view(v),
        Page::LongList
        | Page::FloatingMap
        | Page::Adaptive
        | Page::Reorder
        | Page::Layers
        | Page::LinkedSheet
        | Page::Search
        | Page::Photos
        | Page::Calendar
        | Page::Scrolling
        | Page::Menus => {}
    }
}

fn bundle(v: &mut View<Msg>) {
    v.label("Privacy manifest").style(TextStyle::Headline);
    ios! {
        use rust_native_phone::ios::objc2_foundation::{NSBundle, NSString, ns_string};
        let app = NSBundle::mainBundle();
        let included = app.pathForResource_ofType(
            Some(ns_string!("PrivacyInfo")), Some(ns_string!("xcprivacy"))
        ).is_some();
        v.label(if included { "Included in this app" } else { "Missing from this app" });
        v.label("Camera permission").style(TextStyle::Headline);
        if let Some(reason) = app.objectForInfoDictionaryKey(ns_string!("NSCameraUsageDescription"))
            .and_then(|value| value.downcast::<NSString>().ok()) {
            v.label(reason.to_string());
        }
    }
    #[cfg(not(target_os = "ios"))]
    v.label("On iOS the privacy manifest and translated permission texts ship in the app bundle.");
}

fn text(v: &mut View<Msg>) {
    v.label("Display").style(TextStyle::Display);
    v.label("Title").style(TextStyle::Title);
    v.label("Headline").style(TextStyle::Headline);
    v.label("Body with æ, ø and å");
    v.label("Callout").style(TextStyle::Callout);
    v.label("Caption").style(TextStyle::Caption);
    crate::typography::samples(v);
    v.divider();
    v.label("Medium and centered")
        .weight(Weight::Medium)
        .align(TextAlign::Center);
    v.label("Struck through")
        .strikethrough(true)
        .color(Color::Secondary);
    v.label("A long line that has to stop after one line because there is no room for more of it")
        .lines(1);
    v.row(|v| {
        v.icon(Icon::Heart).color(Color::Destructive);
        v.icon(Icon::Star).size(32.0);
        v.icon(platform! {
            ios => Icon::Symbol("apple.logo"),
            android => Icon::Phone,
        });
        v.spacer();
        v.label("Icons on the left");
    });
    v.column(|v| {
        v.label("A surface").weight(Weight::Medium);
        v.label("With its own background and corners")
            .color(Color::Secondary);
    })
    .background(Color::Surface)
    .padding(16.0)
    .radius(16.0);
    v.image("mountains.png")
        .fit(Fit::Cover)
        .height(160.0)
        .radius(16.0)
        .accessibility("Mountains at dusk");
}

pub(crate) fn buttons(s: &State, v: &mut View<Msg>) {
    v.label(format!("Pressed {} times", s.presses));
    v.button("Filled", Msg::Press);
    v.button("Tonal", Msg::Press).style(ButtonStyle::Tonal);
    v.button("Plain", Msg::Press).style(ButtonStyle::Plain);
    v.button("With an icon", Msg::Press)
        .icon(Icon::Download)
        .style(platform! {
            ios => ButtonStyle::Glass,
            android => ButtonStyle::Outlined,
        });
    v.button("Destructive", Msg::Press).destructive();
    v.button("Disabled", Msg::Press).enabled(false);
    v.row(|v| {
        v.button("One", Msg::Press).style(ButtonStyle::Tonal);
        v.button("Two", Msg::Press).style(ButtonStyle::Tonal);
        v.button("", Msg::Press)
            .icon(Icon::Heart)
            .style(ButtonStyle::Tonal)
            .accessibility("Like");
    });
}

fn inputs(s: &State, v: &mut View<Msg>) {
    v.text_field(&s.name, Msg::Name).placeholder("Name");
    v.text_field(&s.email, Msg::Email)
        .placeholder("Email")
        .keyboard(Keyboard::Email);
    v.text_field(&s.password, Msg::Password)
        .placeholder("Password")
        .secure();
    v.text_field(&s.amount, Msg::Amount)
        .placeholder("Up to five digits")
        .keyboard(Keyboard::Number);
    v.text_area(&s.notes, Msg::Notes).placeholder("Notes");
    v.label(format!(
        "Hello, {}",
        if s.name.is_empty() { "you" } else { &s.name }
    ));
}

pub(crate) fn choices(s: &State, v: &mut View<Msg>) {
    v.toggle("Airplane mode", s.airplane, Msg::Airplane);
    v.divider();
    v.label(format!("Volume {:.0}", s.volume));
    v.slider(s.volume, 0.0..=100.0, Msg::Volume)
        .accessibility("Volume");
    v.label(format!("Rating {:.0} of 5", s.rating));
    v.slider(s.rating, 0.0..=5.0, Msg::Rating)
        .step(1.0)
        .accessibility("Rating");
    v.divider();
    v.picker("Size", ["Small", "Medium", "Large"], s.size, Msg::Size)
        .segmented();
    v.picker("Theme", ["System", "Light", "Dark"], s.theme, Msg::Theme);
    v.date_picker("Date", s.date, Msg::Date);
    v.label(format!("Picked {}", s.date))
        .color(Color::Secondary);
}

fn progress(s: &State, v: &mut View<Msg>) {
    v.progress(s.progress);
    v.row(|v| {
        v.spinner();
        v.label("Working");
    });
    v.button("Start again", Msg::StartProgress)
        .style(ButtonStyle::Tonal);
}

fn long_list(s: &State, v: &mut View<Msg>) {
    v.list(|list| {
        let left = s.measuring.as_ref().map(|measure| measure.left);
        let title = left.map_or_else(
            || format!("{} rows", s.rows),
            |left| format!("{left} to go"),
        );
        list.section(title, |rows| {
            for number in (1..=s.rows).rev() {
                rows.row(number, |v| {
                    v.label(format!("Row {number}"));
                })
                .swipe("Copy", Role::Normal, Msg::Copy);
            }
        });
    })
    .on_refresh(s.refreshing, Msg::Refresh);
}

fn dialogs(s: &State, v: &mut View<Msg>) {
    v.label(&s.log);
    v.button("Alert", Msg::Alert).style(ButtonStyle::Tonal);
    v.button("Confirm", Msg::Ask).style(ButtonStyle::Tonal);
    v.button("Several choices", Msg::AskMany)
        .style(ButtonStyle::Tonal);
    v.button("Sheet", Msg::Sheet(true))
        .style(ButtonStyle::Tonal);
}

fn phone(s: &State, v: &mut View<Msg>) {
    let phone = device();
    v.label(format!(
        "{} with {} {}, {}",
        phone.model, phone.system, phone.version, phone.language
    ));
    v.label(&s.log).color(Color::Secondary);
    v.button("Copy", Msg::Copy).style(ButtonStyle::Tonal);
    v.button("Paste", Msg::Paste).style(ButtonStyle::Tonal);
    v.row(|v| {
        v.button("Keep a secret", Msg::KeepSecret)
            .style(ButtonStyle::Tonal);
        v.button("Read", Msg::ReadSecret).style(ButtonStyle::Tonal);
        v.button("Forget", Msg::ForgetSecret)
            .style(ButtonStyle::Tonal);
    });
    v.button("Share", Msg::Share).style(ButtonStyle::Tonal);
    v.button("Notify me in 5 seconds", Msg::Notify)
        .style(ButtonStyle::Tonal);
    v.button("Take it back", Msg::CancelNotification)
        .style(ButtonStyle::Tonal);
    v.button("Open a website", Msg::OpenUrl("https://www.rust-lang.org"))
        .style(ButtonStyle::Tonal);
    v.button(
        "Open an unknown link",
        Msg::OpenUrl("nothing-opens-this://x"),
    )
    .style(ButtonStyle::Tonal);
}

fn haptics(s: &State, v: &mut View<Msg>) {
    v.label(if device().has_haptics {
        "This phone can play haptics"
    } else {
        "This phone can't play haptics"
    });
    v.label(&s.log).color(Color::Secondary);
    for haptic in [
        Haptic::Selection,
        Haptic::Light,
        Haptic::Heavy,
        Haptic::Success,
        Haptic::Warning,
        Haptic::Error,
    ] {
        v.button(format!("{haptic:?}"), Msg::Haptic(haptic))
            .style(ButtonStyle::Tonal);
    }
}

fn network(s: &State, v: &mut View<Msg>) {
    v.label(&s.log);
    v.button("Fetch", Msg::Fetch("https://crates.io/api/v1/crates/serde"))
        .style(ButtonStyle::Tonal);
    v.button("Fetch without encryption", Msg::Fetch("http://example.com"))
        .style(ButtonStyle::Tonal);
    v.button("Fetch from nowhere", Msg::Fetch("https://nothing.invalid"))
        .style(ButtonStyle::Tonal);
    v.button("Work on another thread", Msg::Compute)
        .style(ButtonStyle::Tonal);
}

fn search(s: &State, v: &mut View<Msg>) {
    v.column(|v| {
        v.text_field(&s.word, Msg::Word)
            .placeholder("Look for a crate")
            .on_submit(Msg::Search);
    })
    .padding_xy(16.0, 8.0);
    v.list(|list| {
        list.query(&s.found, Msg::Search, |found, list| {
            list.section("crates.io", |rows| {
                for found in &found.crates {
                    result(found, rows);
                }
            });
        });
    })
    .on_refresh(s.found.is_loading(), Msg::Search);
}

fn result(found: &Crate, rows: &mut Rows<'_, Msg>) {
    let description = found.description.as_deref().unwrap_or("No description");
    rows.row(&found.name, |v| {
        v.column(|v| {
            v.label(&found.name).weight(Weight::Medium);
            v.label(description.trim())
                .style(TextStyle::Callout)
                .color(Color::Secondary)
                .lines(2);
        })
        .spacing(2.0);
        v.label(short(found.downloads))
            .style(TextStyle::Callout)
            .color(Color::Secondary);
    });
}

fn photos(s: &State, v: &mut View<Msg>) {
    v.list(|list| {
        list.query(&s.photos, Msg::LoadPhotos, |photos, list| {
            let Some((first, rest)) = photos.split_first() else {
                return;
            };
            list.section("", |rows| {
                rows.row(&first.id, |v| {
                    v.image(first.address(1200, 800))
                        .radius(12.0)
                        .accessibility(format!("Photo by {}", first.author));
                });
            });
            list.section("picsum.photos", |rows| {
                for photo in rest {
                    rows.row(&photo.id, |v| {
                        v.image(photo.address(600, 400))
                            .fit(Fit::Cover)
                            .width(56.0)
                            .height(56.0)
                            .radius(10.0);
                        v.label(&photo.author);
                    });
                }
            });
        });
    })
    .on_refresh(s.photos.is_loading(), Msg::LoadPhotos);
}

fn camera(s: &State, v: &mut View<Msg>) {
    v.label(&s.log);
    if let Some(photo) = &s.photo {
        v.image(photo)
            .radius(16.0)
            .accessibility("The photo you chose");
    }
    v.button("Choose a photo", Msg::PickPhoto)
        .icon(Icon::Photo)
        .style(ButtonStyle::Tonal);
    v.button("Take a photo", Msg::TakePhoto)
        .icon(Icon::Camera)
        .style(ButtonStyle::Tonal);
}

fn short(count: u64) -> String {
    match count {
        1_000_000.. => format!("{} M", count / 1_000_000),
        1_000.. => format!("{} K", count / 1_000),
        _ => count.to_string(),
    }
}

fn native_views(v: &mut View<Msg>) {
    v.label(platform! {
        ios => "A UICalendarView, made with UIKit from Rust",
        android => "A CalendarView, made through JNI from Rust",
    });
    v.native(native::calendar()).height(platform! {
        ios => 420.0,
        android => 340.0,
    });
    ios! {
        v.label("This line is only compiled for iOS.")
            .color(Color::Secondary);
    }
    android! {
        v.label("This line is only compiled for Android.")
            .color(Color::Secondary);
    }
    v.column(|v| {
        v.label("Everything around it is shared.");
    })
    .align(Align::Start);
}

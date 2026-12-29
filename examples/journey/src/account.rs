//! Set `JOURNEY_AUTHORIZATION_URL` and `JOURNEY_CLIENT_ID` at build time for browser
//! sign-in with `journey://login`, or `JOURNEY_GOOGLE_CLIENT_ID` for Google on Android.

use rust_native_phone::{
    ButtonStyle, Color, Commands, OAuth, Preference, TextStyle, View, Weight, platform,
    sign_in_nonce, storage,
};

use super::{Msg, Page};

const TRIP: &str = "Central Station to Harbour";
const SAVED: &str = "journey.savedTrips";
const HELP: &str = platform! {
    ios => "https://support.apple.com/en-us/102609",
    android => "https://support.google.com/accounts/answer/12849458",
};

#[derive(Default)]
pub(super) struct Account {
    result: String,
    saved: Option<bool>,
    #[cfg(not(target_os = "android"))]
    apple_user: Option<String>,
}

pub(super) enum Action {
    #[cfg(not(target_os = "android"))]
    Apple,
    #[cfg(not(target_os = "android"))]
    AppleUser(String),
    #[cfg(not(target_os = "android"))]
    CheckApple(String),
    #[cfg(not(target_os = "ios"))]
    Google(&'static str),
    Browser(&'static str, &'static str),
    Status(String),
    Help,
    FindTrips,
    Trips(Option<Preference>),
    SaveTrip,
}

pub(super) fn view(s: &Account, v: &mut View<Msg>) {
    v.scroll(|v| {
        v.label("Sign in").style(TextStyle::Headline);
        v.label("You can plan trips without an account.")
            .color(Color::Secondary);
        #[cfg(not(target_os = "android"))]
        {
            v.apple_sign_in_button(Msg::Account(Action::Apple));
            if let Some(user) = &s.apple_user {
                v.button(
                    "Check Apple access",
                    Msg::Account(Action::CheckApple(user.clone())),
                )
                .style(ButtonStyle::Tonal);
            }
        }
        #[cfg(not(target_os = "ios"))]
        if let Some(client) = option_env!("JOURNEY_GOOGLE_CLIENT_ID") {
            v.button("Sign in with Google", Msg::Account(Action::Google(client)));
        }
        if let (Some(url), Some(client)) = (
            option_env!("JOURNEY_AUTHORIZATION_URL"),
            option_env!("JOURNEY_CLIENT_ID"),
        ) {
            v.button(
                "Sign in with browser",
                Msg::Account(Action::Browser(url, client)),
            )
            .style(ButtonStyle::Tonal);
        }
        if !s.result.is_empty() {
            v.label(&s.result).style(TextStyle::Callout);
        }
        v.button("Sign-in help", Msg::Account(Action::Help))
            .style(ButtonStyle::Plain);
        v.divider();
        v.label("On this phone").style(TextStyle::Headline);
        match s.saved {
            None => {
                v.button("Find saved trips", Msg::Account(Action::FindTrips))
                    .style(ButtonStyle::Tonal);
            }
            Some(true) => {
                v.label(TRIP).weight(Weight::Medium);
                v.label("09:12 – 09:38 · 26 min").color(Color::Secondary);
                v.button("View trip", Msg::Open(Page::Trip))
                    .style(ButtonStyle::Tonal);
            }
            Some(false) => {
                v.label("No saved trips on this timetable.")
                    .color(Color::Secondary);
                v.button("Save next departure", Msg::Account(Action::SaveTrip));
            }
        }
    })
    .padding(16.0)
    .spacing(12.0);
}

fn status(text: impl ToString) -> Msg {
    Msg::Account(Action::Status(text.to_string()))
}

fn includes_trip(value: &Preference) -> bool {
    match value {
        Preference::Bool(saved) => *saved,
        Preference::Integer(line) => *line == 4,
        Preference::Text(title) => title == TRIP,
        Preference::List(items) => items.iter().any(includes_trip),
        Preference::Dictionary(trips) => trips.get(TRIP).is_some_and(includes_trip),
        Preference::Data(data) => serde_json::from_slice::<Vec<String>>(data)
            .is_ok_and(|trips| trips.iter().any(|name| name == TRIP)),
        Preference::Real(_) => false,
    }
}

pub(super) fn update(s: &mut Account, action: Action, commands: &mut Commands<Msg>) {
    match action {
        #[cfg(not(target_os = "android"))]
        Action::Apple => match sign_in_nonce() {
            Ok(nonce) => commands.sign_in_with_apple(nonce, |result| match result {
                Ok(credential) => Msg::Account(Action::AppleUser(credential.user)),
                Err(error) => status(error),
            }),
            Err(error) => s.result = error.to_string(),
        },
        #[cfg(not(target_os = "android"))]
        Action::AppleUser(user) => {
            s.apple_user = Some(user);
            s.result = "Apple credential received".into();
        }
        #[cfg(not(target_os = "android"))]
        Action::CheckApple(user) => commands.apple_credential_state(user, |result| match result {
            Ok(state) => status(format!("Apple access: {state:?}")),
            Err(error) => status(error),
        }),
        #[cfg(not(target_os = "ios"))]
        Action::Google(client) => match sign_in_nonce() {
            Ok(nonce) => commands.sign_in_with_google(client, nonce, |result| match result {
                Ok(_) => status("Google credential received"),
                Err(error) => status(error),
            }),
            Err(error) => s.result = error.to_string(),
        },
        Action::Browser(url, client) => {
            match OAuth::new(url, client, "journey://login", "openid") {
                Ok(request) => commands.sign_in_with_browser(request, |result| match result {
                    Ok(_) => status("Authorization code received"),
                    Err(error) => status(error),
                }),
                Err(error) => s.result = error.to_string(),
            }
        }
        Action::Status(result) => s.result = result,
        Action::Help => commands.open_web_page(HELP, |opened| {
            status(if opened {
                ""
            } else {
                "Couldn't open sign-in help"
            })
        }),
        Action::FindTrips => {
            commands.read_preference(SAVED, |value| Msg::Account(Action::Trips(value)))
        }
        Action::Trips(value) => {
            s.saved = Some(
                value.as_ref().is_some_and(includes_trip)
                    || storage::get("journey.nextTrip").as_deref() == Some(TRIP),
            );
        }
        Action::SaveTrip => {
            storage::set("journey.nextTrip", TRIP);
            s.saved = Some(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_native_phone::{Reply, Tester};

    #[test]
    fn finds_a_departure_in_imported_preferences() {
        let mut app = Tester::new(crate::app());
        app.tap("account");
        app.tap("Find saved trips");
        app.reply(Reply::Preference(Some(Preference::Dictionary(
            [(TRIP.to_owned(), Preference::Bool(true))].into(),
        ))));
        app.tap("View trip");
        assert!(app.shows("Museum Square"));
    }

    #[test]
    fn reads_serialized_stops_and_recovers_when_help_is_unavailable() {
        let mut app = Tester::new(crate::app());
        app.tap("account");
        app.tap("Sign-in help");
        app.reply(Reply::Flag(false));
        assert!(app.shows("Couldn't open sign-in help"));
        app.tap("Find saved trips");
        app.reply(Reply::Preference(Some(Preference::Data(
            serde_json::to_vec(&[TRIP]).unwrap(),
        ))));
        assert!(app.shows("View trip"));
    }
}

use rust_native_phone::{
    ButtonStyle, Color, Commands, Keyboard, OAuth, Preference, TextStyle, View, sign_in_nonce,
    storage,
};

use crate::state::Msg;

#[derive(Debug, Default)]
pub struct Account {
    endpoint: String,
    client: String,
    key: String,
    result: String,
    #[cfg(not(target_os = "android"))]
    apple_user: Option<String>,
    #[cfg(not(target_os = "ios"))]
    google_client: String,
}

#[derive(Debug)]
pub enum Action {
    #[cfg(not(target_os = "android"))]
    Apple,
    #[cfg(not(target_os = "android"))]
    AppleUser(String),
    #[cfg(not(target_os = "android"))]
    CheckApple,
    #[cfg(not(target_os = "ios"))]
    GoogleClient(String),
    #[cfg(not(target_os = "ios"))]
    Google,
    Endpoint(String),
    Client(String),
    Browser,
    WebPage,
    PreferenceKey(String),
    Sample,
    ReadPreference,
    Result(String),
}

pub fn view(s: &Account, v: &mut View<Msg>) {
    v.label("Native sign-in").style(TextStyle::Headline);
    #[cfg(not(target_os = "android"))]
    {
        v.apple_sign_in_button(Msg::Account(Action::Apple));
        v.button("Check Apple credential", Msg::Account(Action::CheckApple))
            .enabled(s.apple_user.is_some())
            .style(ButtonStyle::Tonal);
    }
    #[cfg(not(target_os = "ios"))]
    {
        v.text_field(&s.google_client, |id| {
            Msg::Account(Action::GoogleClient(id))
        })
        .placeholder("Google web client ID")
        .keyboard(Keyboard::Url);
        v.button("Sign in with Google", Msg::Account(Action::Google))
            .enabled(!s.google_client.trim().is_empty());
    }
    v.divider();
    v.label("OAuth with PKCE").style(TextStyle::Headline);
    v.label("Register gallery://login as your redirect URI.")
        .color(Color::Secondary);
    v.text_field(&s.endpoint, |url| Msg::Account(Action::Endpoint(url)))
        .placeholder("Authorization URL")
        .keyboard(Keyboard::Url);
    v.text_field(&s.client, |client| Msg::Account(Action::Client(client)))
        .placeholder("Public client ID")
        .keyboard(Keyboard::Url);
    v.button("Sign in with browser", Msg::Account(Action::Browser))
        .enabled(!s.endpoint.is_empty() && !s.client.trim().is_empty());
    v.button("Read the PKCE specification", Msg::Account(Action::WebPage))
        .style(ButtonStyle::Plain);
    v.divider();
    v.label("Saved preferences").style(TextStyle::Headline);
    v.text_field(&s.key, |key| Msg::Account(Action::PreferenceKey(key)))
        .placeholder("Preference key")
        .keyboard(Keyboard::Url);
    v.button("Read preference", Msg::Account(Action::ReadPreference))
        .enabled(!s.key.is_empty())
        .style(ButtonStyle::Tonal);
    v.button("Use sample key", Msg::Account(Action::Sample))
        .style(ButtonStyle::Plain);
    if !s.result.is_empty() {
        v.label(&s.result).style(TextStyle::Callout);
    }
}

fn report(text: impl ToString) -> Msg {
    Msg::Account(Action::Result(text.to_string()))
}

pub fn update(s: &mut Account, action: Action, commands: &mut Commands<Msg>) {
    match action {
        #[cfg(not(target_os = "android"))]
        Action::Apple => match sign_in_nonce() {
            Ok(nonce) => commands.sign_in_with_apple(nonce, |result| match result {
                Ok(credential) => Msg::Account(Action::AppleUser(credential.user)),
                Err(error) => report(error),
            }),
            Err(error) => s.result = error.to_string(),
        },
        #[cfg(not(target_os = "android"))]
        Action::AppleUser(user) => {
            s.apple_user = Some(user);
            s.result = "Apple credential received".into();
        }
        #[cfg(not(target_os = "android"))]
        Action::CheckApple => {
            if let Some(user) = &s.apple_user {
                commands.apple_credential_state(user, |result| match result {
                    Ok(state) => report(format!("Apple credential: {state:?}")),
                    Err(error) => report(error),
                });
            }
        }
        #[cfg(not(target_os = "ios"))]
        Action::GoogleClient(client) => s.google_client = client,
        #[cfg(not(target_os = "ios"))]
        Action::Google => match sign_in_nonce() {
            Ok(nonce) => {
                commands.sign_in_with_google(&s.google_client, nonce, |result| match result {
                    Ok(_) => report("Google credential received"),
                    Err(error) => report(error),
                })
            }
            Err(error) => s.result = error.to_string(),
        },
        Action::Endpoint(endpoint) => s.endpoint = endpoint,
        Action::Client(client) => s.client = client,
        Action::Browser => match OAuth::new(&s.endpoint, &s.client, "gallery://login", "openid") {
            Ok(oauth) => commands.sign_in_with_browser(oauth, |result| match result {
                Ok(_) => report("Received a code and PKCE verifier"),
                Err(error) => report(error),
            }),
            Err(error) => s.result = error.to_string(),
        },
        Action::WebPage => {
            commands.open_web_page("https://www.rfc-editor.org/rfc/rfc7636", |opened| {
                report(if opened {
                    "Page opened"
                } else {
                    "No web browser available"
                })
            })
        }
        Action::PreferenceKey(key) => s.key = key,
        Action::Sample => {
            s.key = "gallery.sample".into();
            storage::set(&s.key, "Blue");
            s.result.clear();
        }
        Action::ReadPreference => commands.read_preference(&s.key, |value| match value {
            Some(Preference::Bool(_)) => report("Boolean"),
            Some(Preference::Integer(_)) => report("Integer"),
            Some(Preference::Real(_)) => report("Real number"),
            Some(Preference::Text(_)) => report("Text"),
            Some(Preference::List(items)) => report(format!("List: {} items", items.len())),
            Some(Preference::Dictionary(map)) => report(format!("Dictionary: {} keys", map.len())),
            Some(Preference::Data(bytes)) => report(format!("Data: {} bytes", bytes.len())),
            None => report("No supported value for this key"),
        }),
        Action::Result(result) => s.result = result,
    }
}

#[cfg(test)]
mod tests {
    use rust_native_phone::{App, EffectKind, Reply, SignInError, SignInRequest, Tester};

    use super::*;
    use crate::{
        pages,
        state::{self, Page, State},
    };

    fn launch() -> Tester<State, Msg> {
        let mut tester = Tester::new(App::new(State::default(), pages::app, state::update));
        tester.tap(Page::Account.title());
        tester
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn checks_the_identifier_returned_by_apple() {
        use rust_native_phone::{AppleCredential, AppleCredentialState};
        let mut tester = launch();
        tester.tap("Sign in with Apple");
        let request = tester.take_sign_ins().pop().unwrap();
        assert!(
            matches!(&request.kind, EffectKind::SignIn(SignInRequest::Apple(nonce)) if nonce.len() == 43)
        );
        tester.answer(
            &request,
            Reply::AppleSignIn(Ok(AppleCredential {
                user: "sample".into(),
                identity_token: "identity".into(),
                authorization_code: "code".into(),
                email: None,
                given_name: None,
                family_name: None,
            })),
        );
        tester.tap("Check Apple credential");
        let check = tester.take_sign_ins().pop().unwrap();
        assert_eq!(
            check.kind,
            EffectKind::SignIn(SignInRequest::AppleCredentialState("sample".into()))
        );
        tester.answer(
            &check,
            Reply::AppleCredentialState(Ok(AppleCredentialState::Revoked)),
        );
        assert!(tester.shows("Apple credential: Revoked"));
    }

    #[cfg(not(target_os = "ios"))]
    #[test]
    fn google_uses_the_web_client_and_reports_cancellation() {
        let mut tester = launch();
        tester.type_text("Google web client ID", "demo");
        tester.tap("Sign in with Google");
        let request = tester.take_sign_ins().pop().unwrap();
        assert!(
            matches!(&request.kind, EffectKind::SignIn(SignInRequest::Google { client_id, nonce }) if client_id == "demo" && nonce.len() == 43)
        );
        tester.answer(&request, Reply::GoogleSignIn(Err(SignInError::Cancelled)));
        assert!(tester.shows("Sign-in cancelled"));
    }

    #[test]
    fn the_browser_rejects_an_unrelated_callback() {
        use rust_native_phone::BrowserLink;
        let mut tester = launch();
        tester.type_text("Authorization URL", "https://example.org/authorize");
        tester.type_text("Public client ID", "demo");
        tester.tap("Sign in with browser");
        tester.reply(Reply::BrowserSignIn(Ok(BrowserLink(
            "gallery://login?state=wrong&code=sample".into(),
        ))));
        assert!(tester.shows(&SignInError::InvalidCallback.to_string()));
    }

    #[test]
    fn opens_a_page_and_reads_a_preference_without_printing_it() {
        let mut tester = launch();
        tester.tap("Read the PKCE specification");
        tester.reply(Reply::Flag(true));
        assert!(tester.shows("Page opened"));
        tester.type_text("Preference key", "saved");
        tester.tap("Read preference");
        tester.reply(Reply::Preference(Some(Preference::Data(vec![0, 1, 2]))));
        assert!(tester.shows("Data: 3 bytes"));
    }
}

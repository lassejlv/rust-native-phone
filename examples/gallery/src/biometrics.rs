use rust_native_phone::{
    AuthenticationError, AuthenticationId, AuthenticationPolicy, ButtonStyle, Color, Commands,
    TextStyle, View, platform,
};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct State {
    credentials: bool,
    prompt: Option<AuthenticationId>,
    checking: bool,
    status: String,
}

#[derive(Debug)]
pub enum Msg {
    AllowCredentials(bool),
    Check,
    Checked(Result<(), AuthenticationError>),
    Authenticate,
    Finished(Result<(), AuthenticationError>),
    Cancel,
}

impl State {
    pub fn view(&self, v: &mut View<AppMsg>) {
        let idle = self.prompt.is_none() && !self.checking;
        v.label("Verify the device owner")
            .style(TextStyle::Headline);
        v.toggle("Allow device credentials", self.credentials, |allow| {
            AppMsg::Biometrics(Msg::AllowCredentials(allow))
        })
        .enabled(idle);
        v.label(if self.credentials {
            platform! {
                ios => "The device passcode also works, even without Face ID or Touch ID.",
                android => "A PIN, pattern or password also works on Android 11 or later.",
            }
        } else {
            platform! {
                ios => "Only Face ID or Touch ID can pass this check.",
                android => "Only strong biometrics can pass this check.",
            }
        })
        .color(Color::Secondary);
        v.button("Check availability", AppMsg::Biometrics(Msg::Check))
            .style(ButtonStyle::Tonal)
            .enabled(idle);
        if self.prompt.is_some() {
            v.button("Cancel prompt", AppMsg::Biometrics(Msg::Cancel));
        } else {
            v.button("Authenticate", AppMsg::Biometrics(Msg::Authenticate))
                .enabled(idle);
        }
        if !self.status.is_empty() {
            v.label(&self.status);
        }
        v.label("This local check doesn’t sign you in or protect saved data.")
            .color(Color::Secondary);
    }

    pub fn close(&mut self, commands: &mut Commands<AppMsg>) {
        if let Some(id) = self.prompt.take() {
            commands.cancel_authentication(id);
        }
        *self = Self::default();
    }

    pub fn update(&mut self, msg: Msg, commands: &mut Commands<AppMsg>) {
        let policy = if self.credentials {
            AuthenticationPolicy::BiometricsOrDeviceCredential
        } else {
            AuthenticationPolicy::BiometricsOnly
        };
        match msg {
            Msg::AllowCredentials(allow) => {
                self.credentials = allow;
                self.status.clear();
            }
            Msg::Check => {
                self.checking = true;
                self.status = "Checking availability…".into();
                commands.authentication_availability(policy, |result| {
                    AppMsg::Biometrics(Msg::Checked(result))
                });
            }
            Msg::Checked(result) => {
                self.checking = false;
                self.status =
                    result.map_or_else(|e| e.to_string(), |()| "Available on this device".into());
            }
            Msg::Authenticate => {
                self.status = "Waiting for the system prompt…".into();
                self.prompt = Some(commands.authenticate(
                    policy,
                    "Verify the device owner for this demo",
                    |result| AppMsg::Biometrics(Msg::Finished(result)),
                ));
            }
            Msg::Finished(result) => {
                self.prompt = None;
                self.status =
                    result.map_or_else(|e| e.to_string(), |()| "Device owner verified".into());
            }
            Msg::Cancel => {
                if let Some(id) = self.prompt.take() {
                    commands.cancel_authentication(id);
                    self.status = AuthenticationError::Cancelled.to_string();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{pages, state};
    use rust_native_phone::{
        App, AuthenticationError, AuthenticationPolicy, EffectKind, Reply, Tester,
    };

    #[test]
    fn the_check_is_silent_and_device_credentials_are_opt_in() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Biometrics");
        assert!(app.take_effects().is_empty());
        app.tap("Check availability");
        let check = app.take_authentications().remove(0);
        assert_eq!(
            check.kind,
            EffectKind::AuthenticationAvailability(AuthenticationPolicy::BiometricsOnly)
        );
        app.answer(
            &check,
            Reply::AuthenticationAvailability(Err(AuthenticationError::NotEnrolled)),
        );
        assert!(app.shows("No matching authentication method is set up"));
        app.set_toggle("Allow device credentials", true);
        app.tap("Authenticate");
        let prompt = app.take_authentications().remove(0);
        assert!(matches!(
            prompt.kind,
            EffectKind::Authenticate {
                policy: AuthenticationPolicy::BiometricsOrDeviceCredential,
                ..
            }
        ));
        app.answer(&prompt, Reply::Authentication(Ok(())));
        assert!(app.shows("Device owner verified"));
        app.go_back();
        app.tap("Biometrics");
        assert!(!app.shows("Device owner verified"));
    }

    #[test]
    fn failures_and_cancellation_do_not_verify_the_device_owner() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Biometrics");
        for error in [
            AuthenticationError::LockedOut,
            AuthenticationError::Cancelled,
            AuthenticationError::Denied,
            AuthenticationError::Unavailable,
        ] {
            app.tap("Authenticate");
            app.reply(Reply::Authentication(Err(error)));
            assert!(app.shows(&error.to_string()));
        }
        app.tap("Authenticate");
        let prompt = app.take_authentications().remove(0);
        app.tap("Cancel prompt");
        assert_eq!(
            app.take_effects(),
            [EffectKind::CancelAuthentication(prompt.token)]
        );
        app.answer(&prompt, Reply::Authentication(Ok(())));
        assert!(app.shows("Authentication cancelled"));
    }
}

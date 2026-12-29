use std::{fmt, time::SystemTime};

use crate::{Commands, EffectKind, Reply};

/// The changing part of an iOS Live Activity.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "json", derive(serde::Serialize, serde::Deserialize))]
pub struct ActivityContent {
    /// JSON for the widget's `ActivityAttributes.ContentState`.
    pub state: String,
    /// Unix seconds at which the information should be considered out of date.
    pub stale_at: Option<i64>,
}

impl ActivityContent {
    /// Use the exact JSON schema your Swift `Codable` type expects.
    pub fn new(state: impl Into<String>) -> Self {
        Self {
            state: state.into(),
            stale_at: None,
        }
    }

    /// Mark the content stale at this time. This does not end the activity.
    #[must_use]
    pub fn stale_at(mut self, time: SystemTime) -> Self {
        self.stale_at = Some(match time.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
            Err(before) => {
                let duration = before.duration();
                let seconds = duration
                    .as_secs()
                    .saturating_add(u64::from(duration.subsec_nanos() > 0));
                i64::try_from(seconds).map_or(i64::MIN, |seconds| -seconds)
            }
        });
        self
    }
}

/// An activity still running on the phone, including ones started before launch.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "json", derive(serde::Deserialize))]
pub struct LiveActivity {
    /// ActivityKit's identifier, for updates and ending.
    pub id: String,
    /// The immutable attributes encoded as JSON.
    pub attributes: String,
    /// The last content received locally or by push.
    pub content: ActivityContent,
    /// Whether ActivityKit considers this content stale.
    pub stale: bool,
}

/// An APNs update token for one Live Activity. Debug output omits the secret.
#[derive(Clone, PartialEq, Eq)]
pub struct ActivityToken {
    /// ActivityKit's identifier.
    pub id: String,
    /// Lowercase hex. Replace the previous token for this activity on your server.
    pub token: String,
}

impl fmt::Debug for ActivityToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActivityToken")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// What the app asked ActivityKit to do.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "json",
    derive(serde::Serialize),
    serde(tag = "operation", rename_all = "snake_case")
)]
pub enum ActivityOperation {
    /// Start an activity with the app's Swift attributes type.
    Start {
        /// Immutable attributes as JSON.
        attributes: String,
        /// Initial content.
        content: ActivityContent,
        /// Request a push token for remote updates.
        push: bool,
    },
    /// Replace the changing part.
    Update {
        /// ActivityKit's identifier.
        id: String,
        /// Next content.
        content: ActivityContent,
    },
    /// Remove an activity immediately.
    End {
        /// ActivityKit's identifier.
        id: String,
    },
    /// Read active and stale activities.
    List,
}

impl<M: 'static> Commands<M> {
    /// Start an iOS Live Activity. The reply is its id or an error message.
    /// With `push`, listen for tokens with [`App::on_activity_token`](crate::App::on_activity_token).
    pub fn start_activity(
        &mut self,
        attributes: impl Into<String>,
        content: ActivityContent,
        push: bool,
        message: impl FnOnce(Result<String, String>) -> M + 'static,
    ) {
        self.change_activity(
            ActivityOperation::Start {
                attributes: attributes.into(),
                content,
                push,
            },
            message,
        );
    }

    /// Update a Live Activity. The reply is its id or an error message.
    pub fn update_activity(
        &mut self,
        id: impl Into<String>,
        content: ActivityContent,
        message: impl FnOnce(Result<String, String>) -> M + 'static,
    ) {
        self.change_activity(
            ActivityOperation::Update {
                id: id.into(),
                content,
            },
            message,
        );
    }

    /// End and immediately dismiss a Live Activity. The reply is its id or an error message.
    pub fn end_activity(
        &mut self,
        id: impl Into<String>,
        message: impl FnOnce(Result<String, String>) -> M + 'static,
    ) {
        self.change_activity(ActivityOperation::End { id: id.into() }, message);
    }

    fn change_activity(
        &mut self,
        operation: ActivityOperation,
        message: impl FnOnce(Result<String, String>) -> M + 'static,
    ) {
        self.ask(EffectKind::Activity(operation), |reply| match reply {
            Reply::Activity(result) => Some(message(result)),
            _ => None,
        });
    }

    /// List running Live Activities for this app's attributes type, including stale ones.
    pub fn list_activities(
        &mut self,
        message: impl FnOnce(Result<Vec<LiveActivity>, String>) -> M + 'static,
    ) {
        self.ask(
            EffectKind::Activity(ActivityOperation::List),
            |reply| match reply {
                Reply::Activities(result) => Some(message(result)),
                _ => None,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Tester};

    #[cfg(feature = "json")]
    #[test]
    fn swift_receives_the_apps_own_json_and_unix_stale_date() {
        use serde_json::json;
        let attrs = json!({"order":7,"options":{"gift":true}}).to_string();
        let state = json!({"parts":["first", "next"], "eta":12.5}).to_string();
        let content = ActivityContent::new(&state)
            .stale_at(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(12345));
        let request = ActivityOperation::Start {
            attributes: attrs.clone(),
            content: content.clone(),
            push: true,
        };
        let encoded = serde_json::to_value(&request).unwrap();
        assert_eq!(
            encoded,
            json!({
                "operation":"start", "attributes":attrs, "push":true,
                "content":{"state":state,"stale_at":12345}
            })
        );
        let response = json!([{
            "id":"a", "attributes":attrs, "stale":false,
            "content":{"state":state,"stale_at":12345}
        }]);
        let items: Vec<LiveActivity> = serde_json::from_value(response).unwrap();
        assert_eq!(items[0].content, content);
        assert_eq!(items[0].attributes, attrs);
    }

    #[test]
    fn tokens_arrive_without_a_start_command_and_rotate() {
        let mut app = Tester::new(
            App::new(Vec::new(), |_, _| {}, |tokens, token, _| tokens.push(token))
                .on_activity_token(|token| token),
        );
        for secret in ["first", "second"] {
            let token = ActivityToken {
                id: "existing".into(),
                token: secret.into(),
            };
            assert!(!format!("{token:?}").contains(secret));
            app.activity_token(token);
        }
        assert_eq!(app.state()[1].token, "second");
    }
}

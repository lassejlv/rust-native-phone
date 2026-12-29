use std::{fmt, path::Path, time::Duration};

use crate::{Commands, EffectKind, Element, Handle, Slot, Value, View};

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum MediaSourceKind {
    Asset,
    File,
    Https,
    Invalid,
}

/// A playback location. Invalid locations fail on play, without opening anything.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MediaSource {
    location: MediaSourceKind,
    value: String,
}

impl fmt::Debug for MediaSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MediaSource").field(&self.location).finish()
    }
}

impl MediaSource {
    const INVALID: Self = Self {
        location: MediaSourceKind::Invalid,
        value: String::new(),
    };

    /// A path relative to the app's assets directory, without `.` or `..` components.
    #[must_use]
    pub fn asset(path: &str) -> Self {
        if path.contains(['\0', '\\', ':'])
            || path.split('/').any(|part| matches!(part, "" | "." | ".."))
        {
            return Self::INVALID;
        }
        Self {
            location: MediaSourceKind::Asset,
            value: path.into(),
        }
    }

    /// An absolute UTF-8 path to a file the app can already read.
    #[must_use]
    pub fn file(path: impl AsRef<Path>) -> Self {
        let Some(value) = path.as_ref().to_str() else {
            return Self::INVALID;
        };
        if !value.starts_with('/') || value.contains('\0') {
            return Self::INVALID;
        }
        Self {
            location: MediaSourceKind::File,
            value: value.into(),
        }
    }

    /// An HTTPS URL without embedded credentials. Nothing is fetched until play.
    #[must_use]
    pub fn https(address: &str) -> Self {
        let Ok(url) = url::Url::parse(address) else {
            return Self::INVALID;
        };
        if url.scheme() != "https"
            || !address
                .get(..8)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
            || address[8..].starts_with('/')
            || !url.username().is_empty()
            || url.password().is_some()
            || address.contains(['\\', '\0'])
            || address.chars().any(char::is_whitespace)
        {
            return Self::INVALID;
        }
        Self {
            location: MediaSourceKind::Https,
            value: url.into(),
        }
    }

    #[doc(hidden)]
    pub fn parts(&self) -> (MediaSourceKind, &str) {
        (self.location, &self.value)
    }
}

/// A foreground player owned by a view. Replacing its source releases the old player.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Media {
    /// Where to read the media.
    pub source: MediaSource,
    /// Whether to display a video surface.
    pub video: bool,
}

/// A request sent to a mounted player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCommand {
    /// Start or resume.
    Play,
    /// Pause without discarding the position.
    Pause,
    /// Request an absolute position.
    Seek(Duration),
}

/// Playback failures never include the source URL or local path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaError {
    /// A malformed path, non-HTTPS URL or embedded credentials.
    InvalidSource,
    /// The platform couldn't open, decode or continue playing the source.
    Playback,
    /// The platform denied access to the audio session.
    AudioFocus,
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSource => "Invalid media source",
            Self::Playback => "Couldn't play this media",
            Self::AudioFocus => "Audio is unavailable",
        })
    }
}

impl std::error::Error for MediaError {}

/// Current native player state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaState {
    /// Opening the source or buffering.
    Loading,
    /// Playback is advancing.
    Playing,
    /// Paused by the app or system. Resume explicitly.
    Paused,
    /// Reached the end. Play again to restart.
    Completed,
    /// Playback stopped. Play again to retry.
    Failed(MediaError),
}

/// A player state change or periodic progress report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaEvent {
    /// What the player is doing.
    pub state: MediaState,
    /// Current time from the start.
    pub position: Duration,
    /// Total length, if known.
    pub duration: Option<Duration>,
}

impl<M: 'static> View<M> {
    /// Mount an inline, aspect-fit player. Give it a unique key and an accessibility label.
    pub fn video(
        &mut self,
        key: &str,
        source: MediaSource,
        event: impl FnOnce(MediaEvent) -> M + 'static,
    ) -> Handle<'_, M, Media> {
        self.player(
            key,
            Media {
                source,
                video: true,
            },
            event,
        )
        .height(200.0)
    }

    /// Mount a player without a video surface. Supply buttons for playback.
    pub fn audio(
        &mut self,
        key: &str,
        source: MediaSource,
        event: impl FnOnce(MediaEvent) -> M + 'static,
    ) {
        self.player(
            key,
            Media {
                source,
                video: false,
            },
            event,
        );
    }

    fn player(
        &mut self,
        key: &str,
        media: Media,
        event: impl FnOnce(MediaEvent) -> M + 'static,
    ) -> Handle<'_, M, Media> {
        self.add(Element::Media(media))
            .key(key)
            .handle(Slot::Media, move |value| match value {
                Value::Media(snapshot) => Some(event(snapshot)),
                _ => None,
            })
    }
}

impl<M: 'static> Commands<M> {
    /// Start or resume a mounted audio or video player. Missing keys do nothing.
    pub fn play(&mut self, key: &str) {
        self.push(EffectKind::Media(key.into(), MediaCommand::Play));
    }

    /// Pause playback, including a pending start.
    pub fn pause(&mut self, key: &str) {
        self.push(EffectKind::Media(key.into(), MediaCommand::Pause));
    }

    /// Seek in the current source, or set the start position before play.
    pub fn seek(&mut self, key: &str, position: Duration) {
        self.push(EffectKind::Media(key.into(), MediaCommand::Seek(position)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_require_an_explicit_boundary_and_keep_urls_out_of_logs() {
        for path in [
            "",
            "/private",
            "../clip",
            "clips/../a",
            "https://host",
            "bad\0path",
        ] {
            assert_eq!(MediaSource::asset(path), MediaSource::INVALID);
        }
        assert_eq!(MediaSource::file("relative"), MediaSource::INVALID);
        for address in [
            "http://host",
            "file:///clip",
            "https://user:pass@host",
            "https://",
            "https:clip.mp4",
            "https:///clip.mp4",
        ] {
            assert_eq!(MediaSource::https(address), MediaSource::INVALID);
        }
        let url = "https://example.org/movie?private=1";
        let source = MediaSource::https(url);
        assert_eq!(source.parts(), (MediaSourceKind::Https, url));
        assert!(!format!("{source:?}").contains("private"));
    }

    #[test]
    fn a_new_source_retires_the_old_callback_even_with_the_same_key() {
        use crate::Tree;

        let mut tree = Tree::default();
        let mut last_id = 0;
        let mut render = |asset: &str, height| {
            let mut view = View::<MediaEvent>::new();
            view.video("clip", MediaSource::asset(asset), |e| e)
                .height(height);
            let (next, _) = tree.next(view.finish().0.0, &mut last_id);
            tree = next;
            tree.find_key("clip").unwrap()
        };
        let original = render("sunrise.mp4", 180.0);
        assert_eq!(render("sunrise.mp4", 250.0), original);
        assert_ne!(render("sunset.mp4", 250.0), original);
        assert!(tree.get(original).is_none());
    }

    #[cfg(all(feature = "serde", feature = "json"))]
    #[test]
    fn android_receives_the_location_separately_from_the_path() {
        let mut view = View::<MediaEvent>::new();
        view.audio("clip", MediaSource::file("/tmp/a b.m4a"), |e| e);
        let drafts = view.finish().0.0;
        assert_eq!(
            serde_json::to_value(&drafts[1].element).unwrap(),
            serde_json::json!({
                "kind": "media",
                "video": false,
                "source": { "location": "File", "value": "/tmp/a b.m4a" }
            })
        );
    }
}

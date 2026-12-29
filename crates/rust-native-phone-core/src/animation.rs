/// How a view moves to its new value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Animation {
    /// Slow to a stop over 200 milliseconds.
    EaseOut,
    /// A critically damped spring that keeps its velocity when interrupted.
    Spring,
}

/// Feedback while a finger is down, without changing the tap or long press action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum Pressed {
    /// Dim the view until release.
    Dim,
    /// Compress the view slightly, or dim it with reduced motion.
    Scale,
}

/// The requested presentation of a view. The state and tap handlers always update immediately.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Motion {
    /// Opacity, between 0 and 1.
    pub opacity: f32,
    /// Animate changes of frame, opacity and numeric text.
    pub animation: Option<Animation>,
    /// Fade on insertion and removal.
    pub transition: Option<Animation>,
    /// While a tap target is pressed.
    pub pressed: Option<Pressed>,
    /// Pulse the placeholder while loading.
    pub pulse: bool,
    /// Whole number shown by this label.
    pub number: Option<i32>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            animation: None,
            transition: None,
            pressed: None,
            pulse: false,
            number: None,
        }
    }
}

impl Motion {
    /// Apply the system's reduced motion preference. Press feedback stays immediate.
    #[must_use]
    pub fn reduced(self) -> Self {
        Self {
            animation: None,
            transition: None,
            pressed: self.pressed.map(|_| Pressed::Dim),
            pulse: false,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{App, Commands, Tester, View};

    #[test]
    fn opacity_is_bounded_and_ordinary_controls_remain_static() {
        let app = Tester::new(App::new(
            (),
            |_, v: &mut View<()>| {
                v.button("Save", ());
                v.number(-3).key("plain-number");
                v.label("Clear").opacity(-0.1);
                v.label("Opaque").opacity(2.0);
                v.label("Invalid").opacity(f32::NAN);
            },
            |_, _, _: &mut Commands<()>| {},
        ));
        assert_eq!(app.motion("Save"), None);
        assert!(app.shows("-3"));
        assert_eq!(app.motion("plain-number").unwrap().animation, None);
        assert_eq!(app.motion("Clear").unwrap().opacity, 0.0);
        assert_eq!(app.motion("Opaque").unwrap().opacity, 1.0);
        assert_eq!(app.motion("Invalid").unwrap().opacity, 1.0);
    }
}

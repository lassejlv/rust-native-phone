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

/// Timing for this view's spring animations.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Spring {
    /// Period in seconds of the spring without damping.
    pub response: f32,
    /// One stops without overshoot; smaller values bounce.
    pub damping_ratio: f32,
}

/// Scale and opacity multipliers at full press.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct PressFeedback {
    /// Size relative to the unpressed view.
    pub scale: f32,
    /// Opacity relative to the unpressed view.
    pub opacity: f32,
}

/// The requested presentation of a view. The state and tap handlers always update immediately.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Motion {
    /// Offset right and down in points, without affecting layout.
    pub translation: [f32; 2],
    /// Extra offset at the invisible end of a transition.
    pub slide: [f32; 2],
    /// Custom timing for any `Animation::Spring` on this view.
    pub spring: Option<Spring>,
    /// Custom target for `Pressed::Scale`.
    pub press_feedback: Option<PressFeedback>,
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
            translation: [0.0; 2],
            slide: [0.0; 2],
            spring: None,
            press_feedback: None,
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
            slide: [0.0; 2],
            spring: None,
            press_feedback: None,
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

use crate::{Animation, Motion, Pressed, Spring};

#[derive(Debug, Clone)]
struct Track {
    value: f64,
    velocity: f64,
    target: f64,
    remaining: f64,
    animation: Option<Animation>,
}

impl Track {
    fn new(value: f64) -> Self {
        Self {
            value,
            velocity: 0.0,
            target: value,
            remaining: 0.0,
            animation: None,
        }
    }

    fn to(&mut self, target: f64, animation: Option<Animation>) {
        if animation.is_none() {
            *self = Self::new(target);
        } else if self.target != target {
            self.target = target;
            self.remaining = 0.2;
            self.animation = animation;
        }
    }

    fn advance(&mut self, dt: f64, spring: Option<Spring>) {
        if dt <= 0.0 {
            return;
        }
        let offset = self.value - self.target;
        match self.animation {
            None => return,
            Some(Animation::EaseOut) if dt < self.remaining => {
                let fraction = 1.0 - dt / self.remaining;
                self.remaining -= dt;
                self.value = self.target + offset * fraction.powi(3);
                self.velocity = 0.0;
                return;
            }
            Some(Animation::Spring) => {
                let (rate, ratio) = spring.map_or((24.0, 1.0), |s| {
                    (
                        std::f64::consts::TAU / f64::from(s.response),
                        f64::from(s.damping_ratio),
                    )
                });
                let drag = rate * ratio;
                let decay = (-drag * dt).exp();
                let frequency = rate * (1.0 - ratio * ratio).sqrt();
                let (sin, cos) = if frequency == 0.0 {
                    (dt, 1.0)
                } else {
                    let (sin, cos) = (frequency * dt).sin_cos();
                    (sin / frequency, cos)
                };
                let tangent = self.velocity + drag * offset;
                self.value = self.target + (offset * cos + tangent * sin) * decay;
                self.velocity = (self.velocity * cos
                    - (drag * self.velocity + rate * rate * offset) * sin)
                    * decay;
                if (self.value - self.target).abs() > 0.0001 || self.velocity.abs() > 0.002 {
                    return;
                }
            }
            Some(Animation::EaseOut) => {}
        }
        *self = Self::new(self.target);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub opacity: f64,
    pub number: Option<i32>,
    pub running: bool,
}

#[derive(Debug, Clone)]
pub struct Playback {
    settings: Motion,
    translation: [Track; 2],
    opacity: Track,
    number: Track,
    press: Track,
    bounds: Option<[Track; 4]>,
    phase: f64,
}

impl Playback {
    pub fn new(settings: Motion) -> Self {
        let opacity = f64::from(settings.opacity);
        let mut alpha = Track::new(if settings.transition.is_some() {
            0.0
        } else {
            opacity
        });
        alpha.to(opacity, settings.transition);
        let translation = std::array::from_fn(|i| {
            let target = f64::from(settings.translation[i]);
            let mut track = Track::new(target + f64::from(settings.slide[i]));
            track.to(target, settings.transition);
            track
        });
        Self {
            settings,
            translation,
            opacity: alpha,
            number: Track::new(f64::from(settings.number.unwrap_or_default())),
            press: Track::new(0.0),
            bounds: None,
            phase: 0.0,
        }
    }

    pub fn update(&mut self, settings: Motion) {
        if self.settings.translation != settings.translation
            || self.settings.animation != settings.animation
        {
            for (track, target) in self.translation.iter_mut().zip(settings.translation) {
                track.to(target.into(), settings.animation);
            }
        }
        if settings.opacity != self.settings.opacity
            || settings.transition != self.settings.transition
            || settings.animation != self.settings.animation
        {
            self.opacity.to(settings.opacity.into(), settings.animation);
        }
        if let Some(value) = settings.number {
            self.number
                .to(value.into(), self.settings.number.and(settings.animation));
        } else {
            self.number = Track::new(0.0);
        }
        if settings.pressed != self.settings.pressed {
            self.press = Track::new(0.0);
        }
        if settings.animation.is_none() {
            self.bounds = None;
        }
        self.settings = settings;
    }

    pub fn exit(&mut self) {
        let animation = self.settings.transition;
        self.settings.opacity = 0.0;
        self.settings.pulse = false;
        self.opacity.to(0.0, animation);
        for (track, distance) in self.translation.iter_mut().zip(self.settings.slide) {
            track.to(track.target + f64::from(distance), animation);
        }
    }

    pub fn resume_from(&mut self, previous: &Self) {
        self.opacity = previous.opacity.clone();
        self.opacity
            .to(self.settings.opacity.into(), self.settings.transition);
        self.translation.clone_from(&previous.translation);
        for (track, target) in self.translation.iter_mut().zip(self.settings.translation) {
            track.to(target.into(), self.settings.transition);
        }
    }

    pub fn layout(&mut self, before: [f64; 4], after: [f64; 4]) {
        if self.settings.animation.is_none() || before == after {
            return;
        }
        if before[2..].iter().chain(&after[2..]).any(|&v| v <= 0.0) {
            self.bounds = None;
            return;
        }
        let tracks = self.bounds.get_or_insert_with(|| before.map(Track::new));
        for (track, value) in tracks.iter_mut().zip(after) {
            track.to(value, self.settings.animation);
        }
    }

    pub fn frame(&mut self, dt: f64, down: bool, reduced: bool) -> Frame {
        let settings = if reduced {
            self.settings.reduced()
        } else {
            self.settings
        };
        if reduced {
            self.bounds = None;
            for (track, target) in self.translation.iter_mut().zip(settings.translation) {
                track.to(target.into(), None);
            }
            self.opacity.to(settings.opacity.into(), None);
            self.number
                .to(settings.number.unwrap_or_default().into(), None);
        }
        let scale = settings.pressed == Some(Pressed::Scale);
        self.press.to(
            f64::from(down && settings.pressed.is_some()),
            scale.then_some(Animation::Spring),
        );
        let mut running = settings.pulse;
        for track in [&mut self.opacity, &mut self.number, &mut self.press]
            .into_iter()
            .chain(&mut self.translation)
        {
            track.advance(dt, settings.spring);
            running |= track.animation.is_some();
        }
        let mut frame = Frame {
            x: self.translation[0].value,
            y: self.translation[1].value,
            scale_x: 1.0,
            scale_y: 1.0,
            opacity: self.opacity.value.clamp(0.0, 1.0),
            number: settings.number.map(|_| self.number.value.round() as i32),
            running,
        };
        if let Some(bounds) = &mut self.bounds {
            for track in bounds.iter_mut() {
                track.advance(dt, settings.spring);
            }
            frame.x += bounds[0].value - bounds[0].target;
            frame.y += bounds[1].value - bounds[1].target;
            frame.scale_x = (bounds[2].value / bounds[2].target).max(0.001);
            frame.scale_y = (bounds[3].value / bounds[3].target).max(0.001);
            if bounds.iter().any(|track| track.animation.is_some()) {
                frame.running = true;
            } else {
                self.bounds = None;
            }
        }
        if scale {
            let (size, opacity) = settings.press_feedback.map_or((0.97, 1.0), |feedback| {
                (f64::from(feedback.scale), f64::from(feedback.opacity))
            });
            let factor = (1.0 - (1.0 - size) * self.press.value).max(0.001);
            frame.scale_x *= factor;
            frame.scale_y *= factor;
            frame.opacity *= (1.0 - (1.0 - opacity) * self.press.value).clamp(0.0, 1.0);
        } else {
            frame.opacity *= 1.0 - 0.4 * self.press.value;
        }
        if settings.pulse {
            self.phase += dt * std::f64::consts::TAU / 1.6;
            frame.opacity *= 0.75 + 0.25 * self.phase.cos();
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refreshing_an_unchanged_view_does_not_restart_its_fade() {
        let settings = Motion {
            transition: Some(Animation::EaseOut),
            ..Motion::default()
        };
        let mut motion = Playback::new(settings);
        let mid = motion.frame(0.1, false, false);
        assert!(mid.running && 0.0 < mid.opacity && mid.opacity < 1.0);
        motion.update(settings);
        let end = motion.frame(0.1, false, false);
        assert_eq!((end.opacity, end.running), (1., false));
        motion.update(Motion {
            opacity: 0.25,
            ..settings
        });
        let static_change = motion.frame(0.0, false, false);
        assert_eq!(
            (static_change.opacity, static_change.running),
            (0.25, false)
        );
    }

    #[test]
    fn releasing_a_press_restores_the_requested_opacity() {
        let mut motion = Playback::new(Motion {
            pressed: Some(Pressed::Dim),
            opacity: 0.5,
            ..Motion::default()
        });
        assert_eq!(motion.frame(0.0, true, false).opacity, 0.3);
        assert_eq!(motion.frame(0.0, false, false).opacity, 0.5);
    }

    #[test]
    fn reversing_a_spring_preserves_position_and_momentum() {
        let settings = Motion {
            animation: Some(Animation::Spring),
            number: Some(0),
            ..Motion::default()
        };
        let mut motion = Playback::new(settings);
        let a = [20., 20., 40., 40.];
        let b = [40., 80., 80., 40.];
        motion.layout(a, b);
        motion.update(Motion {
            opacity: 0.2,
            number: Some(100),
            ..settings
        });
        let start = motion.frame(0.0, false, false);
        assert_eq!((start.y, start.scale_x), (-60., 0.5));
        let mid = motion.frame(0.05, false, false);
        assert!((1..100).contains(&mid.number.unwrap()));
        assert!(mid.opacity < 1.0 && mid.opacity > 0.2);
        motion.layout(b, a);
        motion.update(settings);
        let same = motion.frame(0.0, false, false);
        assert_eq!(same.y + a[1], mid.y + b[1]);
        assert_eq!(same.number, mid.number);
        let next = motion.frame(0.001, false, false);
        assert!(next.y > same.y);
        assert!(next.opacity < same.opacity);
        let end = motion.frame(2.0, false, false);
        assert_eq!(
            (end.y, end.scale_x, end.opacity, end.number, end.running),
            (0., 1., 1., Some(0), false)
        );
    }

    #[test]
    fn reduced_motion_stops_an_active_pulse_and_snaps_to_the_destination() {
        let mut settings = Motion {
            animation: Some(Animation::Spring),
            transition: Some(Animation::EaseOut),
            pulse: true,
            pressed: Some(Pressed::Scale),
            number: Some(-4),
            ..Motion::default()
        };
        let mut motion = Playback::new(settings);
        assert_eq!(motion.frame(0.0, false, false).opacity, 0.0);
        assert_eq!(motion.frame(0.8, false, false).opacity, 0.5);
        assert_eq!(motion.frame(0.8, false, false).opacity, 1.0);
        settings.number = Some(32);
        motion.update(settings);
        motion.layout([0., 0., 10., 10.], [0., 30., 10., 10.]);
        assert!(motion.frame(0.05, true, false).scale_y < 1.);
        let reduced = motion.frame(0.0, true, true);
        assert_eq!(
            (
                reduced.number,
                reduced.y,
                reduced.scale_y,
                reduced.opacity,
                reduced.running
            ),
            (Some(32), 0., 1., 0.6, false)
        );
        assert_eq!(motion.frame(0.0, false, true).opacity, 1.);
    }
}

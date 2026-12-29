use rust_native_phone::{
    Align, ButtonStyle, Color, DragItem, Gesture, Reorder, Role, SwipeDirection, TextStyle, View,
};

use crate::state::Msg::{self as AppMsg, Gestures};

const INKS: [(&str, Color); 3] = [
    ("Lake", Color::adaptive(0x28649c, 0x93cafd)),
    ("Moss", Color::adaptive(0x227055, 0x77dcaf)),
    ("Clay", Color::adaptive(0xac4930, 0xffac90)),
];

#[derive(Debug)]
pub struct Demo {
    ink: usize,
    scale: f64,
    angle: f64,
    pinch: f64,
    turn: f64,
    order: Vec<&'static str>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            ink: 0,
            scale: 1.0,
            angle: 0.0,
            pinch: 1.0,
            turn: 0.0,
            order: vec!["Sketch", "Outline", "Color", "Review", "Print"],
        }
    }
}

#[derive(Debug)]
pub enum Msg {
    Pinch(Gesture),
    Rotate(Gesture),
    Swipe(SwipeDirection),
    Choose(usize),
    Drop(DragItem),
    Reset,
    Move(Reorder),
    First(usize),
}

impl Demo {
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Pinch(Gesture::Began(f) | Gesture::Changed(f)) => self.pinch = f,
            Msg::Pinch(Gesture::Ended(f)) => {
                self.scale = (self.scale * f).clamp(0.4, 1.5);
                self.pinch = 1.0;
            }
            Msg::Pinch(Gesture::Cancelled) => self.pinch = 1.0,
            Msg::Rotate(Gesture::Began(r) | Gesture::Changed(r)) => self.turn = r,
            Msg::Rotate(Gesture::Ended(r)) => {
                self.angle += r;
                self.turn = 0.0;
            }
            Msg::Rotate(Gesture::Cancelled) => self.turn = 0.0,
            Msg::Swipe(direction) => {
                let step = match direction {
                    SwipeDirection::Left | SwipeDirection::Up => 1,
                    SwipeDirection::Right | SwipeDirection::Down => INKS.len() - 1,
                };
                self.ink = (self.ink + step) % INKS.len();
            }
            Msg::Choose(ink) => self.ink = ink,
            Msg::Drop(item) => {
                if let Some(index) = INKS.iter().position(|(name, _)| *name == item.id) {
                    self.ink = index;
                }
            }
            Msg::Reset => {
                self.scale = 1.0;
                self.angle = 0.0;
                self.turn = 0.0;
                self.pinch = 1.0;
            }
            Msg::Move(change) => {
                let step = self.order.remove(change.from);
                self.order.insert(change.to, step);
            }
            Msg::First(index) => self.order[..=index].rotate_right(1),
        }
    }

    pub fn view(&self, v: &mut View<AppMsg>) {
        let scale = (self.scale * self.pinch).clamp(0.4, 1.5);
        let angle = self.angle + self.turn;
        let (name, ink) = INKS[self.ink];
        v.column(|v| {
            v.drawing(220.0, |d| {
                for i in 0..12 {
                    let a = angle + f64::from(i) * std::f64::consts::TAU / 12.0;
                    let distance = 0.24 * scale;
                    d.circle(
                        (0.5 + distance * a.cos()) as f32,
                        (0.5 + distance * a.sin()) as f32,
                        (scale * (4.0 + f64::from(i) * 0.72)) as f32,
                    )
                    .fill(ink);
                }
            })
            .width(220.0)
            .accessibility(format!("{name} ink"));
        })
        .align(Align::Center)
        .background(Color::Surface)
        .radius(20.0)
        .key("print")
        .on_tap(Gestures(Msg::Choose((self.ink + 1) % INKS.len())))
        .on_double_tap(Gestures(Msg::Reset))
        .on_pinch(|sample| Gestures(Msg::Pinch(sample)))
        .on_rotation(|sample| Gestures(Msg::Rotate(sample)))
        .on_swipe(|direction| Gestures(Msg::Swipe(direction)))
        .on_drop("ink", |item| Gestures(Msg::Drop(item)));
        v.row(|v| {
            v.label(format!(
                "{name} · {:.0}% · {:.0}°",
                scale * 100.0,
                angle.to_degrees()
            ))
            .style(TextStyle::Headline);
            v.spacer();
            v.button("Reset", Gestures(Msg::Reset))
                .style(ButtonStyle::Plain);
        });
        v.label("Pinch or twist the print. Double-tap to reset its size and angle. Tap or swipe to change ink.")
            .color(Color::Secondary);
        v.row(|v| {
            for (index, (name, ink)) in INKS.into_iter().enumerate() {
                if index > 0 {
                    v.spacer();
                }
                v.column(|v| {
                    v.drawing(48.0, |d| {
                        d.circle(0.5, 0.5, 20.0).fill(ink);
                    })
                    .width(64.0);
                    v.label(name);
                })
                .align(Align::Center)
                .accessibility(name)
                .draggable(DragItem::new("ink", name))
                .on_tap(Gestures(Msg::Choose(index)));
            }
        });
        v.label("Hold an ink and drag it onto the print.")
            .color(Color::Secondary);
    }

    pub fn list(&self, v: &mut View<AppMsg>) {
        v.list(|list| {
            list.section("Steps", |rows| {
                for (index, step) in self.order.iter().enumerate() {
                    let row = rows.row(step, |v| {
                        v.label(format!("{}", index + 1)).color(Color::Secondary);
                        v.label(*step);
                        v.spacer();
                    });
                    if index > 0 {
                        row.on_tap(Gestures(Msg::First(index))).swipe(
                            "Move first",
                            Role::Normal,
                            Gestures(Msg::First(index)),
                        );
                    }
                }
            })
            .on_reorder(|change| Gestures(Msg::Move(change)))
            .footer(
                "Hold a step and drop it on another to take its place. Tap a step to put it first.",
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{pages, state};
    use rust_native_phone::{App, Tester};

    #[test]
    fn preview_and_commit_are_relative_to_the_original_print() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Gestures");
        app.pinch("print", Gesture::Began(1.1));
        app.pinch("print", Gesture::Changed(1.4));
        app.rotate("print", Gesture::Changed(1.0));
        assert!(app.shows("Lake · 140% · 57°"));
        app.pinch("print", Gesture::Cancelled);
        app.rotate("print", Gesture::Ended(std::f64::consts::FRAC_PI_2));
        assert!(app.shows("Lake · 100% · 90°"));
        app.double_tap("print");
        assert!(app.shows("Lake · 100% · 0°"));
        app.swipe_direction("print", SwipeDirection::Left);
        assert!(app.shows("Moss · 100% · 0°"));
        assert!(app.drag_and_drop("Clay", "print"));
        assert!(app.shows("Clay · 100% · 0°"));
    }

    #[test]
    fn steps_move_from_state_after_drag_tap_and_swipe() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Reorder a list");
        assert!(app.drag_and_drop("Sketch", "Color"));
        assert_eq!(
            app.state().gestures.order,
            ["Outline", "Color", "Sketch", "Review", "Print"]
        );
        app.tap("Review");
        app.swipe("Sketch", 0);
        assert_eq!(
            app.state().gestures.order,
            ["Sketch", "Review", "Outline", "Color", "Print"]
        );
    }
}

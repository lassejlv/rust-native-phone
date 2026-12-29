//! Surface composition and animation at deterministic display times.

use rust_native_phone_core::{
    Animation, App, Color, Element, Gradient, GradientDirection, GradientStop, Motion, Pressed,
    Spring, Tester, View, playback::Playback,
};

#[test]
fn gradients_sort_clamp_extend_and_switch_back_to_two_colors() {
    let mut app = Tester::new(App::new(
        false,
        |legacy, v: &mut View<()>| {
            let stack = v
                .column(|_| {})
                .key("paint")
                .corners([8.0, -1.0, f32::NAN, 12.0])
                .clip()
                .linear_gradient(
                    GradientDirection::Vertical,
                    [
                        GradientStop::new(2.0, Color::Accent, 2.0),
                        GradientStop::new(0.25, Color::Secondary, 0.25),
                        GradientStop::new(0.5, Color::Primary, f32::NAN),
                    ],
                );
            if *legacy {
                stack.gradient(Gradient::Diagonal(Color::Primary, Color::Secondary));
            }
            v.button("Switch", ());
        },
        |legacy, (), _| *legacy = !*legacy,
    ));
    let decoration = |app: &Tester<bool, ()>| {
        let Element::Column(stack) = app.node("paint").unwrap().element.clone() else {
            panic!("expected a column")
        };
        stack.decoration.unwrap()
    };
    let before = decoration(&app);
    assert!(before.clip);
    assert_eq!(before.corners, Some([8.0, 0.0, 0.0, 12.0]));
    let (direction, stops) = before.linear_gradient.unwrap();
    assert_eq!(direction, GradientDirection::Vertical);
    assert_eq!(
        stops,
        [
            GradientStop::new(0.0, Color::Secondary, 0.25),
            GradientStop::new(0.25, Color::Secondary, 0.25),
            GradientStop::new(0.5, Color::Primary, 0.0),
            GradientStop::new(1.0, Color::Accent, 1.0),
        ]
    );
    app.tap("Switch");
    assert!(decoration(&app).linear_gradient.is_none());
    assert!(decoration(&app).gradient.is_some());
}

#[test]
fn invalid_settings_do_not_reach_native_layout_or_motion() {
    let app = Tester::new(App::new(
        (),
        |_, v: &mut View<()>| {
            v.button("Tune", ())
                .key("control")
                .width(40.0)
                .width_weight(f32::NAN)
                .width_weight(-1.0)
                .spring(0.0, 3.0)
                .press_feedback(-1.0, 2.0)
                .translate(f32::INFINITY, 5.0)
                .slide(8.0, f32::NAN, Animation::EaseOut);
        },
        |_, _, _| {},
    ));
    let control = app.node("control").unwrap();
    assert_eq!(control.common.width, Some(40.0));
    assert_eq!(control.common.width_weight, None);
    let motion = app.motion("control").unwrap();
    assert_eq!(
        motion.spring,
        Some(Spring {
            response: 0.1,
            damping_ratio: 1.0
        })
    );
    assert_eq!(motion.slide, [8.0, 0.0]);
    assert_eq!(motion.translation, [0.0, 5.0]);
    assert_eq!(motion.press_feedback.unwrap().opacity, 1.0);
    assert_eq!(motion.reduced().pressed, Some(Pressed::Dim));
    assert_eq!(motion.reduced().slide, [0.0; 2]);
}

#[test]
fn a_tuned_spring_keeps_momentum_during_reverse_and_composes_with_layout() {
    let settings = Motion {
        animation: Some(Animation::Spring),
        spring: Some(Spring {
            response: 0.4,
            damping_ratio: 0.5,
        }),
        ..Motion::default()
    };
    let mut player = Playback::new(settings);
    player.update(Motion {
        translation: [60.0, 0.0],
        ..settings
    });
    player.layout([10., 10., 20., 20.], [10., 40., 20., 20.]);
    let mid = player.frame(0.05, false, false);
    assert!(mid.x > 0.0 && mid.x < 60.0 && mid.y < 0.0);
    player.update(settings);
    assert_eq!(mid.x, player.frame(0.0, false, false).x);
    assert!(player.frame(0.001, false, false).x > mid.x);
    assert!(player.frame(0.23, false, false).x < 0.0);
    let end = player.frame(3.0, false, false);
    assert_eq!((end.x, end.y, end.running), (0.0, 0.0, false));
}

#[test]
fn press_and_slide_can_be_interrupted_or_reduced_without_replaying() {
    let app = Tester::new(App::new(
        (),
        |_, v: &mut View<()>| {
            v.button("Play", ())
                .opacity(0.5)
                .translate(5.0, 0.0)
                .press_feedback(0.875, 0.75)
                .slide(-16.0, 8.0, Animation::Spring)
                .spring(0.3, 0.9);
        },
        |_, _, _| {},
    ));
    let settings = app.motion("Play").unwrap();
    let mut player = Playback::new(settings);
    let start = player.frame(0.0, false, false);
    assert_eq!((start.x, start.y, start.opacity), (-11.0, 8.0, 0.0));
    let mid = player.frame(0.05, false, false);
    player.exit();
    assert_eq!(player.frame(0.0, false, false), mid);
    let next = player.frame(0.001, false, false);
    assert!(next.x > mid.x && next.opacity > mid.opacity);
    let mut resumed = Playback::new(settings);
    resumed.resume_from(&player);
    assert_eq!(resumed.frame(0.0, false, false), next);
    let held = resumed.frame(1.0, true, false);
    assert_eq!((held.x, held.opacity, held.scale_x), (5.0, 0.375, 0.875));
    let released = resumed.frame(1.0, false, false);
    assert_eq!((released.opacity, released.scale_x), (0.5, 1.0));
    let reduced = Playback::new(settings).frame(0.0, true, true);
    assert_eq!(
        (
            reduced.x,
            reduced.y,
            reduced.scale_x,
            reduced.opacity,
            reduced.running
        ),
        (5.0, 0.0, 1.0, 0.3, false)
    );
}

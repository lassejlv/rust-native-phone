use rust_native_phone::{
    Align, Animation, Color, GradientDirection, GradientStop, Icon, TextStyle, View,
};

use crate::state::Msg;

fn swatch(v: &mut View<Msg>, name: &str, colors: [u32; 3], weight: f32) {
    let [start, middle, end] = colors.map(Color::rgb);
    v.column(|_| {})
        .key(name)
        .height(128.0)
        .width_weight(weight)
        .linear_gradient(
            GradientDirection::Diagonal,
            [
                GradientStop::new(0.0, start, 1.0),
                GradientStop::new(0.4, middle, 0.85),
                GradientStop::new(1.0, end, 0.55),
            ],
        )
        .animate(Animation::Spring)
        .spring(0.32, 1.0);
}

pub fn view(warm: bool, v: &mut View<Msg>) {
    let (cool_share, warm_share) = if warm { (1.0, 2.0) } else { (2.0, 1.0) };
    v.row(|v| {
        swatch(v, "cool", [0x173a85, 0x117ea3, 0x52e4c8], cool_share);
        v.column(|_| {})
            .width(6.0)
            .height(128.0)
            .background(Color::Surface)
            .animate(Animation::Spring)
            .spring(0.32, 1.0);
        swatch(v, "warm", [0xffbf56, 0xff7448, 0xca3254], warm_share);
    })
    .key("mix")
    .spacing(2.0)
    .background(Color::Surface)
    .corners([28.0, 8.0, 28.0, 8.0])
    .clip()
    .accessibility(if warm {
        "Two parts warm, one cool"
    } else {
        "Two parts cool, one warm"
    });
    v.row(|v| {
        v.icon(Icon::Moon).color(Color::Secondary);
        v.spacer();
        v.label(if warm { "1 : 2" } else { "2 : 1" })
            .key("ratio")
            .style(TextStyle::Headline)
            .translate(if warm { 12.0 } else { -12.0 }, 0.0)
            .animate(Animation::Spring)
            .spring(0.32, 0.8);
        v.spacer();
        v.icon(Icon::Sun).color(Color::Secondary);
    })
    .align(Align::Center);
    v.button("Swap balance", Msg::SwapBalance)
        .press_feedback(0.97, 0.85)
        .spring(0.2, 1.0);
    if warm {
        v.label("Warm colors now take two thirds of the mix.")
            .key("warm-note")
            .color(Color::Secondary)
            .slide(0.0, 8.0, Animation::EaseOut);
    }
}

#[cfg(test)]
mod tests {
    use crate::{pages, state};
    use rust_native_phone::{App, Element, Tester};

    #[test]
    fn swapping_preserves_the_swatches_and_changes_their_shares() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Color balance");
        let mix = app.node("mix").unwrap().clone();
        let Element::Row(row) = mix.element else {
            panic!("expected a row")
        };
        assert!(row.decoration.unwrap().clip);
        assert_eq!(app.node("warm").unwrap().common.width_weight, Some(1.0));
        assert_eq!(app.motion("ratio").unwrap().translation, [-12.0, 0.0]);
        app.tap("Swap balance");
        assert_eq!(app.node("mix").unwrap().children, mix.children);
        assert_eq!(app.node("warm").unwrap().common.width_weight, Some(2.0));
        assert_eq!(app.motion("ratio").unwrap().translation, [12.0, 0.0]);
        assert_eq!(app.motion("warm-note").unwrap().slide, [0.0, 8.0]);
        app.tap("Swap balance");
        assert!(app.motion("warm-note").is_none());
    }
}

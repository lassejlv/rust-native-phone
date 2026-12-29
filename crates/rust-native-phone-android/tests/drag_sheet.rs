//! Verify the properties consumed separately by LayersElement and DragSheetElement.

use rust_native_phone_core::{Align, App, Color, Shadow, Tester, View};
use serde_json::{json, to_value};

#[test]
fn the_android_wire_format_only_adds_link_and_style_when_requested() {
    let mut app = Tester::new(App::new(
        0,
        |&index, v: &mut View<usize>| {
            v.layers(|v| {
                let button = v
                    .button("Cycle", 1)
                    .layer(Align::End, Align::End)
                    .key("cycle");
                if index == 1 {
                    button.above_sheet();
                }
                let sheet = v.drag_sheet([100, 300], index, |i| i, |_| {}).key("sheet");
                if index == 1 {
                    sheet
                        .background(Color::Background)
                        .top_radius(16.0)
                        .grip(40.0, 3.5)
                        .header_height(20.0)
                        .shadow(Shadow {
                            color: Color::Primary,
                            opacity: 0.25,
                            radius: 8.0,
                            offset: [0.0, -2.0],
                        })
                        .scroll_to_top_on_change(true);
                }
            });
        },
        |state, index, _| *state = index,
    ));
    let sheet = |app: &Tester<usize, usize>| to_value(&app.node("sheet").unwrap().element).unwrap();
    let common = |app: &Tester<usize, usize>| to_value(&app.node("cycle").unwrap().common).unwrap();
    assert!(sheet(&app).get("style").is_none());
    assert!(common(&app).get("above_sheet").is_none());
    app.tap("Cycle");
    assert_eq!(common(&app)["above_sheet"], true);
    assert_eq!(common(&app)["layer"]["vertical"], "end");
    assert_eq!(
        sheet(&app)["style"],
        json!({
            "background": "background", "top_radius": 16.0,
            "header_height": 20.0, "grip": [40.0, 3.5], "scroll_to_top_on_change": true,
            "shadow": {"color": "primary", "opacity": 0.25, "radius": 8.0, "offset": [0.0, -2.0]}
        })
    );
    app.tap_sheet_handle("sheet");
    assert!(sheet(&app).get("style").is_none());
    assert!(common(&app).get("above_sheet").is_none());
}

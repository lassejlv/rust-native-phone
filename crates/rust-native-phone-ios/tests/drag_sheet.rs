//! Exercise the handle hit region and display-link samples without UIKit.
#![cfg(not(target_os = "android"))]

#[path = "../src/drag_sheet/geometry.rs"]
mod geometry;

use geometry::{Header, spring};
use rust_native_phone_core::DragSheetStyle;

#[test]
fn a_compact_header_only_extends_the_center_target_over_the_scroll_view() {
    let header = Header::new(&DragSheetStyle {
        header_height: 18.0,
        grip: [32.0, 3.0],
        ..DragSheetStyle::default()
    });
    assert_eq!(header.hit_height(), 44.0);
    assert_eq!(header.thickness, 3.0);
    assert!(header.accepts(130.0, 17.0));
    assert!(header.accepts(22.0, 43.0));
    assert!(!header.accepts(23.0, 18.0));
    let tall = Header::new(&DragSheetStyle {
        header_height: 60.0,
        grip: [56.0, 80.0],
        ..DragSheetStyle::default()
    });
    assert_eq!(tall.thickness, 60.0);
    assert_eq!(tall.hit_height(), 60.0);
}

#[test]
fn reversing_the_spring_starts_at_the_caught_frame() {
    let caught = spring(160.0, 400.0, 320.0, 0.06).unwrap();
    assert!((160.0..400.0).contains(&caught));
    assert_eq!(spring(caught, 160.0, -300.0, 0.0), Some(caught));
    assert!(spring(caught, 160.0, -300.0, 0.04).unwrap() < caught);
    assert_eq!(spring(caught, 160.0, -300.0, 0.6), None);
    assert_eq!(spring(48.0, 44.0, -2000.0, 0.03), Some(44.0));
}

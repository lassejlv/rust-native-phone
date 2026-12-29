use rust_native_phone_core::DragSheetStyle;

#[derive(Clone, Copy)]
pub(super) struct Header {
    pub height: f64,
    pub width: f64,
    pub thickness: f64,
}

impl Header {
    pub(super) fn new(style: &DragSheetStyle) -> Self {
        Self {
            height: style.header_height.into(),
            width: style.grip[0].into(),
            thickness: style.grip[1].min(style.header_height).into(),
        }
    }

    pub(super) fn hit_height(self) -> f64 {
        self.height.max(44.0)
    }

    pub(super) fn accepts(self, distance_from_center: f64, y: f64) -> bool {
        y < self.height || distance_from_center <= self.width.max(44.0) / 2.0
    }
}

pub(super) fn spring(start: f64, target: f64, speed: f64, elapsed: f64) -> Option<f64> {
    let delta = start - target;
    let rate = 22.0;
    let remaining = (delta + (speed + rate * delta) * elapsed) * (-rate * elapsed).exp();
    if elapsed > 0.55 || (elapsed > 0.12 && remaining.abs() < 0.2) {
        None
    } else {
        Some((target + remaining).max(44.0))
    }
}

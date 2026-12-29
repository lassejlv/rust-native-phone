use rust_native_phone_core::{Coordinate, Map, MapCamera};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum User {
    #[default]
    Hidden,
    Pin(Coordinate),
    Dot,
    Tracking {
        heading: bool,
        revision: u32,
    },
}

impl User {
    pub fn for_map(map: &Map, authorized_and_visible: impl FnOnce() -> bool) -> Self {
        let tracking = matches!(map.camera, Some(MapCamera::Track { .. }));
        if (tracking || map.shows_user_location) && authorized_and_visible() {
            match map.camera {
                Some(MapCamera::Track { heading, revision }) => {
                    Self::Tracking { heading, revision }
                }
                _ => Self::Dot,
            }
        } else {
            map.user_position.map_or(Self::Hidden, Self::Pin)
        }
    }

    pub fn native(self) -> bool {
        matches!(self, Self::Dot | Self::Tracking { .. })
    }
}

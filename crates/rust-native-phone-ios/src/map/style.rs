use objc2::{AnyThread, msg_send, rc::Retained};
use objc2_map_kit::{
    MKHybridMapConfiguration, MKImageryMapConfiguration, MKMapConfiguration, MKMapType,
    MKPointOfInterestFilter, MKStandardMapConfiguration, MKStandardMapEmphasisStyle,
};
use objc2_ui_kit::UIView;
use rust_native_phone_core::{Map, MapStyle};

pub(super) fn apply(view: &UIView, props: &Map) {
    // SAFETY: The host owns a main-thread MKMapView. Configurations require iOS 16.
    unsafe {
        let filter = props.shows_points_of_interest.map(|show| {
            if show {
                MKPointOfInterestFilter::filterIncludingAllCategories()
            } else {
                MKPointOfInterestFilter::filterExcludingAllCategories()
            }
        });
        if !objc2::available!(ios = 16.0) {
            let kind = match props.style {
                MapStyle::Standard => MKMapType::Standard,
                MapStyle::Muted => MKMapType::MutedStandard,
                MapStyle::Hybrid => MKMapType::Hybrid,
                MapStyle::Satellite => MKMapType::Satellite,
            };
            let () = msg_send![view, setMapType: kind];
            let () = msg_send![view, setPointOfInterestFilter: filter.as_deref()];
            return;
        }
        let config: Retained<MKMapConfiguration> = match props.style {
            MapStyle::Standard | MapStyle::Muted => {
                let emphasis = if props.style == MapStyle::Muted {
                    MKStandardMapEmphasisStyle::Muted
                } else {
                    MKStandardMapEmphasisStyle::Default
                };
                let config = MKStandardMapConfiguration::initWithEmphasisStyle(
                    MKStandardMapConfiguration::alloc(),
                    emphasis,
                );
                if filter.is_some() {
                    config.setPointOfInterestFilter(filter.as_deref());
                }
                Retained::into_super(config)
            }
            MapStyle::Hybrid => {
                let config = MKHybridMapConfiguration::new();
                if filter.is_some() {
                    config.setPointOfInterestFilter(filter.as_deref());
                }
                Retained::into_super(config)
            }
            MapStyle::Satellite => Retained::into_super(MKImageryMapConfiguration::new()),
        };
        let () = msg_send![view, setPreferredConfiguration: &*config];
    }
}

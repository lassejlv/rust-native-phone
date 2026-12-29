use std::{
    cell::{Cell, RefCell},
    ptr::NonNull,
};

use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send,
    rc::Retained, runtime::NSObjectProtocol,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_location::CLLocationCoordinate2D;
use objc2_foundation::{NSArray, NSNumber, NSObject, ns_string};
use objc2_map_kit::{
    MKMapPoint, MKMapRect, MKMapSize, MKMapType, MKPointAnnotation, MKPolyline, MKPolylineRenderer,
};
use objc2_ui_kit::{
    NSLayoutConstraint, UIAccessibilityIsReduceMotionEnabled, UIEdgeInsets, UIResponder,
    UIUserInterfaceLayoutDirection, UIView,
};
use rust_native_phone_core::{Coordinate, Icon, Map, MapCamera, MapLine, MapStyle};

use crate::style;

struct Marker {
    view: Retained<UIView>,
    x: Retained<NSLayoutConstraint>,
    y: Retained<NSLayoutConstraint>,
}

pub(crate) struct MapState {
    map: Retained<UIView>,
    props: RefCell<Option<Map>>,
    markers: RefCell<Vec<Marker>>,
    user: RefCell<Option<Retained<MKPointAnnotation>>>,
    lines: RefCell<Vec<(Retained<MKPolyline>, Retained<MKPolylineRenderer>)>>,
    camera_pending: Cell<bool>,
    size: Cell<CGSize>,
}

define_class!(
    // SAFETY: UIView supports subclassing and the native map and its delegate stay on the main thread.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPMap"]
    #[ivars = MapState]
    pub(crate) struct MapHost;

    // SAFETY: UIView implements this protocol.
    unsafe impl NSObjectProtocol for MapHost {}

    impl MapHost {
        #[unsafe(method(layoutSubviews))]
        fn layout(&self) {
            // SAFETY: Same selector and signature as UIView.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            let bounds = self.bounds();
            if bounds.size.width <= 0.0 || bounds.size.height <= 0.0 { return; }
            let state = self.ivars();
            let resized = state.size.replace(bounds.size) != bounds.size;
            if resized {
                state.map.setFrame(bounds);
            }
            if state.camera_pending.replace(false) || resized {
                self.move_camera(!resized && !UIAccessibilityIsReduceMotionEnabled());
            }
            self.place_markers();
        }

        #[unsafe(method(mapViewDidChangeVisibleRegion:))]
        fn moved(&self, _map: &UIView) {
            self.place_markers();
        }

        #[unsafe(method_id(mapView:viewForAnnotation:))]
        fn annotation(&self, _map: &UIView, item: &NSObject) -> Option<Retained<UIView>> {
            self.user_annotation(item)
        }

        #[unsafe(method_id(mapView:rendererForOverlay:))]
        fn renderer(&self, _map: &UIView, overlay: &NSObject) -> Option<Retained<MKPolylineRenderer>> {
            self.ivars().lines.borrow().iter()
                .find(|(line, _)| std::ptr::eq(Retained::as_ptr(line).cast::<NSObject>(), overlay))
                .map(|(_, renderer)| renderer.clone())
        }
    }
);

impl MapHost {
    fn user_annotation(&self, item: &NSObject) -> Option<Retained<UIView>> {
        let user = self.ivars().user.borrow();
        if !std::ptr::eq(Retained::as_ptr(user.as_ref()?).cast::<NSObject>(), item) {
            return None;
        }
        let glyph = style::symbol(Icon::Symbol("location.fill"));
        // SAFETY: This is our MKPointAnnotation. MKMarkerAnnotationView is a UIView on iOS.
        unsafe {
            let view: objc2::rc::Allocated<UIView> =
                msg_send![class!(MKMarkerAnnotationView), alloc];
            let view: Retained<UIView> = msg_send![view, initWithAnnotation: item, reuseIdentifier: ns_string!("RNPPosition")];
            let () = msg_send![&*view, setGlyphImage: glyph.as_deref()];
            let () = msg_send![&*view, setMarkerTintColor: self.tintColor().as_deref()];
            Some(view)
        }
    }

    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        // SAFETY: The generated MKMapView type is macOS-only. On iOS it inherits from UIView.
        let map: Retained<UIView> = unsafe { msg_send![class!(MKMapView), new] };
        let this = Self::alloc(mtm).set_ivars(MapState {
            map,
            props: RefCell::default(),
            markers: RefCell::default(),
            user: RefCell::default(),
            lines: RefCell::default(),
            camera_pending: Cell::new(false),
            size: Cell::new(CGSize::ZERO),
        });
        // SAFETY: UIView's designated initializer and MKMapView's weak delegate property.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        this.setTranslatesAutoresizingMaskIntoConstraints(false);
        this.setClipsToBounds(true);
        this.addSubview(&this.ivars().map);
        // SAFETY: The host implements the optional MKMapViewDelegate selectors above.
        let () = unsafe { msg_send![&*this.ivars().map, setDelegate: &*this] };
        this
    }

    pub(crate) fn apply(&self, props: &Map) {
        let state = self.ivars();
        let old = state.props.replace(Some(props.clone()));
        let map = &*state.map;
        if old.as_ref().is_none_or(|old| old.style != props.style) {
            let style = match props.style {
                MapStyle::Muted => MKMapType::MutedStandard,
                MapStyle::Satellite => MKMapType::Satellite,
            };
            // SAFETY: MKMapView accepts the corresponding MKMapType values on iOS.
            let () = unsafe { msg_send![map, setMapType: style] };
        }
        if old
            .as_ref()
            .is_none_or(|old| old.gestures != props.gestures)
        {
            // SAFETY: These are BOOL setters on MKMapView.
            unsafe {
                let () = msg_send![map, setScrollEnabled: props.gestures];
                let () = msg_send![map, setZoomEnabled: props.gestures];
                let () = msg_send![map, setRotateEnabled: props.gestures];
                let () = msg_send![map, setPitchEnabled: props.gestures];
            }
        }
        if old.as_ref().is_none_or(|old| old.lines != props.lines) {
            self.set_lines(&props.lines);
        }
        if old.as_ref().and_then(|old| old.user_position) != props.user_position {
            self.set_position(props.user_position);
        }
        if old.as_ref().is_none_or(|old| {
            old.camera != props.camera
                || (props.camera == Some(MapCamera::Follow)
                    && old.user_position != props.user_position)
        }) {
            state.camera_pending.set(true);
        }
        self.setNeedsLayout();
    }

    fn set_position(&self, point: Option<Coordinate>) {
        let state = self.ivars();
        let current = state.user.borrow().clone();
        // SAFETY: MKPointAnnotation conforms to MKAnnotation and the map retains added annotations.
        unsafe {
            match (point, current) {
                (Some(point), Some(pin)) => pin.setCoordinate(coordinate(point)),
                (Some(point), None) => {
                    let pin = MKPointAnnotation::initWithCoordinate_title_subtitle(
                        MKPointAnnotation::alloc(),
                        coordinate(point),
                        Some(ns_string!("Your location")),
                        None,
                    );
                    state.user.replace(Some(pin.clone()));
                    let () = msg_send![&*state.map, addAnnotation: &*pin];
                }
                (None, Some(pin)) => {
                    state.user.take();
                    let () = msg_send![&*state.map, removeAnnotation: &*pin];
                }
                (None, None) => {}
            }
        }
    }

    fn set_lines(&self, paths: &[MapLine]) {
        let state = self.ivars();
        for (line, _) in state.lines.take() {
            // SAFETY: These overlays are the MKPolylines previously added to this map.
            let () = unsafe { msg_send![&*state.map, removeOverlay: &*line] };
        }
        for path in paths {
            let mut points: Vec<_> = path.points.iter().copied().map(coordinate).collect();
            let stroke = style::color(path.color);
            let dashes: Vec<_> = path
                .dashes
                .iter()
                .copied()
                .map(NSNumber::numberWithFloat)
                .collect();
            // SAFETY: MKPolyline copies a non-empty buffer of valid coordinates. The iOS
            // renderer's strokeColor takes UIColor, unlike the generated macOS setter.
            unsafe {
                let line = MKPolyline::polylineWithCoordinates_count(
                    NonNull::from(&mut points[0]),
                    points.len(),
                );
                let renderer =
                    MKPolylineRenderer::initWithPolyline(MKPolylineRenderer::alloc(), &line);
                let () = msg_send![&*renderer, setStrokeColor: &*stroke];
                renderer.setLineWidth(path.width.into());
                if !dashes.is_empty() {
                    renderer.setLineDashPattern(Some(&NSArray::from_retained_slice(&dashes)));
                }
                state.lines.borrow_mut().push((line.clone(), renderer));
                let () = msg_send![&*state.map, addOverlay: &*line];
            }
        }
    }

    pub(crate) fn markers(&self, views: Vec<Retained<UIView>>) {
        let state = self.ivars();
        for marker in state.markers.take() {
            marker.view.removeFromSuperview();
        }
        for view in views {
            self.addSubview(&view);
            let x = view
                .centerXAnchor()
                .constraintEqualToAnchor(&self.leftAnchor());
            let y = view
                .centerYAnchor()
                .constraintEqualToAnchor(&self.topAnchor());
            x.setActive(true);
            y.setActive(true);
            state.markers.borrow_mut().push(Marker { view, x, y });
        }
        self.setNeedsLayout();
    }

    fn place_markers(&self) {
        let state = self.ivars();
        let props = state.props.borrow();
        let Some(props) = props.as_ref() else { return };
        for (marker, at) in state.markers.borrow().iter().zip(&props.markers) {
            // SAFETY: This is MKMapView's coordinate conversion to the hosting UIView.
            let point: CGPoint = unsafe {
                msg_send![&*state.map, convertCoordinate: coordinate(*at), toPointToView: self]
            };
            let visible = point.x.is_finite() && point.y.is_finite();
            marker.view.setHidden(!visible);
            if visible {
                if marker.x.constant() != point.x {
                    marker.x.setConstant(point.x);
                }
                if marker.y.constant() != point.y {
                    marker.y.setConstant(point.y);
                }
            }
        }
    }

    fn move_camera(&self, animated: bool) {
        let state = self.ivars();
        let props = state.props.borrow();
        let Some(props) = props.as_ref() else { return };
        let (points, insets) = match &props.camera {
            Some(MapCamera::Fit { points, insets, .. }) => (points.as_slice(), *insets),
            Some(MapCamera::Follow) => (props.user_position.as_slice(), Default::default()),
            None => return,
        };
        let Some(rect) = bounds(points) else { return };
        let size = state.size.get();
        let mut padding = UIEdgeInsets {
            top: f64::from(insets.top).min(size.height * 0.49),
            left: f64::from(insets.start).min(size.width * 0.49),
            bottom: f64::from(insets.bottom).min(size.height * 0.49),
            right: f64::from(insets.end).min(size.width * 0.49),
        };
        if self.effectiveUserInterfaceLayoutDirection()
            == UIUserInterfaceLayoutDirection::RightToLeft
        {
            std::mem::swap(&mut padding.left, &mut padding.right);
        }
        // SAFETY: The iOS selector takes a finite MKMapRect, UIEdgeInsets and a BOOL.
        let () = unsafe {
            msg_send![&*state.map, setVisibleMapRect: rect, edgePadding: padding, animated: animated]
        };
    }
}

fn coordinate(point: Coordinate) -> CLLocationCoordinate2D {
    CLLocationCoordinate2D {
        latitude: point.latitude.clamp(-85.05112878, 85.05112878),
        longitude: point.longitude,
    }
}

fn bounds(points: &[Coordinate]) -> Option<MKMapRect> {
    let mut points = points.iter().copied().map(|point| {
        // SAFETY: The coordinate is within Web Mercator bounds.
        unsafe { MKMapPoint::for_coordinate(coordinate(point)) }
    });
    let first = points.next()?;
    let (mut min, mut max) = (first, first);
    for point in points {
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    let size = MKMapSize {
        width: (max.x - min.x).max(4096.0),
        height: (max.y - min.y).max(4096.0),
    };
    Some(MKMapRect {
        origin: MKMapPoint {
            x: (min.x + max.x - size.width) / 2.0,
            y: (min.y + max.y - size.height) / 2.0,
        },
        size,
    })
}

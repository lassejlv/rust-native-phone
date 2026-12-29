use std::cell::RefCell;

use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_core_foundation::{CFArray, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGColor, CGContext, CGGradient, CGGradientDrawingOptions};
use objc2_foundation::NSObject;
use objc2_quartz_core::CAShapeLayer;
use objc2_ui_kit::{
    UIBezierPath, UIBlurEffect, UIBlurEffectStyle, UIColor, UIGraphicsGetCurrentContext,
    UIResponder, UIScrollView, UITraitCollection, UIView, UIViewContentMode, UIVisualEffectView,
};
use rust_native_phone_core::{
    BlurStyle, Drawing, Gradient, GradientDirection, GradientStop, Segment, Stack,
};

use crate::{controls::round, style::color};

pub(crate) enum Paint {
    Drawing(Drawing),
    Surface(Stack),
    Mask([f32; 4]),
}

define_class!(
    // SAFETY: UIScrollView permits subclassing and all access stays on the main thread.
    #[unsafe(super(UIScrollView, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPSurfaceScroll"]
    pub(crate) struct SurfaceScroll;

    impl SurfaceScroll {
        #[unsafe(method(layoutSubviews))]
        fn layout(&self) {
            // SAFETY: Calls the inherited UIScrollView layout callback.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            if let Some(mask) = self.maskView() {
                mask.setFrame(self.bounds());
            }
        }
    }
);

impl SurfaceScroll {
    pub(crate) fn make(mtm: MainThreadMarker) -> Retained<UIScrollView> {
        // SAFETY: initWithFrame: is UIScrollView's designated initializer.
        let scroll: Retained<Self> =
            unsafe { msg_send![Self::alloc(mtm), initWithFrame: CGRect::ZERO] };
        Retained::into_super(scroll)
    }
}

define_class!(
    // SAFETY: UIView permits subclassing; the view has no custom drop behavior.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPPaintView"]
    #[ivars = RefCell<Paint>]
    pub(crate) struct PaintView;

    impl PaintView {
        #[unsafe(method(layoutSubviews))]
        fn layout(&self) {
            // SAFETY: Matches UIView's layout callback.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            if let Paint::Surface(stack) = &*self.ivars().borrow() && let Some(d) = &stack.decoration {
                if d.backdrop_blur.is_some() {
                    self.layout_material(stack);
                }
                if d.clip && let Some(view) = self.superview() && let Some(mask) = view.maskView() {
                    mask.setFrame(view.bounds());
                }
            }
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _: CGRect) {
            let size = self.bounds().size;
            match &*self.ivars().borrow() {
                Paint::Drawing(drawing) => draw_paths(drawing, size),
                Paint::Surface(stack) => self.draw_surface(stack, size),
                Paint::Mask(corners) => {
                    UIColor::blackColor().setFill();
                    outline(size, *corners).fill();
                }
            }
        }

        #[unsafe(method(traitCollectionDidChange:))]
        fn traits_changed(&self, previous: Option<&UITraitCollection>) {
            // SAFETY: Matches UIView's trait change callback.
            let () = unsafe { msg_send![super(self), traitCollectionDidChange: previous] };
            self.setNeedsDisplay();
        }
    }
);

impl PaintView {
    pub(crate) fn make(paint: Paint, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RefCell::new(paint));
        // SAFETY: initWithFrame: is UIView's designated initializer.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        view.setContentMode(UIViewContentMode::Redraw);
        view.setOpaque(false);
        view.setUserInteractionEnabled(false);
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        view
    }

    pub(crate) fn apply(&self, drawing: &Drawing) {
        self.ivars().replace(Paint::Drawing(drawing.clone()));
        self.setNeedsDisplay();
    }

    fn add_material(&self, style: BlurStyle) {
        let material = match style {
            BlurStyle::Thin => UIBlurEffectStyle::SystemThinMaterial,
            BlurStyle::Regular => UIBlurEffectStyle::SystemMaterial,
            BlurStyle::Thick => UIBlurEffectStyle::SystemThickMaterial,
        };
        let effect = UIBlurEffect::effectWithStyle(material, self.mtm());
        let blur = UIVisualEffectView::initWithEffect(
            UIVisualEffectView::alloc(self.mtm()),
            Some(&effect),
        );
        self.addSubview(&blur);
    }

    fn layout_material(&self, stack: &Stack) {
        let Some(blur) = self.subviews().firstObject() else {
            return;
        };
        let Some(d) = &stack.decoration else { return };
        let inset = d.border.map_or(0.0, |(_, width)| f64::from(width));
        let size = self.bounds().size;
        let size = CGSize::new(
            (size.width - inset * 2.0).max(0.0),
            (size.height - inset * 2.0).max(0.0),
        );
        let frame = CGRect::new(CGPoint::new(inset, inset), size);
        if blur.frame() == frame {
            return;
        }
        blur.setFrame(frame);
        let corners = d.corners.unwrap_or([stack.radius; 4]);
        if corners.iter().any(|r| *r > 0.0) {
            let mask = UIView::new(self.mtm());
            mask.setFrame(blur.bounds());
            mask.setBackgroundColor(Some(&UIColor::blackColor()));
            let shape = CAShapeLayer::new();
            shape.setFrame(mask.bounds());
            shape.setPath(Some(&outline(size, corners).CGPath()));
            // SAFETY: This fresh layer has no superlayer or other mask owner.
            unsafe { mask.layer().setMask(Some(&shape)) };
            blur.setMaskView(Some(&mask));
        }
    }

    fn draw_surface(&self, stack: &Stack, size: CGSize) {
        let Some(d) = &stack.decoration else { return };
        let path = outline(size, d.corners.unwrap_or([stack.radius; 4]));
        if let Some(shadow) = d.shadow {
            let layer = self.layer();
            layer.setShadowPath(Some(&path.CGPath()));
            // SAFETY: The dynamic color resolves in this view's drawing environment.
            let shadow_color = unsafe { color(shadow.color).CGColor() };
            layer.setShadowColor(Some(&shadow_color));
            layer.setShadowOpacity(shadow.opacity);
            layer.setShadowRadius(shadow.radius.into());
            layer.setShadowOffset(CGSize::new(
                shadow.offset[0].into(),
                shadow.offset[1].into(),
            ));
        }
        path.addClip();
        if let Some((direction, stops)) = &d.linear_gradient {
            draw_gradient(*direction, stops, size);
        } else if let Some(gradient) = d.gradient {
            let (direction, a, b) = match gradient {
                Gradient::Horizontal(a, b) => (GradientDirection::Horizontal, a, b),
                Gradient::Vertical(a, b) => (GradientDirection::Vertical, a, b),
                Gradient::Diagonal(a, b) => (GradientDirection::Diagonal, a, b),
            };
            draw_gradient(
                direction,
                &[
                    GradientStop::new(0.0, a, 1.0),
                    GradientStop::new(1.0, b, 1.0),
                ],
                size,
            );
        } else if let Some(fill) = stack.background {
            color(fill).setFill();
            path.fill();
        }
        if let Some((ink, width)) = d.border
            && width > 0.0
        {
            color(ink).setStroke();
            path.setLineWidth(2.0 * f64::from(width));
            path.stroke();
        }
    }
}

pub(crate) fn apply_surface(view: &UIView, stack: &Stack) {
    view.setMaskView(None);
    for child in view.subviews() {
        if let Some(paint) = child.downcast_ref::<PaintView>()
            && matches!(*paint.ivars().borrow(), Paint::Surface(_))
        {
            child.removeFromSuperview();
            break;
        }
    }
    if stack.decoration.is_none() {
        view.setBackgroundColor(stack.background.map(color).as_deref());
        round(view, stack.radius.into());
        return;
    }
    view.setBackgroundColor(None);
    round(view, 0.0);
    if let Some(d) = &stack.decoration
        && d.clip
    {
        let mask = PaintView::make(
            Paint::Mask(d.corners.unwrap_or([stack.radius; 4])),
            view.mtm(),
        );
        mask.setFrame(view.bounds());
        view.setMaskView(Some(&mask));
    }
    let surface = PaintView::make(Paint::Surface(stack.clone()), view.mtm());
    if let Some(blur) = stack.decoration.as_ref().and_then(|d| d.backdrop_blur) {
        surface.add_material(blur);
    }
    view.insertSubview_atIndex(&surface, 0);
    let frame = view
        .downcast_ref::<UIScrollView>()
        .map(UIScrollView::frameLayoutGuide);
    let top = frame
        .as_ref()
        .map_or_else(|| view.topAnchor(), |f| f.topAnchor());
    let leading = frame
        .as_ref()
        .map_or_else(|| view.leadingAnchor(), |f| f.leadingAnchor());
    surface
        .topAnchor()
        .constraintEqualToAnchor(&top)
        .setActive(true);
    surface
        .leadingAnchor()
        .constraintEqualToAnchor(&leading)
        .setActive(true);
    surface
        .widthAnchor()
        .constraintEqualToAnchor(&view.widthAnchor())
        .setActive(true);
    surface
        .heightAnchor()
        .constraintEqualToAnchor(&view.heightAnchor())
        .setActive(true);
}

fn outline(size: CGSize, corners: [f32; 4]) -> Retained<UIBezierPath> {
    let CGSize {
        width: w,
        height: h,
    } = size;
    let [a, b, c, d] = corners.map(|r| f64::from(r).min(w.min(h) / 2.0));
    let p = CGPoint::new;
    let path = UIBezierPath::bezierPath();
    path.moveToPoint(p(a, 0.0));
    path.addLineToPoint(p(w - b, 0.0));
    path.addQuadCurveToPoint_controlPoint(p(w, b), p(w, 0.0));
    path.addLineToPoint(p(w, h - c));
    path.addQuadCurveToPoint_controlPoint(p(w - c, h), p(w, h));
    path.addLineToPoint(p(d, h));
    path.addQuadCurveToPoint_controlPoint(p(0.0, h - d), p(0.0, h));
    path.addLineToPoint(p(0.0, a));
    path.addQuadCurveToPoint_controlPoint(p(a, 0.0), CGPoint::ZERO);
    path.closePath();
    path
}

fn draw_gradient(direction: GradientDirection, stops: &[GradientStop], size: CGSize) {
    let end = match direction {
        GradientDirection::Horizontal => CGPoint::new(size.width, 0.0),
        GradientDirection::Vertical => CGPoint::new(0.0, size.height),
        GradientDirection::Diagonal => CGPoint::new(size.width, size.height),
    };
    let mut colors = Vec::with_capacity(stops.len());
    let mut locations = Vec::with_capacity(stops.len());
    for stop in stops {
        // SAFETY: Dynamic colors resolve against the current drawing environment.
        let resolved = unsafe { color(stop.color).CGColor() };
        let alpha = CGColor::alpha(Some(&resolved)) * f64::from(stop.alpha);
        colors.push(
            CGColor::new_copy_with_alpha(Some(&resolved), alpha).unwrap_or_else(|| resolved.into()),
        );
        locations.push(f64::from(stop.position));
    }
    let refs: Vec<_> = colors.iter().map(|c| &**c).collect();
    let colors = CFArray::from_objects(&refs);
    // SAFETY: Each resolved CGColor has one sorted, finite location in the live slice.
    let gradient =
        unsafe { CGGradient::with_colors(None, Some(colors.as_opaque()), locations.as_ptr()) };
    if let Some(gradient) = gradient {
        CGContext::draw_linear_gradient(
            UIGraphicsGetCurrentContext().as_deref(),
            Some(&gradient),
            CGPoint::ZERO,
            end,
            CGGradientDrawingOptions::empty(),
        );
    }
}

fn draw_paths(drawing: &Drawing, size: CGSize) {
    let p = |x: f32, y: f32| CGPoint::new(f64::from(x) * size.width, f64::from(y) * size.height);
    for shape in &drawing.shapes {
        let path = UIBezierPath::bezierPath();
        for &command in shape.path.segments() {
            match command {
                Segment::Move(x, y) => path.moveToPoint(p(x, y)),
                Segment::Line(x, y) => path.addLineToPoint(p(x, y)),
                Segment::Quad(cx, cy, x, y) => {
                    path.addQuadCurveToPoint_controlPoint(p(x, y), p(cx, cy))
                }
                Segment::Close => path.closePath(),
                Segment::Circle(x, y, radius) => {
                    let center = p(x, y);
                    let r = f64::from(radius);
                    let rect = CGRect::new(
                        CGPoint::new(center.x - r, center.y - r),
                        CGSize::new(2.0 * r, 2.0 * r),
                    );
                    path.appendPath(&UIBezierPath::bezierPathWithOvalInRect(rect));
                }
                Segment::Rect(x, y, right, bottom) => {
                    let delta = p(right - x, bottom - y);
                    let rect = CGRect::new(p(x, y), CGSize::new(delta.x, delta.y));
                    path.appendPath(&UIBezierPath::bezierPathWithRect(rect));
                }
            }
        }
        if let Some(fill) = shape.fill {
            color(fill).setFill();
            path.fill();
        }
        if let Some((ink, width)) = shape.stroke {
            color(ink).setStroke();
            path.setLineWidth(width.into());
            if let Some(dash) = shape.dash {
                let lengths = dash.map(f64::from);
                // SAFETY: UIKit copies the two CGFloat lengths during the call.
                unsafe { path.setLineDash_count_phase(lengths.as_ptr(), 2, 0.0) };
            }
            path.stroke();
        }
    }
}

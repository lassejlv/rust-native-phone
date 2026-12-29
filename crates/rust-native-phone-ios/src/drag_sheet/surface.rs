use std::cell::Cell;

use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSObject};
use objc2_quartz_core::CACornerMask;
use objc2_ui_kit::{
    NSLayoutConstraint, UIBezierPath, UIButton, UIColor, UIControl, UIEvent,
    UILayoutConstraintAxis, UIRectCorner, UIResponder, UIScrollView, UIStackView, UIView,
};
use rust_native_phone_core::DragSheetStyle;

use super::geometry::Header;
use crate::{controls::round, style::color};

struct Grip {
    bar: Retained<UIView>,
    header: Cell<Header>,
}

define_class!(
    // SAFETY: UIButton supports subclassing and UIKit performs hit testing on the main thread.
    #[unsafe(super(UIButton, UIControl, UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPSheetHandle"]
    #[ivars = Grip]
    struct Handle;

    impl Handle {
        #[unsafe(method(pointInside:withEvent:))]
        fn contains(&self, point: CGPoint, event: Option<&UIEvent>) -> bool {
            // SAFETY: This calls UIButton's implementation with UIKit's original arguments.
            let inside: bool = unsafe { msg_send![super(self), pointInside: point, withEvent: event] };
            let distance = (point.x - self.bounds().size.width / 2.0).abs();
            inside && self.ivars().header.get().accepts(distance, point.y)
        }
    }
);

pub(super) struct SurfaceState {
    body: Retained<UIStackView>,
    handle: Retained<Handle>,
    spacer: Retained<NSLayoutConstraint>,
}

define_class!(
    // SAFETY: UIView supports subclassing. Its children are laid out on the main thread.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPSheetSurface"]
    #[ivars = SurfaceState]
    pub(super) struct Surface;

    impl Surface {
        #[unsafe(method(layoutSubviews))]
        fn layout(&self) {
            // SAFETY: Calls UIView's implementation of layoutSubviews.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            let state = self.ivars();
            let bounds = self.bounds();
            let grip = state.handle.ivars();
            let header = grip.header.get();
            let width = bounds.size.width;
            state.handle.setFrame(CGRect::new(CGPoint::ZERO, CGSize::new(width, header.hit_height())));
            let size = CGSize::new(header.width.min(width), header.thickness);
            grip.bar.setFrame(CGRect::new(
                CGPoint::new((width - size.width) / 2.0, (header.height - size.height) / 2.0), size,
            ));
            if self.layer().shadowOpacity() > 0.0 {
                let radius = state.body.layer().cornerRadius();
                let outline = UIBezierPath::bezierPathWithRoundedRect_byRoundingCorners_cornerRadii(
                    bounds, UIRectCorner::TopLeft | UIRectCorner::TopRight, CGSize::new(radius, radius),
                );
                self.layer().setShadowPath(Some(&outline.CGPath()));
            }
        }
    }
);

impl Surface {
    pub(super) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let body = UIStackView::new(mtm);
        body.setTranslatesAutoresizingMaskIntoConstraints(false);
        body.setAxis(UILayoutConstraintAxis::Vertical);
        body.layer().setMaskedCorners(
            CACornerMask::LayerMinXMinYCorner | CACornerMask::LayerMaxXMinYCorner,
        );
        let space = UIView::new(mtm);
        body.addArrangedSubview(&space);
        let spacer = space.heightAnchor().constraintEqualToConstant(44.0);
        spacer.setPriority(999.0);
        spacer.setActive(true);
        let bar = UIView::new(mtm);
        bar.setUserInteractionEnabled(false);
        bar.setBackgroundColor(Some(&UIColor::tertiaryLabelColor()));
        let handle = Handle::alloc(mtm).set_ivars(Grip {
            bar,
            header: Cell::new(Header::new(&DragSheetStyle::default())),
        });
        // SAFETY: initWithFrame: is UIButton's designated initializer.
        let handle: Retained<Handle> =
            unsafe { msg_send![super(handle), initWithFrame: CGRect::ZERO] };
        handle.addSubview(&handle.ivars().bar);
        let view = Self::alloc(mtm).set_ivars(SurfaceState {
            body,
            handle,
            spacer,
        });
        // SAFETY: initWithFrame: is UIView's designated initializer.
        let view: Retained<Self> = unsafe { msg_send![super(view), initWithFrame: CGRect::ZERO] };
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        let body = &view.ivars().body;
        view.addSubview(body);
        let constraints = [
            body.topAnchor().constraintEqualToAnchor(&view.topAnchor()),
            body.bottomAnchor()
                .constraintEqualToAnchor(&view.bottomAnchor()),
            body.leadingAnchor()
                .constraintEqualToAnchor(&view.leadingAnchor()),
            body.trailingAnchor()
                .constraintEqualToAnchor(&view.trailingAnchor()),
        ];
        NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&constraints), mtm);
        view.addSubview(&view.ivars().handle);
        view
    }

    pub(super) fn handle(&self) -> &UIButton {
        &self.ivars().handle
    }

    pub(super) fn content(&self, scroll: &UIView) {
        if scroll.superview().is_none() {
            scroll.setClipsToBounds(true);
            self.ivars().body.addArrangedSubview(scroll);
        }
    }

    pub(super) fn scroll_to_top(&self) {
        if let Some(view) = self.ivars().body.arrangedSubviews().lastObject()
            && let Some(scroll) = view.downcast_ref::<UIScrollView>()
        {
            scroll.setContentOffset(CGPoint::new(0.0, -scroll.adjustedContentInset().top));
        }
    }

    pub(super) fn apply(&self, style: &DragSheetStyle) {
        let state = self.ivars();
        let grip = state.handle.ivars();
        let header = Header::new(style);
        grip.header.set(header);
        round(&grip.bar, header.thickness.min(header.width) / 2.0);
        state.spacer.setConstant(header.height);
        state
            .body
            .setBackgroundColor(Some(&color(style.background)));
        round(&state.body, style.top_radius.into());
        let layer = self.layer();
        if let Some(shadow) = style.shadow {
            // SAFETY: The shadow color is resolved on UIKit's main thread.
            let shadow_color = unsafe { color(shadow.color).CGColor() };
            layer.setShadowColor(Some(&shadow_color));
            layer.setShadowOpacity(shadow.opacity);
            layer.setShadowRadius(shadow.radius.into());
            layer.setShadowOffset(CGSize::new(
                shadow.offset[0].into(),
                shadow.offset[1].into(),
            ));
        } else {
            layer.setShadowOpacity(0.0);
        }
        self.setNeedsLayout();
    }
}

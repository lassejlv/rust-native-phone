use std::cell::{Cell, RefCell};

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::NSObjectProtocol,
};
use objc2_foundation::{NSArray, NSObject};
use objc2_ui_kit::{
    NSDirectionalEdgeInsets, NSDirectionalRectEdge, NSLayoutConstraint,
    UIAdaptivePresentationControllerDelegate, UIColor, UIGestureRecognizer,
    UIGestureRecognizerDelegate, UILayoutConstraintAxis, UIPresentationController, UIResponder,
    UIScrollView, UISearchController, UISearchResultsUpdating, UIStackView, UIView,
    UIViewController,
};
use rust_native_phone_core::{NodeId, Slot, Value};

use crate::application::{runtime, send};

mod edge;
pub(crate) use edge::Edge;

/// Space inside the edges of a page that only has plain controls.
const PAGE_PADDING: f64 = 16.0;
/// Space between plain controls on a page.
const PAGE_SPACING: f64 = 12.0;

/// What a page shows behind its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Backdrop {
    /// The app's usual background.
    Page,
    /// Whatever the system puts in a sheet, which is Liquid Glass from iOS 26.
    Sheet,
}

pub(crate) struct PageState {
    id: NodeId,
    backdrop: Backdrop,
    bar_hidden: Cell<bool>,
    stack: Retained<UIStackView>,
    constraints: RefCell<Vec<Retained<NSLayoutConstraint>>>,
}

define_class!(
    // SAFETY: `UIViewController` may be subclassed and `Page` doesn't implement `Drop`.
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPPage"]
    #[ivars = PageState]
    pub(crate) struct Page;

    impl Page {
        #[unsafe(method(viewDidAppear:))]
        fn did_appear(&self, animated: bool) {
            // SAFETY: The signature matches `UIViewController`'s.
            let () = unsafe { msg_send![super(self), viewDidAppear: animated] };
            runtime().backend().flush_focus();
            runtime().backend().animations.resume();
        }
    }

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for Page {}

    // SAFETY: The signature matches UIKit's gesture delegate callback.
    unsafe impl UIGestureRecognizerDelegate for Page {
        #[unsafe(method(gestureRecognizer:shouldReceiveTouch:))]
        fn at_leading_edge(&self, pop: &UIGestureRecognizer, touch: &objc2_ui_kit::UITouch) -> bool {
            pop.view().is_some_and(|view| {
                let x = touch.locationInView(Some(&view)).x;
                let rtl = view.effectiveUserInterfaceLayoutDirection()
                    == objc2_ui_kit::UIUserInterfaceLayoutDirection::RightToLeft;
                let distance = if rtl { view.bounds().size.width - x } else { x };
                distance <= 24.0
            })
        }

        #[unsafe(method(gestureRecognizerShouldBegin:))]
        fn should_begin_pop(&self, _pop: &UIGestureRecognizer) -> bool {
            self.navigationController().is_some_and(|nav| {
                self.bar_hidden()
                    && nav.viewControllers().count() > 1
                    && nav.transitionCoordinator().is_none()
                    && nav.topViewController().as_deref() == Some(self.as_ref())
            })
        }

        #[unsafe(method(gestureRecognizer:shouldBeRequiredToFailByGestureRecognizer:))]
        fn edge_before_map(&self, _pop: &UIGestureRecognizer, other: &UIGestureRecognizer) -> bool {
            other.downcast_ref::<objc2_ui_kit::UIPanGestureRecognizer>().is_some()
                && std::iter::successors(other.view(), |view| view.superview())
                    .any(|view| view.downcast_ref::<crate::map::MapHost>().is_some())
        }
    }

    // SAFETY: The signature matches UIKit's required search updater callback.
    unsafe impl UISearchResultsUpdating for Page {
        #[unsafe(method(updateSearchResultsForSearchController:))]
        fn search_changed(&self, controller: &UISearchController) {
            crate::search::changed(self.ivars().id, controller);
        }
    }

    // SAFETY: The signature matches UIKit's.
    unsafe impl UIAdaptivePresentationControllerDelegate for Page {
        #[unsafe(method(presentationControllerDidDismiss:))]
        fn did_dismiss(&self, _controller: &UIPresentationController) {
            let id = self.ivars().id;
            runtime().backend().sheet_dismissed(id);
            send(id, Slot::Dismiss, Value::None);
        }
    }
);

impl Page {
    pub(crate) fn new(id: NodeId, backdrop: Backdrop, mtm: MainThreadMarker) -> Retained<Self> {
        let stack = UIStackView::new(mtm);
        stack.setAxis(UILayoutConstraintAxis::Vertical);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        stack.setLayoutMarginsRelativeArrangement(true);
        stack.setInsetsLayoutMarginsFromSafeArea(false);
        let this = Self::alloc(mtm).set_ivars(PageState {
            id,
            backdrop,
            bar_hidden: Cell::new(false),
            stack: stack.clone(),
            constraints: RefCell::default(),
        });
        // SAFETY: `init` is an initializer of `UIViewController`.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let view = this.content();
        view.addSubview(&stack);
        this
    }

    pub(crate) fn content(&self) -> Retained<UIView> {
        self.view()
            .expect("a view controller loads its view on demand")
    }

    pub(crate) fn stack(&self) -> &UIStackView {
        &self.ivars().stack
    }

    pub(crate) fn bar_hidden(&self) -> bool {
        self.ivars().bar_hidden.get()
    }

    pub(crate) fn set_bar_hidden(&self, hidden: bool) {
        self.ivars().bar_hidden.set(hidden);
    }

    /// Pin the content to the edges its first and last child call for.
    pub(crate) fn lay_out(&self, children: &[(Edge, Retained<UIView>)]) {
        let stack = self.stack();
        let view = self.content();
        let plain = children.iter().all(|(edge, _)| *edge == Edge::Plain);
        let grouped = children.iter().any(|(edge, _)| *edge == Edge::Groups);
        let is_glass = self.ivars().backdrop == Backdrop::Sheet && objc2::available!(ios = 26.0);
        let background = if is_glass {
            None
        } else if grouped {
            Some(UIColor::systemGroupedBackgroundColor())
        } else {
            Some(UIColor::systemBackgroundColor())
        };
        view.setBackgroundColor(background.as_deref());
        let padding = if plain { PAGE_PADDING } else { 0.0 };
        stack.setSpacing(if plain { PAGE_SPACING } else { 0.0 });
        stack.setDirectionalLayoutMargins(NSDirectionalEdgeInsets {
            top: padding,
            leading: padding,
            bottom: padding,
            trailing: padding,
        });

        let safe = view.safeAreaLayoutGuide();
        let keyboard = view.keyboardLayoutGuide();
        let first = children.first().map_or(Edge::Plain, |child| child.0);
        let last = children.last().map_or(Edge::Plain, |child| child.0);
        keyboard.setUsesBottomSafeArea(last == Edge::Plain);

        let mut constraints = Vec::new();
        if children.iter().all(|(edge, _)| edge.safe_sides()) {
            constraints.push(
                stack
                    .leadingAnchor()
                    .constraintEqualToAnchor(&safe.leadingAnchor()),
            );
            constraints.push(
                stack
                    .trailingAnchor()
                    .constraintEqualToAnchor(&safe.trailingAnchor()),
            );
        } else {
            constraints.push(
                stack
                    .leadingAnchor()
                    .constraintEqualToAnchor(&view.leadingAnchor()),
            );
            constraints.push(
                stack
                    .trailingAnchor()
                    .constraintEqualToAnchor(&view.trailingAnchor()),
            );
        }
        let top = if first == Edge::Plain {
            safe.topAnchor()
        } else {
            view.topAnchor()
        };
        constraints.push(stack.topAnchor().constraintEqualToAnchor(&top));
        match last {
            Edge::Fills => {
                constraints.push(
                    stack
                        .bottomAnchor()
                        .constraintEqualToAnchor(&view.bottomAnchor()),
                );
            }
            Edge::Scrolls | Edge::Groups | Edge::Layers => {
                constraints.push(
                    stack
                        .bottomAnchor()
                        .constraintEqualToAnchor(&keyboard.topAnchor()),
                );
            }
            Edge::Plain => {
                let limit = stack
                    .bottomAnchor()
                    .constraintLessThanOrEqualToAnchor(&keyboard.topAnchor());
                let fill = stack
                    .bottomAnchor()
                    .constraintEqualToAnchor(&keyboard.topAnchor());
                fill.setPriority(crate::backend::FILL_PRIORITY);
                constraints.extend([limit, fill]);
            }
        }

        let old = self.ivars().constraints.replace(constraints.clone());
        NSLayoutConstraint::deactivateConstraints(&NSArray::from_retained_slice(&old), self.mtm());
        NSLayoutConstraint::activateConstraints(
            &NSArray::from_retained_slice(&constraints),
            self.mtm(),
        );

        self.setContentScrollView_forEdge(
            scroll_view(children.first()),
            NSDirectionalRectEdge::Top,
        );
        self.setContentScrollView_forEdge(
            scroll_view(children.last()),
            NSDirectionalRectEdge::Bottom,
        );
    }
}

/// The scroll view that bars should watch, if this child is one.
fn scroll_view(child: Option<&(Edge, Retained<UIView>)>) -> Option<&UIScrollView> {
    child
        .filter(|(edge, _)| matches!(edge, Edge::Scrolls | Edge::Groups))
        .and_then(|(_, view)| view.downcast_ref())
}

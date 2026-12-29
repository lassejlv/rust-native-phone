use std::cell::RefCell;

use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSObject};
use objc2_ui_kit::{
    NSLayoutConstraint, UILayoutConstraintAxis, UILayoutPriorityFittingSizeLevel, UIResponder,
    UIScrollView, UIScrollViewContentInsetAdjustmentBehavior, UIStackView, UIView,
};
use rust_native_phone_core::{Align, Bar, Common, Element, Node, Tree};

use crate::backend::Uikit;

struct Child {
    view: Retained<UIView>,
    common: Common,
    scrolls: bool,
    sheet: bool,
}

#[derive(Default)]
pub(crate) struct LayersState {
    children: RefCell<Vec<Child>>,
    constraints: RefCell<Vec<Retained<NSLayoutConstraint>>>,
}

define_class!(
    // SAFETY: UIView supports subclassing and all its state stays on the main thread.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPLayers"]
    #[ivars = LayersState]
    pub(crate) struct LayersView;

    impl LayersView {
        #[unsafe(method(layoutSubviews))]
        fn layout(&self) {
            // SAFETY: Calls UIView's implementation of this method.
            let () = unsafe { msg_send![super(self), layoutSubviews] };
            self.inset_scrolls();
        }
    }
);

impl LayersView {
    pub(crate) fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(LayersState::default());
        // SAFETY: initWithFrame: is UIView's designated initializer.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: CGRect::ZERO] };
        this.setTranslatesAutoresizingMaskIntoConstraints(false);
        this.setClipsToBounds(true);
        this
    }

    pub(crate) fn show(&self, backend: &Uikit, node: &Node, tree: &Tree) {
        let children: Vec<_> = node
            .children
            .iter()
            .filter_map(|id| {
                let node = tree.get(*id)?;
                if matches!(node.element, Element::Sheet(_) | Element::Action(_)) {
                    return None;
                }
                Some(Child {
                    view: backend.get(*id)?.view()?,
                    common: node.common.clone(),
                    sheet: matches!(node.element, Element::DragSheet(_)),
                    scrolls: matches!(node.element, Element::Scroll(_) | Element::List(_)),
                })
            })
            .collect();
        let old = self.ivars().constraints.take();
        NSLayoutConstraint::deactivateConstraints(&NSArray::from_retained_slice(&old), self.mtm());
        for old in self.ivars().children.take() {
            if !children.iter().any(|child| child.view == old.view) {
                old.view.removeFromSuperview();
            }
        }
        for child in &children {
            child
                .view
                .setTranslatesAutoresizingMaskIntoConstraints(false);
            self.addSubview(&child.view);
            if child.scrolls
                && let Some(scroll) = child.view.downcast_ref::<UIScrollView>()
            {
                scroll.setContentInsetAdjustmentBehavior(
                    UIScrollViewContentInsetAdjustmentBehavior::Never,
                );
                scroll.setAutomaticallyAdjustsScrollIndicatorInsets(false);
            }
        }
        let mut constraints = Vec::new();
        for child in &children {
            self.place(child, &children, &mut constraints);
        }
        self.ivars().children.replace(children);
        NSLayoutConstraint::activateConstraints(
            &NSArray::from_retained_slice(&constraints),
            self.mtm(),
        );
        self.ivars().constraints.replace(constraints);
        self.setNeedsLayout();
    }

    fn place(
        &self,
        child: &Child,
        children: &[Child],
        constraints: &mut Vec<Retained<NSLayoutConstraint>>,
    ) {
        let layer = child.common.layer;
        let view = &child.view;
        let safe = self.safeAreaLayoutGuide();
        let (leading, trailing, center_x, top, bottom, center_y) = if layer.ignore_safe_area {
            (
                self.leadingAnchor(),
                self.trailingAnchor(),
                self.centerXAnchor(),
                self.topAnchor(),
                self.bottomAnchor(),
                self.centerYAnchor(),
            )
        } else {
            (
                safe.leadingAnchor(),
                safe.trailingAnchor(),
                safe.centerXAnchor(),
                safe.topAnchor(),
                safe.bottomAnchor(),
                safe.centerYAnchor(),
            )
        };
        if layer.horizontal == Align::Fill && child.common.width.is_none() {
            constraints.extend([
                view.leadingAnchor().constraintEqualToAnchor(&leading),
                view.trailingAnchor().constraintEqualToAnchor(&trailing),
            ]);
        } else {
            constraints.push(match layer.horizontal {
                Align::Start => view.leadingAnchor().constraintEqualToAnchor(&leading),
                Align::End => view.trailingAnchor().constraintEqualToAnchor(&trailing),
                _ => view.centerXAnchor().constraintEqualToAnchor(&center_x),
            });
            if child.common.width.is_none() {
                if let Some(row) = view.downcast_ref::<UIStackView>()
                    && row.axis() == UILayoutConstraintAxis::Horizontal
                {
                    let fit = row.widthAnchor().constraintEqualToConstant(0.0);
                    fit.setPriority(UILayoutPriorityFittingSizeLevel);
                    constraints.push(fit);
                }
                constraints.extend([
                    view.leadingAnchor()
                        .constraintGreaterThanOrEqualToAnchor(&leading),
                    view.trailingAnchor()
                        .constraintLessThanOrEqualToAnchor(&trailing),
                ]);
            }
        }
        if child.sheet {
            let bar = |edge| children.iter().find(|c| c.common.layer.bar == Some(edge));
            let start = bar(Bar::Top).map_or(top, |bar| bar.view.bottomAnchor());
            let end = bar(Bar::Bottom).map_or(bottom, |bar| bar.view.topAnchor());
            constraints.extend([
                view.topAnchor()
                    .constraintGreaterThanOrEqualToAnchor(&start),
                view.bottomAnchor().constraintEqualToAnchor(&end),
            ]);
        } else if child.common.above_sheet
            && layer.bar.is_none()
            && (layer.vertical == Align::End
                || (layer.vertical == Align::Fill && child.common.height.is_none()))
            && let Some(sheet) = children.iter().find(|other| other.sheet)
        {
            let edge = view
                .bottomAnchor()
                .constraintEqualToAnchor(&sheet.view.topAnchor());
            edge.setPriority(699.0);
            constraints.push(edge);
            if layer.vertical == Align::Fill {
                constraints.extend([
                    view.topAnchor().constraintEqualToAnchor(&top),
                    view.heightAnchor()
                        .constraintGreaterThanOrEqualToConstant(0.0),
                ]);
            }
        } else if layer.vertical == Align::Fill && child.common.height.is_none() {
            constraints.extend([
                view.topAnchor().constraintEqualToAnchor(&top),
                view.bottomAnchor().constraintEqualToAnchor(&bottom),
            ]);
        } else {
            constraints.push(match layer.vertical {
                Align::Start => view.topAnchor().constraintEqualToAnchor(&top),
                Align::End => view.bottomAnchor().constraintEqualToAnchor(&bottom),
                _ => view.centerYAnchor().constraintEqualToAnchor(&center_y),
            });
            if child.common.height.is_none() {
                constraints.extend([
                    view.topAnchor().constraintGreaterThanOrEqualToAnchor(&top),
                    view.bottomAnchor()
                        .constraintLessThanOrEqualToAnchor(&bottom),
                ]);
            }
        }
    }

    fn inset_scrolls(&self) {
        let children = self.ivars().children.borrow();
        for child in children.iter().filter(|c| c.scrolls) {
            let Some(scroll) = child.view.downcast_ref::<UIScrollView>() else {
                continue;
            };
            let frame = scroll.frame();
            let old = scroll.contentInset();
            let mut inset = old;
            inset.top = 0.0;
            inset.bottom = 0.0;
            for other in children.iter() {
                let bar = other.view.frame();
                if other.common.layer.bar == Some(Bar::Top) {
                    inset.top = inset
                        .top
                        .max(bar.origin.y + bar.size.height - frame.origin.y);
                } else if other.sheet || other.common.layer.bar == Some(Bar::Bottom) {
                    inset.bottom = inset
                        .bottom
                        .max(frame.origin.y + frame.size.height - bar.origin.y);
                }
            }
            if inset != old {
                let mut offset = scroll.contentOffset();
                scroll.setContentInset(inset);
                scroll.setVerticalScrollIndicatorInsets(inset);
                if old.top != inset.top && offset.y <= -old.top && !scroll.isDragging() {
                    offset.y = -inset.top;
                    scroll.setContentOffset(offset);
                }
            }
        }
    }
}

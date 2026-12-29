use dispatch2::DispatchQueue;
use objc2::{MainThreadOnly, rc::Retained};
use objc2_ui_kit::{
    UIAccessibilityIsReduceMotionEnabled, UIScrollView, UIScrollViewKeyboardDismissMode,
    UIStackView, UIStackViewDistribution, UIView,
};
use rust_native_phone_core::{Grid, NodeId};

use crate::{application::runtime, backend::Mounted};

pub(crate) fn keyboard(scroll: &UIScrollView, on_drag: bool) {
    scroll.setKeyboardDismissMode(if on_drag {
        UIScrollViewKeyboardDismissMode::OnDrag
    } else {
        UIScrollViewKeyboardDismissMode::Interactive
    });
}

pub(crate) fn reveal(container: NodeId, child: NodeId) {
    DispatchQueue::main().exec_async(move || {
        let runtime = runtime();
        let backend = runtime.backend();
        let Some(mounted) = backend.get(container) else {
            return;
        };
        let animated = !UIAccessibilityIsReduceMotionEnabled();
        if let Some(window) = mounted.view().and_then(|view| view.window()) {
            window.layoutIfNeeded();
        }
        match &*mounted {
            Mounted::List(list) => list.reveal(child, animated),
            Mounted::Scroll { scroll, .. } => {
                if let Some(view) = backend.get(child).and_then(|mounted| mounted.view())
                    && view.isDescendantOfView(scroll)
                {
                    let rect = view.convertRect_toView(view.bounds(), Some(scroll));
                    scroll.scrollRectToVisible_animated(rect, animated);
                }
            }
            _ => {}
        }
    });
}

pub(crate) fn grid(stack: &UIStackView, grid: Grid, views: &[Retained<UIView>]) {
    for old in stack.arrangedSubviews() {
        old.removeFromSuperview();
    }
    stack.setSpacing(grid.spacing.into());
    let columns = usize::from(grid.columns);
    for cells in views.chunks(columns) {
        let row = UIStackView::new(stack.mtm());
        row.setDistribution(UIStackViewDistribution::FillEqually);
        row.setSpacing(grid.spacing.into());
        for cell in cells {
            row.addArrangedSubview(cell);
        }
        for _ in cells.len()..columns {
            row.addArrangedSubview(&UIView::new(stack.mtm()));
        }
        stack.addArrangedSubview(&row);
    }
}

use std::cell::RefCell;

use objc2::{rc::Weak, runtime::ProtocolObject};
use objc2_ui_kit::{UIGestureRecognizerDelegate, UINavigationController, UIViewController};

use crate::page::Page;

mod stack;
pub(crate) use stack::Stack;

type GestureDelegate = ProtocolObject<dyn UIGestureRecognizerDelegate>;

#[derive(Default)]
pub(crate) struct NavigationBar {
    original: RefCell<Option<Weak<GestureDelegate>>>,
}

impl NavigationBar {
    pub(crate) fn will_show(
        controller: &UINavigationController,
        shown: &UIViewController,
        animated: bool,
    ) {
        let hidden = shown.downcast_ref::<Page>().is_some_and(Page::bar_hidden);
        if controller.isNavigationBarHidden() != hidden {
            controller.setNavigationBarHidden_animated(hidden, animated);
        }
    }

    pub(crate) fn sync(&self, controller: &UINavigationController) {
        let Some(shown) = controller.topViewController() else {
            return;
        };
        Self::will_show(controller, &shown, false);
        let content_pop = if objc2::available!(ios = 26.0) {
            controller.interactiveContentPopGestureRecognizer()
        } else {
            None
        };
        let Some(pop) = content_pop.or_else(|| controller.interactivePopGestureRecognizer()) else {
            return;
        };
        if let Some(page) = shown.downcast_ref::<Page>()
            && controller.viewControllers().count() > 1
            && (page.bar_hidden()
                || pop.delegate().as_deref() == Some(ProtocolObject::from_ref(page)))
        {
            self.original.borrow_mut().get_or_insert_with(|| {
                pop.delegate()
                    .as_ref()
                    .map(Weak::from_retained)
                    .unwrap_or_default()
            });
            pop.setDelegate(Some(ProtocolObject::from_ref(page)));
            pop.setEnabled(true);
        } else if let Some(original) = self.original.take() {
            pop.setDelegate(original.load().as_deref());
        }
    }
}

use std::ptr::{self, NonNull};

use block2::RcBlock;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSObject, NSString};
use objc2_ui_kit::{
    UIAction, UIContextMenuConfiguration, UIContextMenuInteraction,
    UIContextMenuInteractionDelegate, UIMenu, UIMenuElement, UIView,
};
use rust_native_phone_core::{Element, NodeId, Slot, Value};

use crate::application::{runtime, send};

pub(crate) fn menu(id: NodeId, titles: &[String], mtm: MainThreadMarker) -> Retained<UIMenu> {
    let actions: Vec<Retained<UIMenuElement>> = titles
        .iter()
        .map(|title| {
            let label = NSString::from_str(title);
            let title = title.clone();
            let chosen = RcBlock::new(move |_: NonNull<UIAction>| {
                send(id, Slot::Menu, Value::Text(title.clone()));
            });
            // SAFETY: UIKit copies the block, which owns its command title.
            let action = unsafe {
                UIAction::actionWithTitle_image_identifier_handler(
                    &label,
                    None,
                    None,
                    RcBlock::as_ptr(&chosen),
                    mtm,
                )
            };
            Retained::into_super(action)
        })
        .collect();
    UIMenu::menuWithChildren(&NSArray::from_retained_slice(&actions), mtm)
}

pub(crate) struct ContextMenu {
    interaction: Retained<UIContextMenuInteraction>,
    _source: Retained<MenuSource>,
}

impl ContextMenu {
    pub(crate) fn attach(id: NodeId, view: &UIView) -> Self {
        let source = MenuSource::alloc(view.mtm()).set_ivars(id);
        // SAFETY: `init` is the designated initializer of `NSObject`.
        let source: Retained<MenuSource> = unsafe { msg_send![super(source), init] };
        let interaction = UIContextMenuInteraction::initWithDelegate(
            UIContextMenuInteraction::alloc(view.mtm()),
            ProtocolObject::from_ref(&*source),
        );
        view.addInteraction(ProtocolObject::from_ref(&*interaction));
        Self {
            interaction,
            _source: source,
        }
    }

    pub(crate) fn detach(&self, view: &UIView) {
        view.removeInteraction(ProtocolObject::from_ref(&*self.interaction));
    }
}

define_class!(
    // SAFETY: NSObject allows subclassing and the delegate lives on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RNPMenuSource"]
    #[ivars = NodeId]
    struct MenuSource;

    // SAFETY: NSObjectProtocol has no additional requirements.
    unsafe impl NSObjectProtocol for MenuSource {}

    // SAFETY: The selector and signature match UIKit's delegate protocol.
    unsafe impl UIContextMenuInteractionDelegate for MenuSource {
        #[unsafe(method_id(contextMenuInteraction:configurationForMenuAtLocation:))]
        fn configuration(
            &self,
            _: &UIContextMenuInteraction,
            _: CGPoint,
        ) -> Option<Retained<UIContextMenuConfiguration>> {
            self.current_menu()
        }
    }
);

impl MenuSource {
    fn current_menu(&self) -> Option<Retained<UIContextMenuConfiguration>> {
        let id = *self.ivars();
        let runtime = runtime();
        let tree = runtime.renderer().tree();
        let titles = match &tree.get(id)?.element {
            Element::ListRow(row) => &row.menu,
            Element::Row(stack)
            | Element::Column(stack)
            | Element::Scroll(stack)
            | Element::HorizontalScroll(stack) => &stack.menu,
            _ => return None,
        };
        let actions = menu(id, titles, self.mtm());
        let provider = RcBlock::new(move |_: NonNull<NSArray<UIMenuElement>>| {
            Retained::autorelease_ptr(actions.clone())
        });
        // SAFETY: UIKit copies the provider; it returns an autoreleased menu and needs no preview.
        Some(unsafe {
            UIContextMenuConfiguration::configurationWithIdentifier_previewProvider_actionProvider(
                None,
                ptr::null_mut(),
                RcBlock::as_ptr(&provider),
                self.mtm(),
            )
        })
    }
}

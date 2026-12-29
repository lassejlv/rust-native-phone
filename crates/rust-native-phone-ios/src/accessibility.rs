use std::{cell::RefCell, collections::HashMap, ptr::NonNull};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{MainThreadMarker, MainThreadOnly, Message, rc::Retained, runtime::Bool};
use objc2_foundation::{NSArray, NSString};
use objc2_ui_kit::{
    NSObjectUIAccessibility, NSObjectUIAccessibilityAction, NSObjectUIAccessibilityContainer,
    UIAccessibilityAnnouncementNotification, UIAccessibilityContainerType,
    UIAccessibilityCustomAction, UIAccessibilityLayoutChangedNotification,
    UIAccessibilityPostNotification, UIAccessibilityTraitButton, UIAccessibilityTraitHeader,
    UIAccessibilityTraitImage, UIAccessibilityTraitNotEnabled, UIAccessibilityTraitSelected,
    UIView,
};
use rust_native_phone_core::{AccessibilityGroup, Element, Node, NodeId, Slot, Value};

use crate::{
    application::{runtime, send},
    backend::Mounted,
    controls::Control,
};

fn target(mounted: &Mounted) -> Option<Retained<UIView>> {
    let view: &UIView = match mounted {
        Mounted::Row(row) => row.cell(),
        Mounted::DragSheet(panel) => panel.handle(),
        Mounted::Control(Control::Toggle { switch, .. }) => switch,
        Mounted::Control(Control::DatePicker { picker, .. }) => picker,
        Mounted::Control(Control::Picker { segments, menu, .. }) => {
            if segments.isHidden() {
                menu
            } else {
                segments
            }
        }
        Mounted::Control(Control::Progress { bar, spinner, .. }) => {
            if bar.isHidden() {
                spinner
            } else {
                bar
            }
        }
        _ => return mounted.view(),
    };
    Some(view.retain())
}

#[derive(Default)]
pub(crate) struct Overrides(RefCell<HashMap<NodeId, Applied>>);

struct Applied {
    view: Retained<UIView>,
    label: bool,
    hint: bool,
    value: bool,
    traits: u64,
    element: Option<bool>,
    hidden: Option<Retained<UIView>>,
    container: bool,
    actions: Option<Option<Retained<NSArray<UIAccessibilityCustomAction>>>>,
}

impl Overrides {
    pub(crate) fn reset(&self, id: NodeId) {
        let Some(previous) = self.0.borrow_mut().remove(&id) else {
            return;
        };
        let view = previous.view;
        let mtm = view.mtm();
        if previous.label {
            view.setAccessibilityLabel(None, mtm);
        }
        if previous.hint {
            view.setAccessibilityHint(None, mtm);
        }
        if previous.value {
            view.setAccessibilityValue(None, mtm);
        }
        if previous.traits != 0 {
            view.setAccessibilityTraits(view.accessibilityTraits(mtm) & !previous.traits, mtm);
        }
        if let Some(element) = previous.element {
            view.setIsAccessibilityElement(element, mtm);
        }
        if let Some(root) = previous.hidden {
            root.setAccessibilityElementsHidden(false, mtm);
        }
        if previous.container {
            view.setShouldGroupAccessibilityChildren(false, mtm);
            view.setAccessibilityContainerType(UIAccessibilityContainerType::None, mtm);
        }
        if let Some(actions) = previous.actions {
            view.setAccessibilityCustomActions(actions.as_deref(), mtm);
        }
    }

    pub(crate) fn apply(&self, id: NodeId, node: &Node, mounted: &Mounted) {
        let label = node.common.accessibility.as_deref();
        if label.is_none() && node.common.semantics.is_none() {
            return;
        }
        let Some(view) = target(mounted) else { return };
        let mtm = view.mtm();
        let defaults = Default::default();
        let s = node.common.semantics.as_deref().unwrap_or(&defaults);
        if let Some(label) = label {
            view.setAccessibilityLabel(Some(&NSString::from_str(label)), mtm);
        }
        if let Some(hint) = &s.hint {
            view.setAccessibilityHint(Some(&NSString::from_str(hint)), mtm);
        }
        if let Some(value) = &s.value {
            view.setAccessibilityValue(Some(&NSString::from_str(value)), mtm);
        }
        let container = s.group == Some(AccessibilityGroup::Container);
        if container {
            view.setShouldGroupAccessibilityChildren(true, mtm);
            view.setAccessibilityContainerType(UIAccessibilityContainerType::SemanticGroup, mtm);
        }
        let hidden = s
            .hidden
            .then(|| mounted.view().unwrap_or_else(|| view.clone()))
            .filter(|root| !root.accessibilityElementsHidden(mtm));
        if let Some(root) = &hidden {
            root.setAccessibilityElementsHidden(true, mtm);
        }
        let image = match node.element {
            Element::Icon(_) | Element::Image(_) | Element::Drawing(_) => true,
            #[cfg(feature = "media")]
            Element::Media(_) => true,
            _ => false,
        };
        let button = matches!(&node.element,
            Element::Column(stack) | Element::Row(stack) | Element::Scroll(stack)
            | Element::HorizontalScroll(stack) if stack.tappable && !container);
        let element = if s.hidden || container {
            Some(false)
        } else if s.group == Some(AccessibilityGroup::Combined)
            || (image || button) && label.is_some()
        {
            Some(true)
        } else {
            None
        };
        let element = element.map(|enabled| {
            let old = view.isAccessibilityElement(mtm);
            view.setIsAccessibilityElement(enabled, mtm);
            old
        });
        let existing = view.accessibilityTraits(mtm);
        // SAFETY: The trait constants are initialized by UIKit before launch.
        let traits = unsafe {
            [
                (button, UIAccessibilityTraitButton),
                (image, UIAccessibilityTraitImage),
                (s.header, UIAccessibilityTraitHeader),
                (s.selected, UIAccessibilityTraitSelected),
                (s.disabled, UIAccessibilityTraitNotEnabled),
            ]
        }
        .into_iter()
        .filter(|(active, _)| *active)
        .fold(0, |mask, (_, bit)| mask | bit)
            & !existing;
        if traits != 0 {
            view.setAccessibilityTraits(existing | traits, mtm);
        }
        let actions = (!s.actions.is_empty()).then(|| {
            let original = view.accessibilityCustomActions(mtm);
            let mut all = original
                .as_ref()
                .map_or_else(Vec::new, |list| list.to_vec());
            all.extend(s.actions.iter().map(|title| action(id, title, mtm)));
            view.setAccessibilityCustomActions(Some(&NSArray::from_retained_slice(&all)), mtm);
            original
        });
        self.0.borrow_mut().insert(
            id,
            Applied {
                view,
                label: label.is_some(),
                hint: s.hint.is_some(),
                value: s.value.is_some(),
                traits,
                element,
                hidden,
                container,
                actions,
            },
        );
    }
}

fn action(id: NodeId, title: &str, mtm: MainThreadMarker) -> Retained<UIAccessibilityCustomAction> {
    let name = NSString::from_str(title);
    let title = title.to_owned();
    let handler = RcBlock::new(move |_: NonNull<UIAccessibilityCustomAction>| {
        send(id, Slot::AccessibilityAction, Value::Text(title.clone()));
        Bool::YES
    });
    // SAFETY: UIKit copies the block with the action's signature; it owns its captures.
    unsafe {
        UIAccessibilityCustomAction::initWithName_actionHandler(
            UIAccessibilityCustomAction::alloc(mtm),
            &name,
            RcBlock::as_ptr(&handler),
        )
    }
}

pub(crate) fn focus(id: NodeId) {
    DispatchQueue::main().exec_async(move || {
        let Some(mounted) = runtime().backend().get(id) else {
            return;
        };
        let Some(view) = target(&mounted) else { return };
        if view.window().is_some() && !view.isHidden() && view.isAccessibilityElement(view.mtm()) {
            // SAFETY: Layout changes take a visible accessibility element on the main thread.
            unsafe {
                UIAccessibilityPostNotification(
                    UIAccessibilityLayoutChangedNotification,
                    Some(&view),
                )
            };
        }
    });
}

pub(crate) fn announce(text: &str) {
    let text = NSString::from_str(text);
    // SAFETY: Announcement notifications take an NSString on the main thread.
    unsafe {
        UIAccessibilityPostNotification(UIAccessibilityAnnouncementNotification, Some(&text))
    };
}

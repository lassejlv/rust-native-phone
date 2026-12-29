use std::fmt::Write;

use crate::{Element, Tree};

pub(crate) fn inspect(tree: &Tree) -> String {
    let mut output = String::new();
    let mut pending = vec![(Tree::ROOT, 0_usize)];
    let mut shown = 0;
    while let Some((id, depth)) = pending.pop() {
        if shown == 200 {
            output.push_str("… remaining views omitted\n");
            break;
        }
        let Some(node) = tree.get(id) else { continue };
        shown += 1;
        let indent = 2 * depth.min(32);
        let _ = write!(output, "{:indent$}#{id} {}", "", kind(&node.element));
        if !node.key.is_empty() {
            output.push_str(" keyed");
        }
        match &node.element {
            Element::TextField(field) if field.secure => output.push_str(" secure"),
            Element::Button(button) if !button.enabled => output.push_str(" disabled"),
            Element::Row(stack)
            | Element::Column(stack)
            | Element::HorizontalScroll(stack)
            | Element::Scroll(stack) => {
                let _ = write!(output, " spacing={} align={:?}", stack.spacing, stack.align);
            }
            _ => {}
        }
        for (property, value) in [
            ("width", node.common.width),
            ("height", node.common.height),
            ("opacity", node.common.opacity),
        ] {
            if let Some(value) = value {
                let _ = write!(output, " {property}={value}");
            }
        }
        if !node.children.is_empty() {
            let _ = write!(output, " children={}", node.children.len());
        }
        output.push('\n');
        pending.extend(
            node.children
                .iter()
                .take(201 - shown)
                .rev()
                .map(|id| (*id, depth + 1)),
        );
    }
    output
}

fn kind(element: &Element) -> &'static str {
    match element {
        Element::Root(_) => "Root",
        Element::Column(_) => "Column",
        Element::Row(_) => "Row",
        Element::Scroll(_) => "Scroll",
        Element::Layers(_) => "Layers",
        Element::DragSheet(_) => "DragSheet",
        Element::HorizontalScroll(_) => "HorizontalScroll",
        Element::Grid(_) => "Grid",
        Element::Spacer(_) => "Spacer",
        Element::Divider(_) => "Divider",
        Element::Label(_) => "Label",
        Element::RichLabel(_) => "RichLabel",
        Element::Drawing(_) => "Drawing",
        Element::Icon(_) => "Icon",
        Element::Image(_) => "Image",
        #[cfg(feature = "media")]
        Element::Media(_) => "Media",
        Element::Map(_) => "Map",
        Element::Button(_) => "Button",
        #[cfg(not(target_os = "android"))]
        Element::AppleSignInButton(_) => "AppleSignInButton",
        Element::TextField(_) => "TextField",
        Element::TextArea(_) => "TextArea",
        Element::Toggle(_) => "Toggle",
        Element::Slider(_) => "Slider",
        Element::Picker(_) => "Picker",
        Element::DatePicker(_) => "DatePicker",
        Element::TimePicker(_) => "TimePicker",
        Element::Progress(_) => "Progress",
        Element::List(_) => "List",
        Element::Section(_) => "Section",
        Element::ListRow(_) => "ListRow",
        Element::Navigation(_) => "Navigation",
        Element::Split => "Split",
        Element::Screen(_) => "Screen",
        Element::Action(_) => "Action",
        Element::Tabs(_) => "Tabs",
        Element::Tab(_) => "Tab",
        Element::Sheet(_) => "Sheet",
        Element::Native(_) => "Native",
    }
}

use super::{Draft, Element, Handle, Row, Slot, Stack, Value};
use crate::{NodeId, Tree};

/// How a screen reader traverses a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(rename_all = "snake_case")
)]
pub enum AccessibilityGroup {
    /// Read the group's label instead of its static contents.
    Combined,
    /// Keep controls and their actions reachable within the group.
    Container,
}

/// Screen reader overrides in addition to the element's accessibility label.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Accessibility {
    /// What activating the element does.
    pub hint: Option<String>,
    /// The current value, separate from the name.
    pub value: Option<String>,
    /// A heading for screen reader navigation.
    pub header: bool,
    /// Part of the current selection.
    pub selected: bool,
    /// Reported as unavailable, independent of touch handling.
    pub disabled: bool,
    /// Excluded from the accessibility tree, including its contents.
    pub hidden: bool,
    /// How to navigate the children.
    pub group: Option<AccessibilityGroup>,
    /// Named actions in addition to the default activation.
    pub actions: Vec<String>,
}

impl<M: 'static, E> Handle<'_, M, E> {
    fn semantics(self, change: impl FnOnce(&mut Accessibility)) -> Self {
        change(
            self.view.drafts[self.index]
                .common
                .semantics
                .get_or_insert_default(),
        );
        self
    }

    /// Explain what happens on activation, without repeating the name.
    pub fn accessibility_hint(self, hint: impl Into<String>) -> Self {
        self.semantics(|s| s.hint = Some(hint.into()))
    }

    /// Describe the current value independently of the label.
    pub fn accessibility_value(self, value: impl Into<String>) -> Self {
        self.semantics(|s| s.value = Some(value.into()))
    }

    /// Make this a heading for screen reader navigation.
    pub fn accessibility_header(self, header: bool) -> Self {
        self.semantics(|s| s.header = header)
    }

    /// Report selection without changing the view's appearance.
    pub fn accessibility_selected(self, selected: bool) -> Self {
        self.semantics(|s| s.selected = selected)
    }

    /// Report unavailability and suppress custom actions. Use `enabled(false)` or
    /// omit the tap handler to also prevent ordinary activation.
    pub fn accessibility_disabled(self, disabled: bool) -> Self {
        self.semantics(|s| s.disabled = disabled)
    }

    /// Hide decorative content and its descendants from screen readers, not from sight.
    pub fn accessibility_hidden(self, hidden: bool) -> Self {
        self.semantics(|s| s.hidden = hidden)
    }

    /// Offer additional actions by distinct title. Existing tap and swipe handlers remain.
    pub fn accessibility_actions<T: Into<String>>(
        self,
        items: impl IntoIterator<Item = (T, M)>,
    ) -> Self {
        let mut actions = Vec::new();
        for (title, message) in items {
            let title = title.into();
            if !title.trim().is_empty() && !actions.iter().any(|(t, _)| *t == title) {
                actions.push((title, message));
            }
        }
        self.semantics(|s| s.actions = actions.iter().map(|(title, _)| title.clone()).collect())
            .handle(Slot::AccessibilityAction, move |value| {
                let Value::Text(chosen) = value else {
                    return None;
                };
                actions
                    .into_iter()
                    .find(|(t, _)| *t == chosen)
                    .map(|(_, m)| m)
            })
    }

    fn group_contents(self, label: String) -> Self {
        let draft = &self.view.drafts[self.index];
        let combine = !label.trim().is_empty()
            && !matches!(
                draft.element,
                Element::Scroll(_) | Element::HorizontalScroll(_)
            )
            && draft
                .children
                .iter()
                .all(|&child| decorative(&self.view.drafts, child));
        let group = if combine {
            let (parents, descendants) = self.view.drafts.split_at_mut(self.index + 1);
            for &child in &parents[self.index].children {
                let child = &mut descendants[child as usize - self.index - 1];
                child.common.semantics.get_or_insert_default().hidden = true;
            }
            AccessibilityGroup::Combined
        } else {
            AccessibilityGroup::Container
        };
        self.accessibility(label)
            .semantics(|s| s.group = Some(group))
    }
}

impl Draft {
    pub(crate) fn resolve_actions(&mut self) {
        let Some(s) = &mut self.common.semantics else {
            return;
        };
        if s.actions.is_empty() {
            return;
        }
        let enabled = match &self.element {
            Element::Button(b) => b.enabled && (!b.menu_on_press || !b.menu.is_empty()),
            Element::TextField(f) => f.enabled,
            Element::Toggle(t) => t.enabled,
            _ => true,
        };
        if !enabled || s.disabled || s.hidden || s.group == Some(AccessibilityGroup::Container) {
            s.actions.clear();
            return;
        }
        if let Element::ListRow(row) = &self.element {
            s.actions
                .retain(|title| !row.swipes.iter().any(|a| a.title == *title));
        }
    }
}

fn decorative(drafts: &[Draft], index: u32) -> bool {
    let draft = &drafts[index as usize];
    if let Some(s) = &draft.common.semantics {
        if s.hidden {
            return true;
        }
        if !s.actions.is_empty() || s.header || s.group.is_some() {
            return false;
        }
    }
    match &draft.element {
        Element::Label(_)
        | Element::Image(_)
        | Element::Drawing(_)
        | Element::Icon(_)
        | Element::Divider(_)
        | Element::Spacer(_) => true,
        Element::RichLabel(label) => label.spans.iter().all(|span| span.link.is_none()),
        Element::Row(stack) | Element::Column(stack) => {
            !stack.tappable
                && !stack.holdable
                && stack.menu.is_empty()
                && draft
                    .children
                    .iter()
                    .all(|&child| decorative(drafts, child))
        }
        _ => false,
    }
}

impl<M: 'static> Handle<'_, M, Stack> {
    /// Read static contents as one labeled element. Interactive children stay separate.
    pub fn accessibility_group(self, label: impl Into<String>) -> Self {
        self.group_contents(label.into())
    }
}

impl<M: 'static> Handle<'_, M, Row> {
    /// Group a list row without swallowing controls inside it.
    pub fn accessibility_group(self, label: impl Into<String>) -> Self {
        self.group_contents(label.into())
    }
}

impl Tree {
    pub(crate) fn accessibility_target(&self, id: NodeId) -> bool {
        self.get(id).is_some_and(|node| {
            !node
                .common
                .semantics
                .as_ref()
                .is_some_and(|s| s.hidden || s.group == Some(AccessibilityGroup::Container))
        }) && !self
            .ancestors(id)
            .any(|(_, node)| node.common.semantics.as_ref().is_some_and(|s| s.hidden))
    }

    pub(crate) fn accepts_action(&self, id: NodeId, title: &str) -> bool {
        self.get(id).is_some_and(|node| {
            node.common
                .semantics
                .as_ref()
                .is_some_and(|s| s.actions.iter().any(|t| t == title))
        }) && self.accessibility_target(id)
    }
}

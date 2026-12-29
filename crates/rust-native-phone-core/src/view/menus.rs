use super::{Button, Handle, Props, Row, Screen, Slot, Stack, Value, View};

/// A controlled search field in a screen's navigation bar.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Search {
    /// Hint shown before typing.
    pub placeholder: String,
    /// Search term from the app's state.
    pub text: String,
}

impl<M: 'static> Handle<'_, M, Screen> {
    /// Put a native search field in the navigation bar. Edits include clearing the field.
    pub fn search(
        self,
        placeholder: impl Into<String>,
        text: impl Into<String>,
        change: impl FnOnce(String) -> M + 'static,
    ) -> Self {
        self.set(|screen| {
            screen.search = Some(Search {
                placeholder: placeholder.into(),
                text: text.into(),
            });
        })
        .map_text(change)
    }
}

impl<M: 'static> View<M> {
    /// Open a native menu on tap. Give each command a distinct title.
    pub fn menu_button<T: Into<String>>(
        &mut self,
        title: impl Into<String>,
        items: impl IntoIterator<Item = (T, M)>,
    ) -> Handle<'_, M, Button> {
        self.button_view(title.into())
            .context_menu(items)
            .set(|button| button.menu_on_press = true)
    }
}

impl<M: 'static, E: Props> Handle<'_, M, E> {
    fn menu<T: Into<String>>(
        self,
        items: impl IntoIterator<Item = (T, M)>,
        attach: impl FnOnce(&mut E, Vec<String>),
    ) -> Self {
        let items: Vec<(String, M)> = items
            .into_iter()
            .map(|(title, msg)| (title.into(), msg))
            .collect();
        let titles = items.iter().map(|(title, _)| title.clone()).collect();
        self.set(|element| attach(element, titles))
            .handle(Slot::Menu, move |value| {
                let Value::Text(chosen) = value else {
                    return None;
                };
                items
                    .into_iter()
                    .find(|(title, _)| *title == chosen)
                    .map(|(_, msg)| msg)
            })
    }
}

macro_rules! context_menu {
    ($element:ty) => {
        impl<M: 'static> Handle<'_, M, $element> {
            /// Offer commands on long press instead of `on_long_press`. Give each a distinct title.
            pub fn context_menu<T: Into<String>>(
                self,
                items: impl IntoIterator<Item = (T, M)>,
            ) -> Self {
                self.menu(items, |element, titles| element.menu = titles)
            }
        }
    };
}

context_menu!(Row);
context_menu!(Stack);
context_menu!(Button);

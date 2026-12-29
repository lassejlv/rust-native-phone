use rust_native_phone::{ButtonStyle, Color, Commands, Icon, TextStyle, View};

use crate::state::Msg as AppMsg;

#[derive(Debug, Default)]
pub struct Demo {
    saved: bool,
    read: bool,
}

#[derive(Debug)]
pub enum Msg {
    Save,
    Read,
    Focus,
    Reset,
}

impl Demo {
    pub fn update(&mut self, msg: Msg, commands: &mut Commands<AppMsg>) {
        match msg {
            Msg::Save => {
                self.saved = !self.saved;
                commands.announce(if self.saved {
                    "Article saved"
                } else {
                    "Bookmark removed"
                });
            }
            Msg::Read => {
                self.read = !self.read;
                commands.announce(if self.read {
                    "Marked as read"
                } else {
                    "Marked as unread"
                });
            }
            Msg::Focus => commands.accessibility_focus("article"),
            Msg::Reset => {
                *self = Self::default();
                commands.announce("Reading list reset");
            }
        }
    }

    pub fn view(&self, v: &mut View<AppMsg>) {
        let save = if self.saved {
            "Remove bookmark"
        } else {
            "Save article"
        };
        let read = if self.read {
            "Mark as unread"
        } else {
            "Mark as read"
        };
        let status = if self.read { "Read" } else { "Unread" };
        let saved = if self.saved { "Saved" } else { "Not saved" };
        v.label("Reading list")
            .style(TextStyle::Headline)
            .accessibility_header(true);
        v.row(|v| {
            v.icon(Icon::Bookmark)
                .color(if self.saved {
                    Color::Accent
                } else {
                    Color::Secondary
                })
                .accessibility_hidden(true);
            v.column(|v| {
                v.label("A walk by the sea");
                v.label(format!("{status} · {saved}"))
                    .color(Color::Secondary);
            })
            .spacing(4.0);
        })
        .spacing(12.0)
        .padding_xy(0.0, 8.0)
        .key("article")
        .accessibility_group("A walk by the sea")
        .accessibility_value(format!("{status}, {saved}"))
        .accessibility_selected(self.saved)
        .accessibility_hint(save)
        .accessibility_actions([(read, AppMsg::Accessibility(Msg::Read))])
        .on_tap(AppMsg::Accessibility(Msg::Save));
        v.divider();
        v.column(|v| {
            v.button(save, AppMsg::Accessibility(Msg::Save));
            v.button(read, AppMsg::Accessibility(Msg::Read))
                .style(ButtonStyle::Tonal);
        })
        .spacing(8.0)
        .accessibility_group("Article actions");
        v.button("Focus article", AppMsg::Accessibility(Msg::Focus))
            .style(ButtonStyle::Plain);
        let changed = self.saved || self.read;
        v.button("Reset", AppMsg::Accessibility(Msg::Reset))
            .style(ButtonStyle::Plain)
            .enabled(changed)
            .accessibility_disabled(!changed);
        v.label("With VoiceOver or TalkBack on, focus the article. Activate it to change the bookmark, or open its actions to change the read status.")
            .color(Color::Secondary);
    }
}

#[cfg(test)]
mod tests {
    use crate::{pages, state};
    use rust_native_phone::{App, EffectKind, Tester};

    #[test]
    fn article_actions_and_buttons_change_the_same_state() {
        let mut app = Tester::new(App::new(state::State::default(), pages::app, state::update));
        app.tap("Accessibility");
        app.tap("Focus article");
        assert_eq!(app.accessibility_focused().as_deref(), Some("article"));
        app.tap("A walk by the sea");
        app.accessibility_action("article", "Mark as read");
        assert!(app.semantics("A walk by the sea").unwrap().selected);
        assert!(app.shows("Read · Saved"));
        assert_eq!(
            app.take_effects(),
            [
                EffectKind::Announce("Article saved".into()),
                EffectKind::Announce("Marked as read".into()),
            ]
        );
        app.tap("Mark as unread");
        app.tap("Remove bookmark");
        assert!(app.shows("Unread · Not saved"));
    }
}

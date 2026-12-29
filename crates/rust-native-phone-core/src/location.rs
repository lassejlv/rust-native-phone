use std::{fmt, time::Duration};

use crate::{Commands, Coordinate, EffectKind, Element, NodeId, Reply, Tree};

/// Foreground permission. Both approximate and precise access count as granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationPermission {
    /// The app hasn't asked yet.
    NotDetermined,
    /// The user or device policy refused access.
    Denied,
    /// The app may read the position while in use.
    Granted,
}

/// Why a position couldn't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationError {
    /// Access was refused or restricted.
    Denied,
    /// The one-time request reached its deadline.
    Timeout,
    /// The service or a usable provider isn't available.
    Unavailable,
}

impl fmt::Display for LocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Denied => "Location access denied",
            Self::Timeout => "Location request timed out",
            Self::Unavailable => "Location unavailable",
        })
    }
}

impl std::error::Error for LocationError {}

impl<M: 'static> Commands<M> {
    /// Check foreground permission without opening the system prompt.
    pub fn location_permission(&mut self, message: impl FnOnce(LocationPermission) -> M + 'static) {
        self.ask(EffectKind::LocationPermission, |reply| match reply {
            Reply::LocationPermission(permission) => Some(message(permission)),
            _ => None,
        });
    }

    /// Ask for a single position. The timeout includes the permission prompt.
    pub fn location(
        &mut self,
        timeout: Duration,
        message: impl FnOnce(Result<Coordinate, LocationError>) -> M + 'static,
    ) {
        self.ask(EffectKind::Location(timeout), |reply| match reply {
            Reply::Location(position) => Some(message(position)),
            _ => None,
        });
    }
}

pub(crate) fn visible(tree: &Tree, mut child: NodeId) -> bool {
    for (id, parent) in tree.ancestors(child) {
        match &parent.element {
            Element::Navigation(_) if parent.children.last() != Some(&child) => return false,
            Element::Tabs(tabs) if parent.children.get(tabs.selected) != Some(&child) => {
                return false;
            }
            _ => child = id,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use crate::{App, Icon, Tester, View};

    #[test]
    fn only_the_current_tab_gets_a_location_listener() {
        let view = |selected: &usize, v: &mut View<usize>| {
            v.tabs(
                *selected,
                |tab| tab,
                |tabs| {
                    tabs.tab("Map", Icon::Location, |v| v.watch_location(|_| 0));
                    tabs.tab("Home", Icon::Home, |_| {});
                },
            );
        };
        let mut app = Tester::new(App::new(0, view, |state, index, _| *state = index));
        assert!(app.is_watching_location());
        app.select_tab(1);
        assert!(!app.is_watching_location());
        app.select_tab(0);
        assert!(app.is_watching_location());
    }
}

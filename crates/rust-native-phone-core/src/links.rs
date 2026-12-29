use crate::{Event, router};

/// One exact path or path subtree on a single HTTPS host.
///
/// Use the same patterns as `https-links` in `[package.metadata.phone]`.
/// A match checks the URL, not the website association or who sent the link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HttpsLink<'a> {
    host: &'a str,
    path: &'a str,
}

impl<'a> HttpsLink<'a> {
    /// Parse a rule like `https://links.example.org/about` or `https://links.example.org/tasks/*`.
    /// Hosts must be lowercase DNS names. Paths accept ASCII letters, digits, `-._~/`
    /// and an optional final `*` immediately after a slash.
    #[must_use]
    pub fn parse(pattern: &'a str) -> Option<Self> {
        let (host, path) = parts(pattern)?;
        let prefix = path.strip_suffix('*').unwrap_or(path);
        if !valid_domain(host)
            || (prefix != path && !prefix.ends_with('/'))
            || !prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._~/".contains(&b))
            || !safe_path(prefix)
        {
            return None;
        }
        Some(Self { host, path })
    }

    /// The exact DNS name, without a scheme or port.
    #[must_use]
    pub fn host(self) -> &'a str {
        self.host
    }

    /// The path pattern, including the leading slash and any trailing wildcard.
    #[must_use]
    pub fn path(self) -> &'a str {
        self.path
    }

    /// Match the host and case-sensitive path, ignoring the query and fragment.
    #[must_use]
    pub fn matches(self, link: &str) -> bool {
        let Some((host, path)) = parts(link.split(['?', '#']).next().unwrap_or(link)) else {
            return false;
        };
        host.eq_ignore_ascii_case(self.host)
            && match self.path.strip_suffix('*') {
                Some(prefix) => path.starts_with(prefix),
                None => path == self.path,
            }
            && safe_path(path)
            && !link.contains(|c: char| c.is_control() || c.is_whitespace())
    }
}

fn parts(link: &str) -> Option<(&str, &str)> {
    let rest = link.strip_prefix("https://")?;
    Some(rest.split_at(rest.find('/')?))
}

fn valid_domain(host: &str) -> bool {
    host.contains('.')
        && host.len() <= 253
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        && matches!(url::Host::parse(host), Ok(url::Host::Domain(name)) if name == host)
}

fn safe_path(path: &str) -> bool {
    !path.contains("//")
        && path.split('/').all(|segment| {
            router::decode(segment).is_some_and(|text| {
                !matches!(text.as_str(), "." | "..")
                    && !text.contains(['/', '\\'])
                    && !text.contains(char::is_control)
            })
        })
}

impl Event {
    /// An Android VIEW intent. Explicit intents can skip the manifest's intent filters.
    #[cfg(not(target_os = "ios"))]
    #[doc(hidden)]
    #[must_use]
    pub fn view_link(link: String) -> Option<Self> {
        if custom_or_local(&link, option_env!("RNP_LINK_SCHEME")) {
            return Some(Self::Link(link));
        }
        Self::https_link(link)
    }

    /// A website handoff from the operating system, checked against the app's build settings.
    #[doc(hidden)]
    #[must_use]
    pub fn https_link(link: String) -> Option<Self> {
        let rules = option_env!("RNP_HTTPS_LINKS")?
            .lines()
            .filter_map(HttpsLink::parse);
        Self::matched_link(link, rules)
    }

    pub(crate) fn matched_link<'a>(
        link: String,
        mut rules: impl Iterator<Item = HttpsLink<'a>>,
    ) -> Option<Self> {
        rules
            .any(|rule| rule.matches(&link))
            .then_some(Self::Link(link))
    }
}

#[cfg(not(target_os = "ios"))]
fn custom_or_local(link: &str, scheme: Option<&str>) -> bool {
    if link.starts_with('/') {
        return !link.starts_with("//");
    }
    link.split_once(':').is_some_and(|(actual, _)| {
        !actual.is_empty() && scheme.is_some_and(|name| name.eq_ignore_ascii_case(actual))
    })
}

#[cfg(all(test, not(target_os = "ios")))]
mod tests {
    use super::*;

    #[test]
    fn view_intents_keep_local_notification_paths_and_the_registered_scheme() {
        assert!(custom_or_local("/tasks/2", None));
        assert!(custom_or_local("notes://tasks/2", Some("notes")));
        assert!(!custom_or_local("notes://tasks/2", None));
        for other in [
            "//example.org/tasks/2",
            "else://tasks/2",
            "file:///tasks/2",
            "http://example.org/tasks/2",
        ] {
            assert!(!custom_or_local(other, Some("notes")), "{other}");
        }
    }
}

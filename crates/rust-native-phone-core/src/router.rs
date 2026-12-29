use std::fmt::Write;

/// A place in the app with a path, such as `/tasks/5`.
///
/// Write routes with the [`routes!`](crate::routes) macro instead of implementing this.
pub trait Route: Clone + PartialEq {
    /// The path of this place.
    fn path(&self) -> String;

    /// Find the place with this path, or `None` if there isn't one.
    fn parse(path: &str) -> Option<Self>;
}

/// The screens the user has open, from the first one to the visible one.
///
/// Keep it in the app's state, change it in `update` and show it with
/// [`View::router`](crate::View::router). Use one for each tab that has screens of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Router<R> {
    /// Never empty: the first route is home.
    stack: Vec<R>,
}

impl<R: Route> Router<R> {
    /// Start at home, which can be replaced but never left.
    pub fn new(home: R) -> Self {
        Self { stack: vec![home] }
    }

    /// The visible place.
    pub fn current(&self) -> &R {
        self.stack.last().expect("home is never left")
    }

    /// Every open place, starting at home.
    pub fn routes(&self) -> &[R] {
        &self.stack
    }

    /// Open a place on top of the current one. Opening the current place again does nothing,
    /// so a double tap doesn't open two screens.
    pub fn push(&mut self, route: R) {
        if *self.current() != route {
            self.stack.push(route);
        }
    }

    /// Swap the current place for another one, such as a finished form for its result.
    pub fn replace(&mut self, route: R) {
        self.stack.pop();
        self.stack.push(route);
    }

    /// Go back one place. Returns whether there was one to go back to.
    pub fn back(&mut self) -> bool {
        let can_go = self.stack.len() > 1;
        if can_go {
            self.stack.pop();
        }
        can_go
    }

    /// Go all the way back.
    pub fn home(&mut self) {
        self.stack.truncate(1);
    }

    /// Close every place for which `keep` is false, for example the ones that show something
    /// that was just deleted. Home always stays.
    pub fn retain(&mut self, mut keep: impl FnMut(&R) -> bool) {
        let mut is_home = true;
        self.stack
            .retain(|route| std::mem::take(&mut is_home) || keep(route));
    }

    /// Go to the place a link points to, with home behind it. Returns `false` and stays put if
    /// the link doesn't match a route.
    ///
    /// Takes links such as `notes://tasks/5` and `https://example.com/tasks/5`, and plain paths.
    /// Any app or website can send one, so never delete or buy something just because a link
    /// was opened.
    pub fn open(&mut self, link: &str) -> bool {
        let Some(route) = R::parse(&path_of(link)) else {
            return false;
        };
        self.home();
        self.push(route);
        true
    }
}

/// The part of a link that routes match, always starting with a slash.
fn path_of(link: &str) -> String {
    let link = link.split(['?', '#']).next().unwrap_or(link);
    let path = match link.split_once("://") {
        Some(("http" | "https", rest)) => rest.split_once('/').map_or("", |(_, path)| path),
        Some((_, rest)) => rest,
        None => link,
    };
    format!("/{}", path.trim_matches('/'))
}

/// Put values into a pattern such as `/tasks/{id}`.
#[doc(hidden)]
#[must_use]
pub fn fill_path(pattern: &str, values: &[(&str, String)]) -> String {
    let mut path = String::new();
    for segment in pattern.split('/').skip(1) {
        path.push('/');
        match placeholder(segment) {
            Some(name) => {
                let value = values.iter().find(|(field, _)| *field == name);
                encode(value.map_or("", |(_, value)| value), &mut path);
            }
            None => path.push_str(segment),
        }
    }
    path
}

/// Take the values out of a path that matches a pattern.
#[doc(hidden)]
#[must_use]
pub fn match_path(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let mut values = Vec::new();
    let mut segments = path.split('/');
    for expected in pattern.split('/') {
        let segment = segments.next()?;
        match placeholder(expected) {
            Some(_) if segment.is_empty() => return None,
            Some(name) => values.push((name.to_owned(), decode(segment)?)),
            None if expected == segment => {}
            None => return None,
        }
    }
    segments.next().is_none().then_some(values)
}

fn placeholder(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

fn encode(value: &str, path: &mut String) {
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            path.push(char::from(byte));
        } else {
            // Writing to a string can't fail.
            let _ = write!(path, "%{byte:02X}");
        }
    }
}

pub(crate) fn decode(segment: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(segment.len());
    let mut rest = segment.as_bytes();
    while let Some((byte, after)) = rest.split_first() {
        rest = after;
        if *byte != b'%' {
            bytes.push(*byte);
            continue;
        }
        let (digits, after) = rest.split_at_checked(2)?;
        let value = |digit: u8| char::from(digit).to_digit(16);
        let decoded = value(digits[0])? * 16 + value(digits[1])?;
        bytes.push(u8::try_from(decoded).ok()?);
        rest = after;
    }
    String::from_utf8(bytes).ok()
}

/// Whether a pattern starts with a slash and names each field exactly once. Runs while the app
/// is compiled.
#[doc(hidden)]
#[must_use]
pub const fn is_valid_pattern(pattern: &str, fields: &[&str]) -> bool {
    let pattern = pattern.as_bytes();
    if pattern.is_empty() || pattern[0] != b'/' {
        return false;
    }
    let mut placeholders = 0;
    let mut place = 0;
    while place < pattern.len() {
        if pattern[place] == b'{' {
            placeholders += 1;
        }
        place += 1;
    }
    if placeholders != fields.len() {
        return false;
    }
    let mut field = 0;
    while field < fields.len() {
        if !has_placeholder(pattern, fields[field].as_bytes()) {
            return false;
        }
        field += 1;
    }
    true
}

/// Whether `{name}` is a whole segment of the pattern.
const fn has_placeholder(pattern: &[u8], name: &[u8]) -> bool {
    let mut start = 0;
    while start + name.len() + 3 <= pattern.len() {
        let end = start + name.len() + 2;
        if pattern[start] == b'/'
            && pattern[start + 1] == b'{'
            && pattern[end] == b'}'
            && (end + 1 == pattern.len() || pattern[end + 1] == b'/')
        {
            let mut same = true;
            let mut place = 0;
            while place < name.len() {
                if pattern[start + 2 + place] != name[place] {
                    same = false;
                }
                place += 1;
            }
            if same {
                return true;
            }
        }
        start += 1;
    }
    false
}

/// Define the places in an app and their paths.
///
/// Fields can have any type that reads from and writes to text. A path that leaves out a field
/// or names one that doesn't exist is a compile error.
///
/// ```
/// use rust_native_phone_core::{Route, Router, routes};
///
/// routes! {
///     pub enum Place {
///         Home => "/",
///         Task { id: u64 } => "/tasks/{id}",
///     }
/// }
///
/// let mut router = Router::new(Place::Home);
/// assert!(router.open("notes://tasks/5"));
/// assert_eq!(*router.current(), Place::Task { id: 5 });
/// assert_eq!(router.current().path(), "/tasks/5");
/// assert!(!router.open("notes://tasks/five"));
/// ```
///
/// This doesn't compile, because the path has no `{id}`:
///
/// ```compile_fail
/// rust_native_phone_core::routes! {
///     enum Place {
///         Task { id: u64 } => "/tasks",
///     }
/// }
/// ```
#[macro_export]
macro_rules! routes {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident $({ $($field:ident : $kind:ty),+ $(,)? })? => $path:literal
            ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        $vis enum $name {
            $(
                $(#[$variant_meta])*
                $variant $({ $($field: $kind),+ })?
            ),+
        }

        $(
            const _: () = assert!(
                $crate::is_valid_pattern($path, &[$($(stringify!($field)),+)?]),
                concat!(
                    "the path of `", stringify!($variant), "` should start with a slash ",
                    "and have each field once, such as /tasks/{{id}}"
                )
            );
        )+

        impl $crate::Route for $name {
            fn path(&self) -> String {
                match self {
                    $(
                        Self::$variant $({ $($field),+ })? => $crate::fill_path(
                            $path,
                            &[$($((stringify!($field), $field.to_string())),+)?],
                        ),
                    )+
                }
            }

            fn parse(path: &str) -> Option<Self> {
                $(
                    if let Some(values) = $crate::match_path($path, path) {
                        let _value = |name: &str| {
                            let found = values.iter().find(|(field, _)| field == name);
                            found.map(|(_, value)| value.as_str())
                        };
                        let route = || {
                            Some(Self::$variant $({
                                $($field: _value(stringify!($field))?.parse().ok()?),+
                            })?)
                        };
                        if let Some(route) = route() {
                            return Some(route);
                        }
                    }
                )+
                None
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    routes! {
        enum Place {
            Home => "/",
            Task { id: u64 } => "/tasks/{id}",
            NewTask => "/tasks/new",
            Search { list: String, text: String } => "/lists/{list}/search/{text}",
        }
    }

    fn task(id: u64) -> Place {
        Place::Task { id }
    }

    #[test]
    fn paths_and_places_turn_into_each_other() {
        let search = Place::Search {
            list: "work/home".into(),
            text: "æbler & 50% off?".into(),
        };
        for place in [Place::Home, task(7), Place::NewTask, search] {
            assert_eq!(Place::parse(&place.path()), Some(place));
        }
    }

    #[test]
    fn a_value_that_does_not_fit_tries_the_next_route() {
        assert_eq!(Place::parse("/tasks/new"), Some(Place::NewTask));
    }

    #[test]
    fn links_open_a_place_with_home_behind_it() {
        for link in [
            "today://tasks/5",
            "today:///tasks/5/",
            "https://example.com/tasks/5?from=mail#top",
            "/tasks/5",
        ] {
            let mut router = Router::new(Place::Home);
            router.push(task(1));
            router.push(task(2));
            assert!(router.open(link), "{link} should open");
            assert_eq!(router.routes(), [Place::Home, task(5)], "{link}");
        }
    }

    #[test]
    fn links_that_match_nothing_change_nothing() {
        let mut router = Router::new(Place::Home);
        router.push(task(1));
        for link in [
            "today://nowhere",
            "today://tasks",
            "today://tasks/",
            "today://tasks/-1",
            "today://tasks/99999999999999999999999",
            "today://tasks/5/edit",
            "today://lists/a/search/%zz",
            "today://lists/a/search/%ff",
            "today://lists/a/search/%4",
            "today://tasks/5%",
        ] {
            assert!(!router.open(link), "{link} should be ignored");
        }
        assert_eq!(router.routes(), [Place::Home, task(1)]);
    }

    #[test]
    fn home_is_never_left() {
        let mut router = Router::new(Place::Home);
        assert!(!router.back());
        router.retain(|_| false);
        assert_eq!(*router.current(), Place::Home);
        assert!(router.open("today://"));
        assert_eq!(router.routes(), [Place::Home]);
    }

    #[test]
    fn moves_through_places() {
        let mut router = Router::new(Place::Home);
        router.push(Place::NewTask);
        router.push(Place::NewTask);
        router.replace(task(1));
        router.push(task(2));
        assert_eq!(router.routes(), [Place::Home, task(1), task(2)]);
        router.retain(|place| *place != task(1));
        assert_eq!(router.routes(), [Place::Home, task(2)]);
        assert!(router.back());
        assert_eq!(router.routes(), [Place::Home]);
    }

    #[test]
    fn patterns_must_name_each_field_once() {
        assert!(is_valid_pattern("/tasks/{id}", &["id"]));
        assert!(!is_valid_pattern("tasks/{id}", &["id"]));
        assert!(!is_valid_pattern("/tasks", &["id"]));
        assert!(!is_valid_pattern("/tasks/{ids}", &["id"]));
        assert!(!is_valid_pattern("/tasks/{id}/{more}", &["id"]));
        assert!(!is_valid_pattern("/tasks/no-{id}", &["id"]));
        assert!(!is_valid_pattern("/{id}/{id}", &["id", "other"]));
    }
}

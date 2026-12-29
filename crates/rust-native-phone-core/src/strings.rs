use std::{collections::HashMap, fmt, fmt::Write, rc::Rc};

#[derive(Debug)]
struct Table {
    language: String,
    values: HashMap<String, String>,
}

/// Text for the current language. Get a fresh snapshot from the view or commands on each update.
#[derive(Clone, Debug, Default)]
pub struct Strings {
    table: Option<Rc<Table>>,
    overridden: bool,
}

impl Strings {
    /// The matched language tag, or `None` if the app has no translations.
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        self.table.as_ref().map(|table| table.language.as_str())
    }

    /// Whether the app follows the phone instead of an explicit selection.
    #[must_use]
    pub fn follows_device(&self) -> bool {
        !self.overridden
    }

    /// Look up a key, returning the key itself if absent from this language.
    #[must_use]
    pub fn get<'a>(&'a self, key: &'a str) -> &'a str {
        self.lookup(key).unwrap_or(key)
    }

    fn lookup(&self, key: &str) -> Option<&str> {
        self.table.as_ref()?.values.get(key).map(String::as_str)
    }

    /// Substitute `%@` and `%d` in order using Rust's `Display`. `%%` prints one percent.
    /// Missing keys are returned verbatim. Unfilled placeholders stay visible.
    #[must_use]
    pub fn format(&self, key: &str, arguments: &[&dyn fmt::Display]) -> String {
        let Some(template) = self.lookup(key) else {
            return key.to_owned();
        };
        let mut arguments = arguments.iter();
        let mut output = String::with_capacity(template.len());
        let mut chars = template.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '%' {
                if chars.next_if_eq(&'%').is_some() {
                    output.push('%');
                    continue;
                }
                if matches!(chars.peek(), Some('@' | 'd'))
                    && let Some(value) = arguments.next()
                {
                    chars.next();
                    write!(output, "{value}").expect("writing to a String succeeds");
                    continue;
                }
            }
            output.push(c);
        }
        output
    }
}

#[derive(Default)]
pub(crate) struct Catalog {
    tables: Vec<Rc<Table>>,
    device: usize,
    selected: Option<usize>,
}

impl Catalog {
    pub(crate) fn parse<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, StringsError> {
        let mut catalog = Self::default();
        for (language, source) in files {
            let mut parser = Parser(source.trim_start_matches('\u{feff}'));
            let values = parser.parse().map_err(|reason| StringsError {
                language: language.to_owned(),
                line: 1 + source[..source.len() - parser.0.len()]
                    .matches('\n')
                    .count(),
                reason,
            })?;
            catalog.tables.push(Rc::new(Table {
                language: language.replace('_', "-"),
                values,
            }));
        }
        Ok(catalog)
    }

    fn resolve(&self, tag: &str) -> usize {
        let normalized = tag.replace('_', "-");
        let mut tag = normalized.as_str();
        loop {
            if let Some(index) = self
                .tables
                .iter()
                .position(|table| table.language.eq_ignore_ascii_case(tag))
            {
                return index;
            }
            let Some((parent, _)) = tag.rsplit_once('-') else {
                return 0;
            };
            tag = parent;
        }
    }

    pub(crate) fn set_device_language(&mut self, tag: &str) -> bool {
        let previous = self.device;
        self.device = self.resolve(tag);
        self.selected.is_none() && previous != self.device
    }

    pub(crate) fn select(&mut self, tag: Option<&str>) {
        self.selected = tag.map(|tag| self.resolve(tag));
    }

    pub(crate) fn strings(&self) -> Strings {
        Strings {
            table: self
                .tables
                .get(self.selected.unwrap_or(self.device))
                .cloned(),
            overridden: self.selected.is_some(),
        }
    }
}

/// A malformed entry in a `.strings` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringsError {
    /// Language tag supplied for the file.
    pub language: String,
    /// One-based line where parsing stopped.
    pub line: usize,
    reason: &'static str,
}

impl fmt::Display for StringsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.strings:{}: {}",
            self.language, self.line, self.reason
        )
    }
}

impl std::error::Error for StringsError {}

struct Parser<'a>(&'a str);

impl Parser<'_> {
    fn parse(&mut self) -> Result<HashMap<String, String>, &'static str> {
        let mut values = HashMap::new();
        loop {
            self.skip()?;
            if self.0.is_empty() {
                return Ok(values);
            }
            let key = self.quoted()?;
            self.skip()?;
            self.0 = self.0.strip_prefix('=').ok_or("expected '='")?;
            self.skip()?;
            let value = self.quoted()?;
            self.skip()?;
            self.0 = self.0.strip_prefix(';').ok_or("expected ';'")?;
            values.insert(key, value);
        }
    }

    fn skip(&mut self) -> Result<(), &'static str> {
        loop {
            self.0 = self.0.trim_start();
            if let Some(line) = self.0.strip_prefix("//") {
                self.0 = line.split_once(['\n', '\r']).map_or("", |(_, rest)| rest);
            } else if let Some(block) = self.0.strip_prefix("/*") {
                self.0 = block.split_once("*/").ok_or("unterminated comment")?.1;
            } else {
                return Ok(());
            }
        }
    }

    fn next(&mut self) -> Result<char, &'static str> {
        let c = self.0.chars().next().ok_or("unterminated string")?;
        self.0 = &self.0[c.len_utf8()..];
        Ok(c)
    }

    fn quoted(&mut self) -> Result<String, &'static str> {
        self.0 = self.0.strip_prefix('"').ok_or("expected quoted string")?;
        let mut text = String::new();
        loop {
            text.push(match self.next()? {
                '"' => return Ok(text),
                '\\' => match self.next()? {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    c @ ('\\' | '"' | '\'') => c,
                    'U' | 'u' => self.unicode()?,
                    _ => return Err("unknown escape"),
                },
                c => c,
            });
        }
    }

    fn code_unit(&mut self) -> Result<u16, &'static str> {
        let digits = self.0.get(..4).ok_or("expected four hex digits")?;
        let value = u16::from_str_radix(digits, 16).map_err(|_| "expected four hex digits")?;
        self.0 = &self.0[4..];
        Ok(value)
    }

    fn unicode(&mut self) -> Result<char, &'static str> {
        let first = self.code_unit()?;
        let mut units = [first, 0];
        if (0xd800..=0xdbff).contains(&first) {
            self.0 = self
                .0
                .strip_prefix("\\U")
                .or_else(|| self.0.strip_prefix("\\u"))
                .ok_or("missing low surrogate")?;
            units[1] = self.code_unit()?;
        }
        char::decode_utf16(units)
            .next()
            .expect("at least one code unit")
            .map_err(|_| "invalid Unicode escape")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_can_be_the_key() {
        let mut catalog = Catalog::parse([
            ("en", r#""Station" = "Train station";"#),
            ("da", r#""%@ leaves in %d min." = "%@ kører om %d min.";"#),
        ])
        .unwrap();
        catalog.set_device_language("da-DK");
        let strings = catalog.strings();
        assert_eq!(
            strings.format("%@ leaves in %d min.", &[&"Linje 4", &12]),
            "Linje 4 kører om 12 min."
        );
        assert_eq!(strings.get("Station"), "Station");
        assert_eq!(strings.format("Missing %@", &[&1]), "Missing %@");
    }

    #[test]
    fn quoted_values_preserve_punctuation_unicode_and_escaped_text() {
        let source = concat!(
            "\u{feff}// file header\r\n",
            r#"/* A comment */ "a\"b" /* note */ = "x; // y /* z */\n\\\t\U00E5\UD83D\UDE86";"#,
            r#""empty" = ""; // end"#,
        );
        let text = Catalog::parse([("da", source)]).unwrap().strings();
        assert_eq!(text.get("a\"b"), "x; // y /* z */\n\\\tå🚆");
        assert_eq!(text.get("empty"), "");
    }

    #[test]
    fn arguments_are_not_processed_as_format_strings() {
        let text = Catalog::parse([("en", r#""notice" = "%% %@ %d %s %d";"#)])
            .unwrap()
            .strings();
        assert_eq!(text.format("notice", &[&"%d", &-4]), "% %d -4 %s %d");
    }

    #[test]
    fn malformed_files_name_the_language_and_line() {
        for invalid in [
            r#""bad" = "missing semicolon""#,
            r#""bad" "missing equals";"#,
            r#""bad" = "unfinished"#,
            r#""bad" = "\UDE86";"#,
            r#""bad" = "\UD83D\U0041";"#,
            r#""bad" = "\U4🚆";"#,
            r#"/* unfinished"#,
        ] {
            let source = format!("\"OK\" = \"Okay\";\n{invalid}");
            let result = Catalog::parse([("en", ""), ("da", source.as_str())]);
            let Err(error) = result else {
                panic!("accepted {invalid}")
            };
            assert_eq!(error.language, "da");
            assert_eq!(error.line, 2);
        }
    }

    #[test]
    fn language_overrides_are_scoped_to_one_app_and_follow_the_latest_device_choice() {
        use crate::{App, Commands, Confirm, EffectKind, Role, Tester, View};

        enum Msg {
            Greet,
            Language(Option<&'static str>),
            Ask,
        }
        let app = || {
            App::new(
                0,
                |count, v: &mut View<Msg>| {
                    let text = v.strings();
                    v.label(text.get("Greeting"));
                    v.label(format!("Changes: {count}"));
                    v.button("English", Msg::Language(Some("en")));
                    v.button("Device", Msg::Language(None));
                    v.button("Ask", Msg::Ask);
                },
                |count, msg, commands: &mut Commands<Msg>| match msg {
                    Msg::Greet => commands.alert(commands.strings().get("Greeting"), ""),
                    Msg::Language(tag) => {
                        *count += 1;
                        commands.set_language(tag);
                        commands.alert(commands.strings().get("Greeting"), "");
                    }
                    Msg::Ask => commands.confirm(
                        Confirm::new("Question")
                            .choice("Yes", Role::Normal, Msg::Greet)
                            .cancel("Cancel"),
                    ),
                },
            )
            .on_start(Msg::Greet)
            .translations([
                ("en", r#""Greeting" = "Hi";"#),
                (
                    "da",
                    r#""Greeting" = "Hej"; "OK" = "Okay"; "Cancel" = "Annuller";"#,
                ),
                ("da-DK", r#""Greeting" = "Goddag"; "OK" = "Okay";"#),
            ])
            .unwrap()
        };
        let mut a = Tester::with_device_language(app(), "DA_dk");
        let b = Tester::with_device_language(app(), "da");
        assert!(
            matches!(a.take_effects().as_slice(), [EffectKind::Dialog(d)]
            if d.title == "Goddag" && d.cancel == "Okay")
        );
        a.tap("English");
        assert!(
            matches!(a.take_effects().as_slice(), [EffectKind::Dialog(d)]
            if d.title == "Hi" && d.cancel == "OK")
        );
        a.set_device_language("da-GL");
        assert!(a.shows("Hi"));
        assert!(b.shows("Hej"));
        a.tap("Device");
        assert!(a.shows("Hej"));
        a.take_effects();
        a.tap("Ask");
        assert!(
            matches!(a.take_effects().as_slice(), [EffectKind::Dialog(d)] if d.cancel == "Cancel")
        );
        a.set_device_language("fr");
        assert!(a.shows("Hi"));
        assert!(a.shows("Changes: 2"));
    }
}

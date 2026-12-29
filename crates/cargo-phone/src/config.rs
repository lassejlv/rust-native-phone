use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// What an app says about itself under `[package.metadata.phone]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) struct Config {
    /// Unique app id in both stores.
    pub id: String,
    /// The name under the icon. Defaults to the package name.
    pub name: Option<String>,
    /// Goes up with every upload to a store.
    #[serde(default = "one")]
    pub build: u32,
    /// The start of links that open the app, such as `notes` for `notes://tasks/5`.
    pub scheme: Option<String>,
    /// Exact HTTPS URLs or URL subtrees ending in `/*`.
    #[serde(default)]
    pub https_links: Vec<String>,
    /// Whether the app shows notifications.
    #[serde(default)]
    pub notifications: bool,
    /// Register the app's native refresh job.
    #[serde(default)]
    pub background_jobs: bool,
    /// Include OkHttp for Android WebSockets.
    #[serde(default)]
    pub websockets: bool,
    /// Include StoreKit 2 and Google Play Billing in native builds.
    #[serde(default)]
    pub purchases: bool,
    /// The color of the main button, switches and selection.
    pub accent: Option<Accent>,
    /// A square PNG, at least 1024 pixels wide.
    pub icon: Option<PathBuf>,
    /// Files the app can show or read.
    pub assets: Option<PathBuf>,
    #[serde(default)]
    pub ios: Ios,
    #[serde(default)]
    pub android: Android,
}

fn one() -> u32 {
    1
}

/// One color for both modes, or one for each.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub(crate) enum Accent {
    Same(String),
    Each { light: String, dark: String },
}

impl Accent {
    /// The light and dark colors as `0xRRGGBB`.
    pub(crate) fn colors(&self) -> Result<(u32, u32)> {
        match self {
            Self::Same(both) => hex(both).map(|color| (color, color)),
            Self::Each { light, dark } => Ok((hex(light)?, hex(dark)?)),
        }
    }
}

fn hex(text: &str) -> Result<u32> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 {
        bail!("the accent `{text}` should look like #1f6feb");
    }
    u32::from_str_radix(digits, 16).with_context(|| format!("reading the accent `{text}`"))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub(crate) struct Ios {
    /// The oldest iOS the app runs on.
    pub minimum: String,
    /// The app's Swift ActivityAttributes definition, shared with its widget.
    pub live_activity: Option<LiveActivity>,
    /// Extra keys for `Info.plist`, such as permission texts.
    pub info_plist: serde_json::Map<String, serde_json::Value>,
    /// Name of the certificate for real iPhones. Defaults to the first development one.
    pub identity: Option<String>,
    /// Provisioning profile for real iPhones. Defaults to an installed one that fits.
    pub profile: Option<PathBuf>,
    pub store_identity: Option<String>,
    pub store_profile: Option<PathBuf>,
    pub resources: Vec<PathBuf>,
    pub entitlements: Plist,
    pub simulator_entitlements: Plist,
    pub device_entitlements: Plist,
    pub store_entitlements: Plist,
    pub extensions: Vec<Extension>,
}

impl Default for Ios {
    fn default() -> Self {
        Self {
            minimum: "17.0".to_owned(),
            live_activity: None,
            info_plist: serde_json::Map::new(),
            identity: None,
            profile: None,
            store_identity: None,
            store_profile: None,
            resources: Vec::new(),
            entitlements: Plist::new(),
            simulator_entitlements: Plist::new(),
            device_entitlements: Plist::new(),
            store_entitlements: Plist::new(),
            extensions: Vec::new(),
        }
    }
}

pub(crate) type Plist = serde_json::Map<String, serde_json::Value>;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) struct Extension {
    pub name: String,
    pub id: String,
    pub folder: PathBuf,
    pub profile: Option<PathBuf>,
    pub store_profile: Option<PathBuf>,
    #[serde(default)]
    pub info_plist: Plist,
    #[serde(default)]
    pub entitlements: Plist,
    #[serde(default)]
    pub resources: Vec<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LiveActivity {
    pub attributes: String,
    pub sources: Vec<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub(crate) struct Android {
    /// The oldest API level the app runs on.
    pub min_sdk: u32,
    /// The API level the app is tested with.
    pub target_sdk: u32,
    /// Permissions besides internet access and vibration.
    pub permissions: Vec<String>,
    /// Foreground Bluetooth LE central operations, without deriving location.
    pub bluetooth: bool,
    /// Foreground NDEF reader mode.
    pub nfc: bool,
    /// User-started location updates with a visible notification.
    pub background_location: bool,
    /// System proximity alerts outside user-started sessions.
    pub geofencing: bool,
    /// Libraries from Google's or Maven's repositories, for use through JNI.
    pub dependencies: Vec<String>,
    /// Firebase Android client configuration. Omit to build without FCM.
    pub google_services: Option<PathBuf>,
    /// Key store for release builds. Its passwords come from the environment.
    pub signing: Option<Signing>,
}

impl Default for Android {
    fn default() -> Self {
        Self {
            min_sdk: 28,
            target_sdk: 36,
            permissions: Vec::new(),
            bluetooth: false,
            nfc: false,
            background_location: false,
            geofencing: false,
            dependencies: Vec::new(),
            google_services: None,
            signing: None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) struct Signing {
    /// Path of the key store.
    pub keystore: PathBuf,
    /// Name of the key in it.
    pub key: String,
}

impl Config {
    pub(crate) fn parse(metadata: &serde_json::Value, package: &str) -> Result<Self> {
        let Some(phone) = metadata.get("phone") else {
            bail!(
                "`{package}` isn't a phone app yet; add this to its Cargo.toml:\n\n    \
                 [package.metadata.phone]\n    id = \"com.example.{package}\""
            );
        };
        let config: Self = serde_json::from_value(phone.clone())
            .with_context(|| format!("reading [package.metadata.phone] of `{package}`"))?;
        if !is_app_id(&config.id) {
            bail!(
                "the app id `{}` should be at least two words of letters, digits and underscores \
                 joined by dots, such as com.example.notes",
                config.id
            );
        }
        if let Some(scheme) = &config.scheme
            && !is_scheme(scheme)
        {
            bail!(
                "the scheme `{scheme}` should be small letters, digits, dots, + or -, such as notes"
            );
        }
        config.validate_links()?;
        if let Some(accent) = &config.accent {
            accent.colors()?;
        }
        let mut names = std::collections::HashSet::new();
        let mut ids = std::collections::HashSet::new();
        for extension in &config.ios.extensions {
            if !extension
                .name
                .starts_with(|c: char| c.is_ascii_alphabetic())
                || !extension
                    .name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                || !names.insert(extension.name.to_ascii_lowercase())
            {
                bail!(
                    "invalid or duplicate Swift extension name `{}`",
                    extension.name
                );
            }
            if !extension.id.starts_with(&format!("{}.", config.id))
                || !extension.id.split('.').all(|part| {
                    !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                })
                || !ids.insert(extension.id.to_ascii_lowercase())
            {
                bail!(
                    "extension IDs must be unique and start with `{}.`",
                    config.id
                );
            }
        }
        Ok(config)
    }
}

/// Schemes that belong to the system or to web browsers.
const TAKEN_SCHEMES: [&str; 9] = [
    "about",
    "content",
    "data",
    "file",
    "http",
    "https",
    "intent",
    "javascript",
    "mailto",
];

fn is_scheme(scheme: &str) -> bool {
    scheme.starts_with(|first: char| first.is_ascii_lowercase())
        && scheme
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
        && !TAKEN_SCHEMES.contains(&scheme)
}

/// Both stores accept ids in this form.
pub(crate) fn is_app_id(id: &str) -> bool {
    let word = |word: &str| {
        word.starts_with(|first: char| first.is_ascii_alphabetic())
            && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    id.contains('.') && id.split('.').all(word)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_an_accent_for_each_mode() -> Result<()> {
        let config = Config::parse(
            &json!({"phone": {
                "id": "com.example.app",
                "accent": {"light": "#171717", "dark": "ededed"},
            }}),
            "app",
        )?;
        let accent = config.accent.expect("the accent is set");
        assert_eq!(accent.colors()?, (0x17_17_17, 0xED_ED_ED));
        Ok(())
    }

    #[test]
    fn explains_what_is_wrong() {
        let problem = |metadata| format!("{:#}", Config::parse(&metadata, "app").unwrap_err());
        assert!(problem(json!({})).contains("[package.metadata.phone]"));
        assert!(problem(json!({"phone": {"id": "app"}})).contains("com.example.notes"));
        assert!(problem(json!({"phone": {"id": "a.b", "acent": "#fff"}})).contains("acent"));
        assert!(problem(json!({"phone": {"id": "a.b", "accent": "red"}})).contains("red"));
    }

    #[test]
    fn extension_names_cannot_escape_plugins_or_share_an_identifier() {
        let example = |name: &str, id: &str| json!({"name":name,"id":id,"folder":"widget"});
        let parse = |extensions: serde_json::Value| {
            Config::parse(
                &json!({"phone":{
                    "id":"org.example.demo", "ios":{"extensions":extensions}
                }}),
                "demo",
            )
        };
        let valid = example("Widget", "org.example.demo.widgets");
        assert!(parse(json!([valid])).is_ok());
        assert!(parse(json!([valid, example("Other", "org.example.demo.widgets")])).is_err());
        assert!(parse(json!([example("../Bad", "org.example.demo.bad")])).is_err());
        assert!(parse(json!([example("Widget", "org.example.demolition.widgets")])).is_err());
    }

    #[test]
    fn schemes_are_safe_to_put_in_a_manifest() {
        assert!(is_scheme("notes"));
        assert!(is_scheme("com.example.notes-2"));
        for scheme in ["", "Notes", "2notes", "no tes", "x\"/><a", "https", "file"] {
            assert!(!is_scheme(scheme), "{scheme:?} should be refused");
        }
    }

    #[test]
    fn https_links_require_specific_hosts_and_safe_path_patterns() {
        let parse = |rule: &str| {
            Config::parse(
                &json!({"phone": {"id":"org.example.notes", "https-links": [rule]}}),
                "notes",
            )
        };
        assert!(parse("https://links.example.org/tasks/*").is_ok());
        for rule in [
            "http://links.example.org/tasks/*",
            "https://links.example.org",
            "https://*.example.org/tasks/*",
            "https://localhost/*",
            "https://127.0.0.1/*",
            "https://bad-.example.org/*",
            "https://links.example.org:8080/*",
            "https://links.example.org/tasks*",
            "https://links.example.org//other",
            "https://links.example.org/../other",
            "https://links.example.org/\"/>",
            "https://links.example.org/tasks?x=1",
            "https://links.example.org/tasks/#anchor",
        ] {
            assert!(parse(rule).is_err(), "accepted {rule:?}");
        }
    }

    #[test]
    fn app_ids_work_in_both_stores() {
        assert!(is_app_id("com.example.app_2"));
        for id in ["app", "com..app", "com.2app", "com.my-app", ""] {
            assert!(!is_app_id(id), "{id:?} should be refused");
        }
    }
}

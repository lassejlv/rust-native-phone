use std::{collections::HashSet, fmt::Write as _};

use anyhow::{Context, Result, ensure};
use plist::{Dictionary, Value};
use rust_native_phone_core::HttpsLink;

use crate::config::Config;

impl Config {
    pub(crate) fn validate_links(&self) -> Result<()> {
        let mut links = HashSet::new();
        for (index, pattern) in self.https_links.iter().enumerate() {
            let number = index + 1;
            ensure!(
                HttpsLink::parse(pattern).is_some(),
                "invalid `https-links` entry {number}; use a lowercase DNS host and a path \
                 like https://links.example.org/tasks/* or https://links.example.org/about"
            );
            ensure!(
                links.insert(pattern),
                "duplicate `https-links` entry {number}"
            );
        }
        Ok(())
    }

    fn link_rules(&self) -> impl Iterator<Item = HttpsLink<'_>> {
        self.https_links.iter().filter_map(|s| HttpsLink::parse(s))
    }

    pub(crate) fn associate_domains(&self, grants: &mut Dictionary) -> Result<()> {
        const KEY: &str = "com.apple.developer.associated-domains";
        if self.https_links.is_empty() {
            return Ok(());
        }
        if !grants.contains_key(KEY) {
            grants.insert(KEY.into(), Value::Array(Vec::new()));
        }
        let domains = grants
            .get_mut(KEY)
            .and_then(Value::as_array_mut)
            .context("expected an array of associated domains")?;
        ensure!(
            domains.iter().all(|entry| entry.as_string().is_some()),
            "expected a string for each associated domain"
        );
        for rule in self.link_rules() {
            let domain = Value::String(format!("applinks:{}", rule.host()));
            if !domains.contains(&domain) {
                domains.push(domain);
            }
        }
        Ok(())
    }

    pub(crate) fn app_link_filters(&self) -> String {
        let mut filters = String::new();
        for rule in self.link_rules() {
            let host = rule.host();
            let (attribute, path) = match rule.path().strip_suffix('*') {
                Some(prefix) => ("pathPrefix", prefix),
                None => ("path", rule.path()),
            };
            let _ = writeln!(
                filters,
                r#"            <intent-filter android:autoVerify="true">
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="https" android:host="{host}" android:{attribute}="{path}" />
            </intent-filter>"#
            );
        }
        filters
    }
}

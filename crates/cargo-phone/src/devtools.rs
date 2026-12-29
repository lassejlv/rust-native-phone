use std::{process::Command, time::SystemTime};

use anyhow::Result;

const PREVIEW: &str = "RNP_DEV_PREVIEW";
const INSPECT: &str = "RNP_DEV_INSPECT";
const SESSION: &str = "RNP_DEV_RELOAD";

#[derive(Clone, Debug, Default)]
pub(crate) struct Options {
    preview: Option<String>,
    inspect: bool,
    session: Option<u128>,
}

pub(crate) fn preview_name(value: &str) -> Result<String, String> {
    if !(1..=64).contains(&value.len())
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err("use 1–64 letters (a-z, A-Z), digits, underscores or hyphens".to_owned());
    }
    Ok(value.to_owned())
}

impl Options {
    pub(crate) fn new(reload: bool, preview: Option<String>, inspect: bool) -> Result<Self> {
        let session = if reload {
            Some(
                SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)?
                    .as_nanos(),
            )
        } else {
            None
        };
        Ok(Self {
            preview,
            inspect,
            session,
        })
    }

    pub(crate) fn configure(&self, cargo: &mut Command) {
        cargo
            .env_remove(PREVIEW)
            .env_remove(INSPECT)
            .env_remove(SESSION);
        if let Some(name) = &self.preview {
            cargo.env(PREVIEW, name);
        }
        if self.inspect {
            cargo.env(INSPECT, "1");
        }
        if let Some(id) = self.session {
            cargo.env(SESSION, id.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    #[test]
    fn debug_options_are_only_accepted_for_debug_runs() {
        let parse =
            |args: &[&str]| crate::Cargo::try_parse_from(["cargo", "phone"].iter().chain(args));
        assert!(
            parse(&[
                "run",
                "ios",
                "--watch",
                "--reload",
                "--inspect",
                "--preview",
                "row-2"
            ])
            .is_ok()
        );
        assert!(parse(&["run", "android", "--reload"]).is_err());
        assert!(parse(&["run", "--preview", "line\nbreak"]).is_err());
        assert!(parse(&["build", "--inspect"]).is_err());
        for flag in ["--reload", "--preview=row", "--inspect"] {
            assert!(parse(&["run", "--release", "--watch", flag]).is_err());
        }
        assert!(parse(&["run", "--release", "--watch"]).is_ok());
    }

    #[test]
    fn one_watch_session_survives_rebuilds_but_not_normal_builds() -> Result<()> {
        let options = Options::new(true, Some("buttons".into()), true)?;
        let settings = |options: &Options| {
            let mut cargo = Command::new("cargo");
            options.configure(&mut cargo);
            cargo
                .get_envs()
                .filter_map(|(key, value)| Some((key.to_owned(), value?.to_owned())))
                .collect::<Vec<_>>()
        };
        let initial = settings(&options);
        assert_eq!(initial.len(), 3);
        assert_eq!(initial, settings(&options));
        assert!(settings(&Options::default()).is_empty());
        Ok(())
    }
}

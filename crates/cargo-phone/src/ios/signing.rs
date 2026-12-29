use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

use anyhow::{Context, Result, bail, ensure};
use plist::{Dictionary, Value};
use serde::Deserialize;

use super::{Mode, Xcode};
use crate::{config::Extension, project::Project, shell};

const APP_ID: &str = "application-identifier";
const TEAM: &str = "com.apple.developer.team-identifier";
const KEYCHAIN: &str = "keychain-access-groups";
const DEBUG: &str = "get-task-allow";
const BETA: &str = "beta-reports-active";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Profile {
    #[serde(rename = "ExpirationDate")]
    expires: plist::Date,
    entitlements: Dictionary,
    #[serde(rename = "Platform", default)]
    platforms: Vec<String>,
    team_identifier: Vec<String>,
    application_identifier_prefix: Vec<String>,
    developer_certificates: Vec<Value>,
    provisioned_devices: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    provisions_all_devices: bool,
}

impl Profile {
    fn open(path: &Path) -> Result<Self> {
        let decoded = shell::command("security", ["cms", "-D", "-i"])
            .arg(path)
            .output()?;
        ensure!(
            decoded.status.success(),
            "could not decode the provisioning profile"
        );
        plist::from_bytes(&decoded.stdout)
            .map_err(|_| anyhow::anyhow!("invalid provisioning profile"))
    }

    fn app_id(&self) -> Option<(&str, &str)> {
        self.entitlements
            .get(APP_ID)
            .and_then(Value::as_string)
            .and_then(|full| full.split_once('.'))
    }

    fn is_usable(&self, id: &str) -> bool {
        self.app_id().is_some_and(|(prefix, allowed)| {
            self.application_identifier_prefix
                .iter()
                .any(|p| p == prefix)
                && matches_pattern(allowed, id)
        }) && SystemTime::from(self.expires) > SystemTime::now()
            && self.platforms.iter().any(|platform| platform == "iOS")
    }

    fn team(&self) -> Result<&str> {
        let team = self
            .entitlements
            .get(TEAM)
            .and_then(Value::as_string)
            .context("the profile has no team identifier")?;
        ensure!(
            !team.is_empty() && self.team_identifier == [team],
            "inconsistent profile team"
        );
        Ok(team)
    }

    fn identity(&self, identities: &[&str]) -> Result<String> {
        for certificate in &self.developer_certificates {
            let der = certificate
                .as_data()
                .context("invalid profile certificate")?;
            let mut digest = Command::new("/usr/bin/openssl")
                .args(["dgst", "-sha1", "-binary"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .context("starting openssl to identify the signing certificate")?;
            digest
                .stdin
                .take()
                .context("opening openssl input")?
                .write_all(der)?;
            let output = digest.wait_with_output()?;
            ensure!(
                output.status.success() && output.stdout.len() == 20,
                "reading certificate fingerprint"
            );
            let fingerprint: String = output
                .stdout
                .iter()
                .map(|byte| format!("{byte:02X}"))
                .collect();
            if identities
                .iter()
                .any(|hash| hash.eq_ignore_ascii_case(&fingerprint))
            {
                return Ok(fingerprint);
            }
        }
        bail!("no matching signing identity in the keychain is listed in the profile")
    }

    fn is_wildcard(&self) -> bool {
        self.app_id()
            .is_some_and(|(_, allowed)| allowed.ends_with('*'))
    }

    fn authorize(&self, id: &str, mode: Mode, requested: &Dictionary) -> Result<Dictionary> {
        ensure!(
            self.is_usable(id),
            "the iOS profile has expired or doesn't cover the bundle id"
        );
        let debug = self.entitlements.get(DEBUG).and_then(Value::as_boolean);
        match mode {
            Mode::Store => ensure!(
                debug == Some(false)
                    && self.entitlements.get(BETA).and_then(Value::as_boolean) == Some(true)
                    && self.provisioned_devices.is_none()
                    && !self.provisions_all_devices
                    && !self.is_wildcard(),
                "use an App Store profile, not development, Ad Hoc or Enterprise"
            ),
            Mode::Device => ensure!(
                debug == Some(true)
                    && self.provisioned_devices.is_some()
                    && !self.provisions_all_devices,
                "use a development profile to run on a device"
            ),
            Mode::Simulator => bail!("the simulator doesn't use provisioning profiles"),
        }
        let mut signed = self.entitlements_for(id);
        for (key, value) in requested {
            match signed.get_mut(key) {
                Some(Value::Array(groups)) if key == KEYCHAIN => {
                    for group in value
                        .as_array()
                        .context("expected an array of Keychain groups")?
                    {
                        ensure!(
                            group
                                .as_string()
                                .is_some_and(|name| !name.is_empty() && !name.contains('*')),
                            "use concrete Keychain groups"
                        );
                        if !groups.contains(group) {
                            groups.push(group.clone());
                        }
                    }
                }
                Some(required) => {
                    ensure!(required == value, "can't override `{key}` for this profile")
                }
                None => {
                    signed.insert(key.clone(), value.clone());
                }
            }
        }
        for (key, value) in &signed {
            ensure!(
                self.entitlements
                    .get(key)
                    .is_some_and(|grant| permits(grant, value)),
                "the profile doesn't allow the requested `{key}` entitlement"
            );
        }
        Ok(signed)
    }

    fn entitlements_for(&self, id: &str) -> Dictionary {
        let mut entitlements = Dictionary::new();
        let Some((prefix, _)) = self.app_id() else {
            return entitlements;
        };
        let app = Value::String(format!("{prefix}.{id}"));
        let mut groups = vec![app.clone()];
        if let Some(Value::Array(allowed)) = self.entitlements.get(KEYCHAIN)
            && allowed
                .iter()
                .any(|group| group.as_string() == Some("com.apple.token"))
        {
            groups.push("com.apple.token".into());
        }
        entitlements.insert(APP_ID.into(), app);
        entitlements.insert(KEYCHAIN.into(), groups.into());
        for key in [TEAM, DEBUG, BETA] {
            if let Some(value) = self.entitlements.get(key) {
                entitlements.insert(key.into(), value.clone());
            }
        }
        entitlements
    }
}

fn matches_pattern(pattern: &str, value: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(start) => value.starts_with(start),
        None => value == pattern,
    }
}

fn permits(grant: &Value, requested: &Value) -> bool {
    match (grant, requested) {
        (Value::String(pattern), Value::String(value)) => matches_pattern(pattern, value),
        (Value::Array(allowed), Value::Array(values)) => values
            .iter()
            .all(|value| allowed.iter().any(|item| permits(item, value))),
        (Value::String(pattern), Value::Array(values)) if pattern == "*" => {
            values.iter().all(|item| item.as_string().is_some())
        }
        (Value::Dictionary(allowed), Value::Dictionary(values)) => values
            .iter()
            .all(|(key, value)| allowed.get(key).is_some_and(|item| permits(item, value))),
        _ => grant == requested,
    }
}

fn identities<'a>(list: &'a str, mode: Mode, configured: Option<&str>) -> Vec<&'a str> {
    list.lines()
        .filter_map(|line| {
            let (_, entry) = line.split_once(") ")?;
            let (hash, name) = entry.trim().split_once(" \"")?;
            let hash = hash.trim_end();
            let name = name.strip_suffix('"')?;
            let (kind, _) = name.split_once(':')?;
            let fits = match mode {
                Mode::Device => matches!(kind, "Apple Development" | "iPhone Developer"),
                Mode::Store => matches!(kind, "Apple Distribution" | "iPhone Distribution"),
                Mode::Simulator => false,
            };
            (fits
                && hash.len() == 40
                && hash.bytes().all(|b| b.is_ascii_hexdigit())
                && configured.is_none_or(|wanted| {
                    wanted == name || wanted == kind || hash.eq_ignore_ascii_case(wanted)
                }))
            .then_some(hash)
        })
        .collect()
}

struct Signing {
    profile: PathBuf,
    team: String,
    identity: String,
    entitlements: Dictionary,
}

fn find_profile(
    project: &Project,
    extension: Option<&Extension>,
    mode: Mode,
    identities: &[&str],
    app_team: Option<&str>,
) -> Result<Signing> {
    let ios = &project.config.ios;
    let (id, configured) = match (mode, extension) {
        (Mode::Store, Some(ext)) => (&ext.id, &ext.store_profile),
        (Mode::Store, None) => (&project.config.id, &ios.store_profile),
        (_, Some(ext)) => (&ext.id, &ext.profile),
        (_, None) => (&project.config.id, &ios.profile),
    };
    let requested = super::entitlements(project, extension, mode)?;
    let prepare = |path: PathBuf, profile: &Profile| {
        let team = profile.team()?;
        ensure!(
            app_team.is_none_or(|app| team == app),
            "the app and extension need profiles from the same team"
        );
        Ok(Signing {
            profile: path,
            team: team.to_owned(),
            entitlements: profile.authorize(id, mode, &requested)?,
            identity: profile.identity(identities)?,
        })
    };
    if let Some(path) = configured {
        let path = project.dir.join(path);
        let profile = Profile::open(&path)?;
        return prepare(path, &profile);
    }
    let home = env::home_dir().context("finding the home folder")?;
    let mut candidates = Vec::new();
    for folder in [
        "Library/Developer/Xcode/UserData/Provisioning Profiles",
        "Library/MobileDevice/Provisioning Profiles",
    ] {
        for entry in fs::read_dir(home.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|kind| kind == "mobileprovision")
                && let Ok(profile) = Profile::open(&path)
                && let Ok(signing) = prepare(path, &profile)
            {
                candidates.push((
                    profile.is_wildcard(),
                    SystemTime::from(profile.expires),
                    signing,
                ));
            }
        }
    }
    let setting = if mode == Mode::Store {
        "store-profile"
    } else {
        "profile"
    };
    candidates.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(a.1.cmp(&b.1))
            .then(a.2.profile.cmp(&b.2.profile))
    });
    let Some((wildcard, _, choice)) = candidates.pop() else {
        bail!(
            "no installed iOS profile matches the bundle id, entitlements and signing identity; set `{setting}` explicitly to check a profile"
        );
    };
    ensure!(
        !candidates
            .iter()
            .any(|(wild, _, other)| *wild == wildcard && other.team != choice.team),
        "profiles from multiple teams match; set `{setting}` explicitly"
    );
    Ok(choice)
}

fn verify(bundle: &Path) -> Result<()> {
    let output = shell::command("codesign", ["--verify", "--deep", "--strict"])
        .arg(bundle)
        .output()?;
    ensure!(
        output.status.success(),
        "codesign could not verify the signed bundle"
    );
    Ok(())
}

pub(super) fn sign(
    project: &Project,
    bundle: &Path,
    extension: Option<&Extension>,
    mode: Mode,
) -> Result<()> {
    let mut command = shell::command("codesign", ["--force", "--timestamp=none", "--sign"]);
    if mode == Mode::Simulator {
        command.arg("-");
    } else {
        let id = extension.map_or(&project.config.id, |ext| &ext.id);
        let info = Value::from_file(bundle.join("Info.plist"))
            .context("reading the bundle's Info.plist")?;
        ensure!(
            info.as_dictionary()
                .and_then(|dict| dict.get("CFBundleIdentifier"))
                .and_then(Value::as_string)
                == Some(id),
            "the bundle identifier doesn't match the signing configuration"
        );
        let ios = &project.config.ios;
        let (configured, kind) = if mode == Mode::Store {
            (&ios.store_identity, "distribution")
        } else {
            (&ios.identity, "development")
        };
        let list = shell::command("security", ["find-identity", "-v", "-p", "codesigning"])
            .output()
            .context("looking up signing identities")?;
        ensure!(
            list.status.success(),
            "could not read signing identities from the keychain"
        );
        let names = String::from_utf8_lossy(&list.stdout);
        let available = identities(&names, mode, configured.as_deref());
        ensure!(
            !available.is_empty(),
            "no matching iOS {kind} signing identity found in the keychain"
        );
        let app = find_profile(project, None, mode, &available, None)?;
        let signing = if extension.is_some() {
            find_profile(project, extension, mode, &[&app.identity], Some(&app.team))?
        } else {
            app
        };
        let folder = project.output("ios").join("entitlements");
        fs::create_dir_all(&folder)?;
        let xml = folder.join(format!("{id}-{mode:?}.xcent"));
        Value::Dictionary(signing.entitlements)
            .to_file_xml(&xml)
            .context("writing signing entitlements")?;
        fs::copy(signing.profile, bundle.join("embedded.mobileprovision"))?;
        command.arg(signing.identity).arg("--entitlements").arg(xml);
    }
    let output = command.arg(bundle).output().context("starting codesign")?;
    ensure!(
        output.status.success(),
        "codesign failed for the {mode:?} bundle"
    );
    verify(bundle)
}

pub(super) fn export(project: &Project, bundle: &Path, _xcode: &Xcode) -> Result<PathBuf> {
    let ipa = bundle.with_extension("ipa");
    let staging = bundle.with_extension(format!("export-{}", std::process::id()));
    fs::create_dir(&staging).context("creating an empty IPA staging folder")?;
    let result = (|| -> Result<()> {
        let payload = staging.join("Payload");
        fs::create_dir(&payload)?;
        let app = payload.join(format!("{}.app", project.binary));
        let archive = staging.join("archive.ipa");
        shell::read(shell::command("ditto", ["--norsrc"]).arg(bundle).arg(&app))?;
        verify(&app)?;
        let mut zip = shell::command("ditto", ["-c", "-k", "--norsrc", "--keepParent"]);
        shell::read(zip.arg(payload).arg(&archive)).context("packaging the signed IPA")?;
        fs::rename(archive, &ipa)?;
        Ok(())
    })();
    let cleanup = fs::remove_dir_all(staging);
    result?;
    cleanup?;
    Ok(ipa)
}

pub(super) fn submit(xcode: &Xcode, ipa: &Path, upload: bool) -> Result<()> {
    ensure!(
        ipa.is_file() && ipa.extension().is_some_and(|ext| ext == "ipa"),
        "provide an existing .ipa to validate"
    );
    let required = |name| {
        env::var(name)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .with_context(|| format!("set `{name}` for App Store Connect"))
    };
    let key = required("APP_STORE_CONNECT_KEY_ID")?;
    let issuer = required("APP_STORE_CONNECT_ISSUER_ID")?;
    deliver(xcode, ipa, &key, &issuer, upload, |command| {
        let output = command.output().context("starting altool")?;
        ensure!(output.status.success(), "altool failed ({})", output.status);
        Ok(())
    })
}

fn deliver(
    xcode: &Xcode,
    ipa: &Path,
    key: &str,
    issuer: &str,
    upload: bool,
    mut run: impl FnMut(&mut Command) -> Result<()>,
) -> Result<()> {
    let mut altool = |action| {
        let mut command = xcode.xcrun(["altool", action]);
        command
            .arg(ipa)
            .args(["--api-key", key, "--api-issuer", issuer]);
        run(&mut command)
    };
    altool("--validate-app").context("validating the IPA with App Store Connect")?;
    if upload {
        altool("--upload-package").context("uploading the validated IPA to App Store Connect")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "com.example.app";

    #[test]
    fn upload_requires_an_explicit_request_and_successful_validation() {
        let xcode = Xcode {
            developer_dir: None,
        };
        for (upload, fail, expected) in [
            (false, false, vec!["--validate-app"]),
            (true, true, vec!["--validate-app"]),
            (true, false, vec!["--validate-app", "--upload-package"]),
        ] {
            let mut actions = Vec::new();
            let result = deliver(
                &xcode,
                Path::new("Test app.ipa"),
                "key",
                "issuer",
                upload,
                |command| {
                    assert_eq!(command.get_program(), "xcrun");
                    let args: Vec<_> = command.get_args().collect();
                    assert_eq!(args[0], "altool");
                    assert_eq!(
                        args[2..],
                        ["Test app.ipa", "--api-key", "key", "--api-issuer", "issuer"]
                    );
                    actions.push(args[1].to_string_lossy().into_owned());
                    ensure!(!fail, "validation failed");
                    Ok(())
                },
            );
            assert_eq!(result.is_err(), fail);
            assert_eq!(actions, expected);
        }
    }

    fn store_profile() -> Profile {
        let mut app = profile(ID);
        app.entitlements.insert(DEBUG.into(), false.into());
        app.entitlements.insert(BETA.into(), true.into());
        app.entitlements.insert(TEAM.into(), "TEAM123".into());
        app.entitlements
            .insert(KEYCHAIN.into(), vec!["TEAM123.*".into()].into());
        app
    }

    #[test]
    fn only_matching_valid_identities_of_the_right_kind_are_candidates() {
        let development = "1".repeat(40);
        let distribution = "2".repeat(40);
        let list = format!(
            "  1) {development} \"Apple Development: Test\"\n\
             2) {distribution} \"Apple Distribution: Test\"\n\
             3) {development} \"Apple Distribution: Other\" (CSSMERR_TP_CERT_EXPIRED)\n\
             2 valid identities found"
        );
        assert_eq!(
            identities(&list, Mode::Device, None),
            [development.as_str()]
        );
        for wanted in [
            "Apple Distribution",
            "Apple Distribution: Test",
            &distribution,
        ] {
            assert_eq!(
                identities(&list, Mode::Store, Some(wanted)),
                [distribution.as_str()]
            );
        }
        assert!(identities(&list, Mode::Store, Some(&development)).is_empty());
        assert!(identities(&list, Mode::Store, Some("Apple Distribution: Other")).is_empty());
        assert!(identities(&list, Mode::Device, Some("Apple Development: T")).is_empty());
    }

    #[test]
    fn a_legacy_app_id_prefix_is_not_the_signing_team() -> Result<()> {
        let mut app = store_profile();
        app.entitlements.insert(TEAM.into(), "OTHER".into());
        assert!(app.team().is_err());
        app.team_identifier = vec!["OTHER".into()];
        assert_eq!(app.team()?, "OTHER");
        let signed = app.authorize(ID, Mode::Store, &Dictionary::new())?;
        assert_eq!(signed[TEAM].as_string(), Some("OTHER"));
        assert_eq!(signed[APP_ID].as_string(), Some("TEAM123.com.example.app"));
        app.application_identifier_prefix = vec!["OTHER".into()];
        assert!(!app.is_usable(ID));
        Ok(())
    }

    #[test]
    fn profile_data_preserves_certificates_and_device_restrictions() -> Result<()> {
        let app = store_profile();
        let mut fields = Dictionary::new();
        fields.insert("ExpirationDate".into(), app.expires.into());
        fields.insert("Entitlements".into(), app.entitlements.into());
        fields.insert("Platform".into(), vec!["iOS".into()].into());
        fields.insert("TeamIdentifier".into(), vec!["TEAM123".into()].into());
        fields.insert(
            "ApplicationIdentifierPrefix".into(),
            vec!["TEAM123".into()].into(),
        );
        fields.insert(
            "DeveloperCertificates".into(),
            vec![Value::Data(vec![1, 2, 3])].into(),
        );
        fields.insert("ProvisionedDevices".into(), vec!["test".into()].into());
        let mut xml = Vec::new();
        Value::Dictionary(fields).to_writer_xml(&mut xml)?;
        let decoded: Profile = plist::from_bytes(&xml)?;
        assert_eq!(decoded.developer_certificates, [Value::Data(vec![1, 2, 3])]);
        assert!(decoded.provisioned_devices.is_some());
        assert!(
            decoded
                .authorize(ID, Mode::Store, &Dictionary::new())
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn rejects_development_adhoc_enterprise_and_non_store_profiles() {
        let mut app = store_profile();
        let valid = |app: &Profile, mode| app.authorize(ID, mode, &Dictionary::new()).is_ok();
        assert!(valid(&app, Mode::Store));
        assert!(!valid(&app, Mode::Device));
        app.provisioned_devices = Some(serde::de::IgnoredAny);
        assert!(!valid(&app, Mode::Store));
        app.provisioned_devices = None;
        app.provisions_all_devices = true;
        assert!(!valid(&app, Mode::Store));
        app.provisions_all_devices = false;
        app.entitlements.remove(BETA);
        assert!(!valid(&app, Mode::Store));
        app.entitlements.insert(DEBUG.into(), true.into());
        app.provisioned_devices = Some(serde::de::IgnoredAny);
        assert!(valid(&app, Mode::Device));
        assert!(!valid(&app, Mode::Store));
    }

    #[test]
    fn unused_grants_stay_in_the_profile() {
        let mut app = profile("*");
        app.entitlements
            .insert("aps-environment".into(), "development".into());
        assert!(
            !app.entitlements_for("com.example.app")
                .contains_key("aps-environment")
        );
    }

    #[test]
    fn keeps_the_private_keychain_and_checks_every_requested_grant() -> Result<()> {
        let mut app = store_profile();
        app.entitlements
            .insert("aps-environment".into(), "production".into());
        let groups = "com.apple.security.application-groups";
        app.entitlements.insert(
            groups.into(),
            vec!["group.one".into(), "group.two".into()].into(),
        );
        let mut request = Dictionary::new();
        request.insert(KEYCHAIN.into(), vec!["TEAM123.shared".into()].into());
        request.insert(groups.into(), vec!["group.one".into()].into());
        let signed = app.authorize(ID, Mode::Store, &request)?;
        assert_eq!(signed[groups], request[groups]);
        assert_eq!(
            signed[KEYCHAIN],
            Value::Array(vec![
                "TEAM123.com.example.app".into(),
                "TEAM123.shared".into()
            ])
        );
        assert!(!signed.contains_key("aps-environment"));
        for (key, value) in [
            ("aps-environment", "development".into()),
            ("unlisted", true.into()),
            (KEYCHAIN, Value::Array(vec!["OTHER.group".into()])),
            (KEYCHAIN, Value::Array(vec!["TEAM123.*".into()])),
            (
                groups,
                Value::Array(vec!["group.one".into(), "group.three".into()]),
            ),
            (TEAM, "OTHER".into()),
            (APP_ID, "TEAM123.other".into()),
            (DEBUG, true.into()),
        ] {
            let mut bad = request.clone();
            bad.insert(key.into(), value);
            assert!(app.authorize(ID, Mode::Store, &bad).is_err(), "{key}");
        }
        Ok(())
    }

    fn profile(allowed: &str) -> Profile {
        let mut entitlements = Dictionary::new();
        entitlements.insert(
            "application-identifier".into(),
            Value::String(format!("TEAM123.{allowed}")),
        );
        Profile {
            expires: (std::time::SystemTime::now() + std::time::Duration::from_secs(60)).into(),
            entitlements,
            platforms: vec!["iOS".into()],
            team_identifier: vec!["TEAM123".into()],
            application_identifier_prefix: vec!["TEAM123".into()],
            developer_certificates: vec![],
            provisioned_devices: None,
            provisions_all_devices: false,
        }
    }

    #[test]
    fn profiles_cover_exact_ids_and_wildcards() {
        assert!(profile("com.example.app").is_usable("com.example.app"));
        assert!(!profile("com.example.app").is_usable("com.example.app2"));
        assert!(profile("com.example.*").is_usable("com.example.app"));
        assert!(!profile("com.example.*").is_usable("org.example.app"));
        let mut wildcard = profile("*");
        wildcard.entitlements.insert(
            "keychain-access-groups".into(),
            Value::Array(vec!["TEAM123.*".into(), "com.apple.token".into()]),
        );
        let entitlements = wildcard.entitlements_for("com.example.app");
        assert_eq!(
            entitlements.get("keychain-access-groups"),
            Some(&Value::Array(vec![
                "TEAM123.com.example.app".into(),
                "com.apple.token".into()
            ])),
            "the app gets its own Keychain group instead of the whole team's"
        );
        assert_eq!(
            entitlements
                .get("application-identifier")
                .and_then(Value::as_string),
            Some("TEAM123.com.example.app")
        );
    }
}

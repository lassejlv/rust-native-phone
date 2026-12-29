use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail, ensure};
use plist::{Dictionary, Value};
use serde::Deserialize;

use crate::{BuildArgs, config::Extension, project::Project, project::add_target, shell};
use bundle::entitlements;

mod bundle;
mod signing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Simulator,
    Device,
    Store,
}

impl Mode {
    fn sdk(self) -> &'static str {
        match self {
            Self::Simulator => "iphonesimulator",
            Self::Device | Self::Store => "iphoneos",
        }
    }
}

mod activity;

/// Xcode's tools, even when `xcode-select` points somewhere else.
#[derive(Debug)]
pub(crate) struct Xcode {
    developer_dir: Option<PathBuf>,
}

/// A simulator from `simctl list`.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Simulator {
    pub name: String,
    pub udid: String,
    pub state: String,
}

impl Xcode {
    pub(crate) fn find() -> Result<Self> {
        if cfg!(not(target_os = "macos")) {
            bail!("building for iOS needs a Mac with Xcode");
        }
        let works = |xcode: &Self| xcode.sdk_path("iphonesimulator").is_ok();
        let selected = Self {
            developer_dir: None,
        };
        if works(&selected) {
            return Ok(selected);
        }
        let mut installed: Vec<PathBuf> = fs::read_dir("/Applications")
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("Xcode") && name.ends_with(".app")
            })
            .map(|path| path.join("Contents/Developer"))
            .collect();
        installed.sort();
        installed
            .into_iter()
            .map(|path| Self {
                developer_dir: Some(path),
            })
            .find(works)
            .context("Xcode isn't installed; get it from the App Store and open it once")
    }

    fn xcrun<I, S>(&self, arguments: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<std::ffi::OsStr>,
    {
        let mut command = shell::command("xcrun", arguments);
        self.select(&mut command);
        command
    }

    fn select(&self, command: &mut Command) {
        if let Some(path) = &self.developer_dir {
            command.env("DEVELOPER_DIR", path);
        }
    }

    fn sdk_path(&self, sdk: &str) -> Result<String> {
        shell::read(&mut self.xcrun(["--sdk", sdk, "--show-sdk-path"]))
    }

    pub(crate) fn sdk_version(&self) -> Result<String> {
        shell::read(&mut self.xcrun(["--sdk", "iphoneos", "--show-sdk-version"]))
    }

    /// Simulators that can start, from the oldest iOS to the newest.
    pub(crate) fn simulators(&self) -> Result<Vec<Simulator>> {
        #[derive(Deserialize)]
        struct List {
            devices: std::collections::BTreeMap<String, Vec<Simulator>>,
        }
        let json =
            shell::read(&mut self.xcrun(["simctl", "list", "devices", "available", "--json"]))?;
        let list: List = serde_json::from_str(&json).context("reading the simulator list")?;
        Ok(list
            .devices
            .into_iter()
            .filter(|(runtime, _)| runtime.contains("iOS"))
            .flat_map(|(_, simulators)| simulators)
            .collect())
    }

    pub(crate) fn has_running_simulator(&self) -> bool {
        self.simulators()
            .is_ok_and(|all| all.iter().any(|simulator| simulator.state == "Booted"))
    }
}

/// Build an app bundle and return its path.
pub(crate) fn build(project: &Project, args: &BuildArgs) -> Result<PathBuf> {
    let xcode = Xcode::find()?;
    let mode = if args.device {
        Mode::Device
    } else {
        Mode::Simulator
    };
    build_bundle(project, args, &xcode, mode, true)
}

pub(crate) fn export(project: &Project, check: bool) -> Result<PathBuf> {
    let xcode = Xcode::find()?;
    let args = BuildArgs {
        devtools: Default::default(),
        release: true,
        device: true,
        package: None,
    };
    let bundle = build_bundle(project, &args, &xcode, Mode::Store, !check)?;
    if check {
        eprintln!("Built an unsigned device bundle. No IPA was created or submitted.");
        return Ok(bundle);
    }
    signing::export(project, &bundle)
}

pub(crate) fn submit(ipa: &Path, upload: bool) -> Result<()> {
    signing::submit(&Xcode::find()?, ipa, upload)
}

fn build_bundle(
    project: &Project,
    args: &BuildArgs,
    xcode: &Xcode,
    mode: Mode,
    sign: bool,
) -> Result<PathBuf> {
    let triple = match (args.device, env::consts::ARCH) {
        (true, _) => "aarch64-apple-ios",
        (false, "x86_64") => "x86_64-apple-ios",
        (false, _) => "aarch64-apple-ios-sim",
    };
    let place = mode.sdk();
    add_target(triple)?;
    let mut cargo = project.cargo("rustc", triple);
    args.devtools.configure(&mut cargo);
    if args.release {
        cargo.arg("--release");
    }
    let mut flags = activity::link(project, xcode, place, triple, args)?;
    if !args.device {
        for (section, file) in simulated_entitlements(project, xcode, None)? {
            flags.push(format!(
                "-Clink-arg=-Wl,-sectcreate,__TEXT,{section},{}",
                file.display()
            ));
        }
    }
    if !flags.is_empty() {
        cargo.arg("--").args(flags);
    }
    cargo
        .env("IPHONEOS_DEPLOYMENT_TARGET", &project.config.ios.minimum)
        .env("SDKROOT", xcode.sdk_path(place)?);
    xcode.select(&mut cargo);
    shell::run(&mut cargo)?;

    let folder = if mode == Mode::Store {
        "app-store".into()
    } else {
        format!("{}-{place}", args.profile())
    };
    let bundle = project
        .output("ios")
        .join(folder)
        .join(format!("{}.app", project.binary));
    if bundle.exists() {
        fs::remove_dir_all(&bundle)?;
    }
    fs::create_dir_all(&bundle)?;
    let compiled = project
        .target
        .join(triple)
        .join(args.profile())
        .join(&project.binary);
    fs::copy(&compiled, bundle.join(&project.binary))
        .with_context(|| format!("copying {}", compiled.display()))?;
    if let Some(assets) = &project.config.assets {
        bundle::copy(&project.dir.join(assets), &bundle.join("assets"))?;
    }
    bundle::resources(
        &project.dir,
        &project.config.ios.resources,
        &bundle,
        &project.binary,
    )?;
    let mut info = info_plist(project, mode, xcode)?;
    bundle::catalog(project, xcode, mode, &bundle, &mut info)?;
    Value::Dictionary(info.clone())
        .to_file_xml(bundle.join("Info.plist"))
        .context("writing Info.plist")?;
    for extension in &project.config.ios.extensions {
        let plugin = bundle::compile_extension(project, xcode, mode, &bundle, &info, extension)?;
        if sign {
            signing::sign(project, &plugin, Some(extension), mode)?;
        }
    }
    if sign {
        signing::sign(project, &bundle, None, mode)?;
    }
    Ok(bundle)
}

/// Linker arguments that give a simulator app its own Keychain.
///
/// Simulators read entitlements from the program itself instead of its signature.
fn simulated_entitlements(
    project: &Project,
    xcode: &Xcode,
    extension: Option<&Extension>,
) -> Result<[(&'static str, PathBuf); 2]> {
    /// Stands in for the team that signs apps for real phones.
    const TEAM: &str = "SIMULATOR0";
    let id = extension.map_or(&project.config.id, |ext| &ext.id);
    let app = Value::String(format!("{TEAM}.{id}"));
    let mut entitlements = entitlements(project, extension, Mode::Simulator)?;
    entitlements.insert("application-identifier".into(), app.clone());
    if !entitlements.contains_key("keychain-access-groups") {
        entitlements.insert("keychain-access-groups".into(), Value::Array(vec![app]));
    }

    let folder = project.output("ios").join("entitlements");
    fs::create_dir_all(&folder)?;
    let xml = folder.join(format!("{id}.xcent"));
    let der = xml.with_extension("xcent.der");
    Value::Dictionary(entitlements)
        .to_file_xml(&xml)
        .context("writing the entitlements")?;
    let mut convert = xcode.xcrun(["derq", "query", "-f", "xml", "--raw", "-i"]);
    shell::read(convert.arg(&xml).arg("-o").arg(&der))?;
    Ok([("__entitlements", xml), ("__ents_der", der)])
}

fn info_plist(project: &Project, mode: Mode, xcode: &Xcode) -> Result<Dictionary> {
    let config = &project.config;
    let text = |value: &str| Value::String(value.to_owned());
    let platform = if mode == Mode::Simulator {
        "iPhoneSimulator"
    } else {
        "iPhoneOS"
    };
    let sdk_name = mode.sdk();
    let sdk = shell::read(&mut xcode.xcrun(["--sdk", sdk_name, "--show-sdk-version"]))?;
    let sdk_build = shell::read(&mut xcode.xcrun(["--sdk", sdk_name, "--show-sdk-build-version"]))?;
    let version = shell::read(&mut xcode.xcrun(["xcodebuild", "-version"]))?;
    let (xcode_version, xcode_build) = xcode_fields(&version)?;
    let mut scenes = Dictionary::new();
    scenes.insert("UIApplicationSupportsMultipleScenes".into(), false.into());

    let mut info = Dictionary::new();
    info.insert("CFBundleIdentifier".into(), text(&config.id));
    info.insert("CFBundleName".into(), text(project.name()));
    info.insert("CFBundleDisplayName".into(), text(project.name()));
    info.insert("CFBundleExecutable".into(), text(&project.binary));
    info.insert("CFBundlePackageType".into(), text("APPL"));
    info.insert("CFBundleInfoDictionaryVersion".into(), text("6.0"));
    info.insert("CFBundleDevelopmentRegion".into(), text("en"));
    info.insert("CFBundleShortVersionString".into(), text(&project.version));
    info.insert("CFBundleVersion".into(), text(&config.build.to_string()));
    info.insert(
        "CFBundleSupportedPlatforms".into(),
        Value::Array(vec![text(platform)]),
    );
    info.insert("DTPlatformName".into(), text(sdk_name));
    info.insert(
        "DTCompiler".into(),
        text("com.apple.compilers.llvm.clang.1_0"),
    );
    info.insert("DTPlatformBuild".into(), text(&sdk_build));
    info.insert("DTPlatformVersion".into(), text(&sdk));
    info.insert("DTSDKBuild".into(), text(&sdk_build));
    info.insert("DTXcode".into(), text(&xcode_version));
    info.insert("DTXcodeBuild".into(), text(xcode_build));
    info.insert(
        "BuildMachineOSBuild".into(),
        text(&shell::read(&mut shell::command(
            "sw_vers",
            ["-buildVersion"],
        ))?),
    );
    info.insert("DTSDKName".into(), text(&format!("{sdk_name}{sdk}")));
    info.insert("LSRequiresIPhoneOS".into(), true.into());
    info.insert("MinimumOSVersion".into(), text(&config.ios.minimum));
    info.insert(
        "UIDeviceFamily".into(),
        Value::Array(vec![1.into(), 2.into()]),
    );
    info.insert("UILaunchScreen".into(), Dictionary::new().into());
    info.insert("UIApplicationSceneManifest".into(), scenes.into());
    info.insert(
        "UISupportedInterfaceOrientations".into(),
        Value::Array(
            [
                "UIInterfaceOrientationPortrait",
                "UIInterfaceOrientationPortraitUpsideDown",
                "UIInterfaceOrientationLandscapeLeft",
                "UIInterfaceOrientationLandscapeRight",
            ]
            .map(text)
            .to_vec(),
        ),
    );
    if let Some(scheme) = &config.scheme {
        let mut links = Dictionary::new();
        links.insert("CFBundleURLName".into(), text(&config.id));
        links.insert(
            "CFBundleURLSchemes".into(),
            Value::Array(vec![text(scheme)]),
        );
        info.insert("CFBundleURLTypes".into(), Value::Array(vec![links.into()]));
    }
    if let Some(accent) = &config.accent {
        let (light, dark) = accent.colors()?;
        info.insert("RNPAccentLight".into(), text(&format!("{light:06x}")));
        info.insert("RNPAccentDark".into(), text(&format!("{dark:06x}")));
    }
    for key in [
        "CFBundleIdentifier",
        "CFBundleExecutable",
        "CFBundlePackageType",
        "RNPAPNsEnvironment",
    ] {
        ensure!(
            !config.ios.info_plist.contains_key(key),
            "`{key}` is set by cargo phone"
        );
    }
    bundle::merge(&mut info, &config.ios.info_plist)?;
    if config.background_jobs {
        background_job_plist(&mut info, &config.id)?;
    }
    if let Some(env) = entitlements(project, None, mode)?.get("aps-environment") {
        info.insert("RNPAPNsEnvironment".into(), env.clone());
    }
    if config.ios.live_activity.is_some() {
        info.insert("NSSupportsLiveActivities".into(), true.into());
    }
    Ok(info)
}

fn background_job_plist(info: &mut Dictionary, id: &str) -> Result<()> {
    let identifier = format!("{id}.rnp.refresh");
    for (key, entry) in [
        ("UIBackgroundModes", "fetch"),
        ("BGTaskSchedulerPermittedIdentifiers", identifier.as_str()),
    ] {
        if !info.contains_key(key) {
            info.insert(key.into(), Value::Array(Vec::new()));
        }
        let list = info
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .with_context(|| format!("`{key}` must be an array"))?;
        if !list.iter().any(|value| value.as_string() == Some(entry)) {
            list.push(entry.into());
        }
    }
    info.insert("RNPBackgroundJobIdentifier".into(), identifier.into());
    Ok(())
}

fn xcode_fields(version: &str) -> Result<(String, &str)> {
    let mut lines = version.lines();
    let mut parts = lines
        .next()
        .and_then(|line| line.strip_prefix("Xcode "))
        .context("reading Xcode version")?
        .split('.');
    let major: u32 = parts.next().unwrap_or_default().parse()?;
    let minor: u32 = parts.next().unwrap_or("0").parse()?;
    let patch: u32 = parts.next().unwrap_or("0").parse()?;
    let build = lines
        .next()
        .and_then(|line| line.strip_prefix("Build version "))
        .context("reading Xcode build number")?;
    Ok((format!("{major:02}{minor}{patch}"), build))
}

/// Build the app. The command that comes back opens it and shows what it prints.
///
/// The simulator only comes to the front if the app wasn't opened before, so it doesn't cover the
/// editor after every change.
pub(crate) fn open(
    project: &Project,
    args: &BuildArgs,
    on: Option<&str>,
    again: bool,
) -> Result<Command> {
    if args.device {
        return open_on_device(project, args, on);
    }
    let xcode = Xcode::find()?;
    let simulator = choose(xcode.simulators()?, on)?;
    let bundle = build(project, args)?;
    if simulator.state != "Booted" {
        shell::run(&mut xcode.xcrun(["simctl", "boot", &simulator.udid]))?;
    }
    if !again {
        let mut show = shell::command("open", ["-a", "Simulator"]);
        xcode.select(&mut show);
        shell::run(&mut show)?;
    }
    shell::run(&mut xcode.xcrun(["simctl", "bootstatus", &simulator.udid]))?;
    let mut install = xcode.xcrun(["simctl", "install", &simulator.udid]);
    shell::run(install.arg(&bundle))?;
    println!("Opening {} on {}", project.name(), simulator.name);
    Ok(xcode.xcrun([
        "simctl",
        "launch",
        "--console-pty",
        "--terminate-running-process",
        &simulator.udid,
        &project.config.id,
    ]))
}

fn choose(simulators: Vec<Simulator>, on: Option<&str>) -> Result<Simulator> {
    if let Some(wanted) = on {
        return simulators
            .into_iter()
            .rev()
            .find(|simulator| simulator.name == wanted || simulator.udid == wanted)
            .with_context(|| format!("no simulator is called `{wanted}`"));
    }
    let running = simulators
        .iter()
        .find(|simulator| simulator.state == "Booted")
        .cloned();
    running
        .or_else(|| {
            simulators
                .into_iter()
                .rev()
                .find(|simulator| simulator.name.starts_with("iPhone"))
        })
        .context("there is no simulator yet; run `xcodebuild -downloadPlatform iOS`")
}

fn open_on_device(project: &Project, args: &BuildArgs, on: Option<&str>) -> Result<Command> {
    let xcode = Xcode::find()?;
    let device = on.context("say which iPhone with `--on`; `cargo phone devices` lists them")?;
    let bundle = build(project, args)?;
    let mut install = xcode.xcrun(["devicectl", "device", "install", "app", "--device", device]);
    shell::run(install.arg(&bundle))?;
    Ok(xcode.xcrun([
        "devicectl",
        "device",
        "process",
        "launch",
        "--console",
        "--terminate-existing",
        "--device",
        device,
        &project.config.id,
    ]))
}

/// List real iPhones the way Apple's own tool does.
pub(crate) fn print_devices(xcode: &Xcode) {
    if let Ok(simulators) = xcode.simulators() {
        for simulator in simulators {
            println!("ios      simulator  {}  {}", simulator.udid, simulator.name);
        }
    }
    if let Ok(list) = shell::read(&mut xcode.xcrun(["devicectl", "list", "devices"])) {
        for line in list.lines().skip(2) {
            println!("ios      iphone     {line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registering_refresh_preserves_existing_background_modes_and_identifiers() -> Result<()> {
        let mut info = Dictionary::new();
        info.insert(
            "UIBackgroundModes".into(),
            Value::Array(vec!["remote-notification".into()]),
        );
        info.insert(
            "BGTaskSchedulerPermittedIdentifiers".into(),
            Value::Array(vec!["com.example.other".into()]),
        );
        background_job_plist(&mut info, "com.example.app")?;
        background_job_plist(&mut info, "com.example.app")?;
        assert_eq!(
            info["UIBackgroundModes"],
            Value::Array(vec!["remote-notification".into(), "fetch".into()])
        );
        assert_eq!(
            info["BGTaskSchedulerPermittedIdentifiers"],
            Value::Array(vec![
                "com.example.other".into(),
                "com.example.app.rnp.refresh".into()
            ])
        );
        assert_eq!(
            info["RNPBackgroundJobIdentifier"].as_string(),
            Some("com.example.app.rnp.refresh")
        );
        info.insert("UIBackgroundModes".into(), "invalid".into());
        assert!(background_job_plist(&mut info, "com.example.app").is_err());
        Ok(())
    }

    #[test]
    fn embeds_the_xcode_version_and_build_in_store_format() -> Result<()> {
        assert_eq!(
            xcode_fields("Xcode 27.2\nBuild version 27B52")?,
            ("2720".into(), "27B52")
        );
        assert_eq!(
            xcode_fields("Xcode 16.4.1\nBuild version 16F6")?,
            ("1641".into(), "16F6")
        );
        assert!(xcode_fields("unknown").is_err());
        Ok(())
    }

    #[test]
    fn universal_links_extend_only_the_apps_associated_domains() -> Result<()> {
        let mut project = Project {
            icons: Default::default(),
            package: "notes".into(),
            version: "1.0".into(),
            binary: "notes".into(),
            dir: ".".into(),
            target: "target".into(),
            android_backend: None,
            sources: Vec::new(),
            config: crate::config::Config::parse(
                &serde_json::json!({"phone": {
                    "id": "com.example.notes",
                    "https-links": [
                        "https://notes.example.org/tasks/*",
                        "https://notes.example.org/about",
                        "https://help.example.org/*"
                    ],
                    "ios": {
                        "device-entitlements": {
                            "com.apple.developer.associated-domains": [
                                "webcredentials:notes.example.org",
                                "applinks:help.example.org"
                            ]
                        },
                        "extensions": [{"name":"Widget","id":"com.example.notes.widget","folder":"widget"}]
                    }
                }}),
                "notes",
            )?,
        };
        let key = "com.apple.developer.associated-domains";
        for mode in [Mode::Store, Mode::Simulator] {
            assert_eq!(
                entitlements(&project, None, mode)?[key],
                Value::Array(vec![
                    "applinks:notes.example.org".into(),
                    "applinks:help.example.org".into()
                ])
            );
        }
        let device = entitlements(&project, None, Mode::Device)?;
        let domains = device[key].as_array().unwrap();
        assert_eq!(domains.len(), 3);
        assert!(domains.contains(&"webcredentials:notes.example.org".into()));
        assert!(domains.contains(&"applinks:notes.example.org".into()));
        let ext = &project.config.ios.extensions[0];
        assert!(!entitlements(&project, Some(ext), Mode::Store)?.contains_key(key));
        project
            .config
            .ios
            .device_entitlements
            .insert(key.into(), true.into());
        assert!(entitlements(&project, None, Mode::Device).is_err());
        project.config.https_links.clear();
        assert!(!entitlements(&project, None, Mode::Store)?.contains_key(key));
        Ok(())
    }

    #[test]
    fn selects_entitlements_for_each_destination() -> Result<()> {
        let project = Project {
            icons: Default::default(),
            package: "notes".into(),
            version: "1.0.0".into(),
            binary: "notes".into(),
            dir: ".".into(),
            target: "target".into(),
            android_backend: None,
            sources: Vec::new(),
            config: serde_json::from_value(serde_json::json!({
                "id": "com.example.notes",
                "ios": {
                    "entitlements": {
                        "aps-environment": "auto",
                        "com.apple.developer.applesignin": ["Default"]
                    },
                    "simulator-entitlements": {"test": true},
                    "device-entitlements": {"test": false},
                    "extensions": [{
                        "name": "NotesWidget",
                        "id": "com.example.notes.widget",
                        "folder": "widget"
                    }]
                }
            }))?,
        };
        let simulated = entitlements(&project, None, Mode::Simulator)?;
        let development = entitlements(&project, None, Mode::Device)?;
        let store = entitlements(&project, None, Mode::Store)?;
        assert_eq!(simulated["test"].as_boolean(), Some(true));
        assert_eq!(development["test"].as_boolean(), Some(false));
        assert!(!store.contains_key("test"));
        assert_eq!(
            development["aps-environment"].as_string(),
            Some("development")
        );
        assert_eq!(store["aps-environment"].as_string(), Some("production"));
        assert_eq!(
            store["com.apple.developer.applesignin"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let ext = &project.config.ios.extensions[0];
        assert!(!entitlements(&project, Some(ext), Mode::Store)?.contains_key("aps-environment"));
        Ok(())
    }

    fn simulator(name: &str, state: &str) -> Simulator {
        Simulator {
            name: name.to_owned(),
            udid: format!("id-of-{name}"),
            state: state.to_owned(),
        }
    }

    #[test]
    fn prefers_a_running_simulator_then_the_newest_iphone() -> Result<()> {
        let stopped = || {
            vec![
                simulator("iPhone 16", "Shutdown"),
                simulator("iPhone 18 Pro", "Shutdown"),
                simulator("iPad Pro", "Shutdown"),
            ]
        };
        assert_eq!(choose(stopped(), None)?.name, "iPhone 18 Pro");
        let mut running = stopped();
        running[2].state = "Booted".into();
        assert_eq!(choose(running, None)?.name, "iPad Pro");
        assert_eq!(choose(stopped(), Some("iPhone 16"))?.name, "iPhone 16");
        assert!(choose(stopped(), Some("iPhone 4")).is_err());
        Ok(())
    }
}

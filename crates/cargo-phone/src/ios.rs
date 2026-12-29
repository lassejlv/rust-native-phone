use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, anyhow, bail};
use plist::{Dictionary, Value};
use serde::Deserialize;

use crate::{BuildArgs, icon::AppIcon, project::Project, project::add_target, shell};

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
    let triple = match (args.device, env::consts::ARCH) {
        (true, _) => "aarch64-apple-ios",
        (false, "x86_64") => "x86_64-apple-ios",
        (false, _) => "aarch64-apple-ios-sim",
    };
    let place = if args.device {
        "iphoneos"
    } else {
        "iphonesimulator"
    };
    add_target(triple)?;
    let mut cargo = project.cargo("rustc", triple);
    if args.release {
        cargo.arg("--release");
    }
    let mut flags = activity::link(project, &xcode, place, triple, args)?;
    if !args.device {
        flags.extend(simulated_entitlements(project, &xcode)?);
    }
    if !flags.is_empty() {
        cargo.arg("--").args(flags);
    }
    cargo
        .env("IPHONEOS_DEPLOYMENT_TARGET", &project.config.ios.minimum)
        .env("SDKROOT", xcode.sdk_path(place)?);
    xcode.select(&mut cargo);
    shell::run(&mut cargo)?;

    let bundle = project
        .output("ios")
        .join(format!("{}-{place}", args.profile()))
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
        copy_folder(&project.dir.join(assets), &bundle.join("assets"))?;
    }
    let mut info = info_plist(project, args.device, &xcode.sdk_version()?)?;
    if let Some(icon) = &project.config.icon {
        add_icon(&AppIcon::open(&project.dir.join(icon))?, &bundle, &mut info)?;
    }
    Value::Dictionary(info)
        .to_file_xml(bundle.join("Info.plist"))
        .context("writing Info.plist")?;

    if args.device {
        sign_for_device(project, &bundle)?;
    } else {
        let mut sign = shell::command("codesign", ["--force", "--sign", "-"]);
        shell::read(sign.arg(&bundle))?;
    }
    Ok(bundle)
}

/// Linker arguments that give a simulator app its own Keychain.
///
/// Simulators read entitlements from the program itself instead of its signature.
fn simulated_entitlements(project: &Project, xcode: &Xcode) -> Result<Vec<String>> {
    /// Stands in for the team that signs apps for real phones.
    const TEAM: &str = "SIMULATOR0";
    let app = Value::String(format!("{TEAM}.{}", project.config.id));
    let mut entitlements = Dictionary::new();
    entitlements.insert("application-identifier".into(), app.clone());
    entitlements.insert("keychain-access-groups".into(), Value::Array(vec![app]));

    let folder = project.output("ios").join("entitlements");
    fs::create_dir_all(&folder)?;
    let xml = folder.join(format!("{}.xcent", project.config.id));
    let der = xml.with_extension("xcent.der");
    Value::Dictionary(entitlements)
        .to_file_xml(&xml)
        .context("writing the entitlements")?;
    let mut convert = xcode.xcrun(["derq", "query", "-f", "xml", "--raw", "-i"]);
    shell::read(convert.arg(&xml).arg("-o").arg(&der))?;
    Ok([("__entitlements", xml), ("__ents_der", der)]
        .into_iter()
        .flat_map(|(section, file)| {
            let file = file.display();
            [
                "-C".to_owned(),
                format!("link-arg=-Wl,-sectcreate,__TEXT,{section},{file}"),
            ]
        })
        .collect())
}

fn info_plist(project: &Project, device: bool, sdk: &str) -> Result<Dictionary> {
    let config = &project.config;
    let text = |value: &str| Value::String(value.to_owned());
    let (platform, sdk_name) = if device {
        ("iPhoneOS", "iphoneos")
    } else {
        ("iPhoneSimulator", "iphonesimulator")
    };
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
    for (key, value) in &config.ios.info_plist {
        let value = plist::to_value(value).with_context(|| format!("converting `{key}`"))?;
        info.insert(key.clone(), value);
    }
    if config.ios.live_activity.is_some() {
        info.insert("NSSupportsLiveActivities".into(), true.into());
    }
    Ok(info)
}

fn add_icon(icon: &AppIcon, bundle: &Path, info: &mut Dictionary) -> Result<()> {
    for (file, size) in [
        ("AppIcon60x60@2x.png", 120),
        ("AppIcon60x60@3x.png", 180),
        ("AppIcon76x76@2x~ipad.png", 152),
        ("AppIcon83.5x83.5@2x~ipad.png", 167),
    ] {
        icon.save(size, &bundle.join(file))?;
    }
    for (key, files) in [
        ("CFBundleIcons", &["AppIcon60x60"][..]),
        (
            "CFBundleIcons~ipad",
            &["AppIcon60x60", "AppIcon76x76", "AppIcon83.5x83.5"][..],
        ),
    ] {
        let files = files
            .iter()
            .map(|file| Value::String((*file).to_owned()))
            .collect();
        let mut primary = Dictionary::new();
        primary.insert("CFBundleIconFiles".into(), Value::Array(files));
        primary.insert("CFBundleIconName".into(), Value::String("AppIcon".into()));
        let mut icons = Dictionary::new();
        icons.insert("CFBundlePrimaryIcon".into(), primary.into());
        info.insert(key.into(), icons.into());
    }
    Ok(())
}

fn copy_folder(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    let entries = fs::read_dir(from).with_context(|| format!("reading {}", from.display()))?;
    for entry in entries {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// What a provisioning profile allows.
#[derive(Debug, Deserialize)]
struct Profile {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "ExpirationDate")]
    expires: plist::Date,
    #[serde(rename = "Entitlements")]
    entitlements: Dictionary,
    #[serde(rename = "Platform", default)]
    platforms: Vec<String>,
}

impl Profile {
    fn open(path: &Path) -> Result<Self> {
        let decoded = shell::read(shell::command("security", ["cms", "-D", "-i"]).arg(path))?;
        plist::from_bytes(decoded.as_bytes())
            .with_context(|| format!("reading the profile {}", path.display()))
    }

    /// The part of the app id the profile covers, without the team in front.
    fn covers(&self, id: &str) -> bool {
        let Some(allowed) = self
            .entitlements
            .get("application-identifier")
            .and_then(Value::as_string)
            .and_then(|full| full.split_once('.'))
            .map(|(_, allowed)| allowed)
        else {
            return false;
        };
        match allowed.strip_suffix('*') {
            Some(start) => id.starts_with(start),
            None => id == allowed,
        }
    }

    fn is_usable(&self, id: &str) -> bool {
        let now = std::time::SystemTime::now();
        self.covers(id)
            && std::time::SystemTime::from(self.expires) > now
            && self.platforms.iter().any(|platform| platform == "iOS")
    }

    /// Whether it is for running on your own phones instead of uploading to the App Store.
    fn is_for_development(&self) -> bool {
        self.entitlements
            .get("get-task-allow")
            .and_then(Value::as_boolean)
            .unwrap_or(false)
    }

    fn is_wildcard(&self) -> bool {
        self.entitlements
            .get("application-identifier")
            .and_then(Value::as_string)
            .is_some_and(|allowed| allowed.ends_with('*'))
    }

    /// The entitlements with the app's own id instead of a wildcard.
    fn entitlements_for(&self, id: &str) -> Dictionary {
        let mut entitlements = self.entitlements.clone();
        let team = self
            .entitlements
            .get("application-identifier")
            .and_then(Value::as_string)
            .and_then(|full| full.split_once('.'))
            .map(|(team, _)| team);
        let Some(team) = team else {
            return entitlements;
        };
        let full = Value::String(format!("{team}.{id}"));
        entitlements.insert("application-identifier".into(), full.clone());
        if let Some(Value::Array(groups)) = entitlements.get_mut("keychain-access-groups") {
            for group in groups {
                if *group == Value::String(format!("{team}.*")) {
                    *group = full.clone();
                }
            }
        }
        entitlements
    }
}

fn find_profile(project: &Project) -> Result<(PathBuf, Profile)> {
    let id = &project.config.id;
    if let Some(path) = &project.config.ios.profile {
        let path = project.dir.join(path);
        let profile = Profile::open(&path)?;
        if !profile.is_usable(id) {
            bail!(
                "the profile `{}` has expired or isn't for `{id}`",
                profile.name
            );
        }
        return Ok((path, profile));
    }
    let home = env::home_dir().context("finding the home folder")?;
    [
        "Library/Developer/Xcode/UserData/Provisioning Profiles",
        "Library/MobileDevice/Provisioning Profiles",
    ]
    .iter()
    .flat_map(|folder| {
        fs::read_dir(home.join(folder))
            .into_iter()
            .flatten()
            .flatten()
    })
    .map(|entry| entry.path())
    .filter(|path| {
        path.extension()
            .is_some_and(|kind| kind == "mobileprovision")
    })
    .filter_map(|path| Profile::open(&path).ok().map(|profile| (path, profile)))
    .filter(|(_, profile)| profile.is_usable(id) && profile.is_for_development())
    .max_by_key(|(_, profile)| !profile.is_wildcard())
    .ok_or_else(|| {
        anyhow!(
            "no development profile fits `{id}`; make one in Xcode or on developer.apple.com, \
             or set `profile` under [package.metadata.phone.ios]"
        )
    })
}

fn sign_for_device(project: &Project, bundle: &Path) -> Result<()> {
    let (path, profile) = find_profile(project)?;
    fs::copy(&path, bundle.join("embedded.mobileprovision"))?;
    let entitlements = bundle.with_extension("entitlements");
    Value::Dictionary(profile.entitlements_for(&project.config.id))
        .to_file_xml(&entitlements)
        .context("writing the entitlements")?;
    let identity = project
        .config
        .ios
        .identity
        .as_deref()
        .unwrap_or("Apple Development");
    let mut sign = shell::command(
        "codesign",
        ["--force", "--sign", identity, "--entitlements"],
    );
    sign.arg(&entitlements).arg(bundle);
    shell::run(&mut sign)
}

/// Build the app, open it and show what it prints until it closes.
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

    fn profile(allowed: &str) -> Profile {
        let mut entitlements = Dictionary::new();
        entitlements.insert(
            "application-identifier".into(),
            Value::String(format!("TEAM123.{allowed}")),
        );
        Profile {
            name: "Test".into(),
            expires: (std::time::SystemTime::now() + std::time::Duration::from_secs(60)).into(),
            entitlements,
            platforms: vec!["iOS".into()],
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

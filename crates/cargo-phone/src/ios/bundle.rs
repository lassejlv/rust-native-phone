use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use plist::{Dictionary, Value};
use serde_json::json;

use super::{Mode, Xcode, simulated_entitlements};
use crate::{
    config::{Extension, Plist},
    project::Project,
    shell,
};

pub(super) fn entitlements(
    project: &Project,
    extension: Option<&Extension>,
    mode: Mode,
) -> Result<Dictionary> {
    let ios = &project.config.ios;
    let mut grants = Dictionary::new();
    if let Some(extension) = extension {
        merge(&mut grants, &extension.entitlements)?;
    } else {
        merge(&mut grants, &ios.entitlements)?;
        let overrides = match mode {
            Mode::Simulator => &ios.simulator_entitlements,
            Mode::Device => &ios.device_entitlements,
            Mode::Store => &ios.store_entitlements,
        };
        merge(&mut grants, overrides)?;
        project.config.associate_domains(&mut grants)?;
    }
    for reserved in [
        "application-identifier",
        "com.apple.developer.team-identifier",
        "get-task-allow",
    ] {
        ensure!(
            !grants.contains_key(reserved),
            "`{reserved}` is set by the signer"
        );
    }
    if let Some(value) = grants.get_mut("aps-environment") {
        let expected = if mode == Mode::Store {
            "production"
        } else {
            "development"
        };
        match value.as_string() {
            Some("auto") => *value = Value::String(expected.into()),
            Some(actual) if actual == expected => {}
            _ => bail!("aps-environment must be `auto` or `{expected}` for this build"),
        }
    }
    Ok(grants)
}

pub(super) fn merge(target: &mut Dictionary, fields: &Plist) -> Result<()> {
    for (key, value) in fields {
        let value = plist::to_value(value).with_context(|| format!("converting `{key}`"))?;
        target.insert(key.clone(), value);
    }
    Ok(())
}

fn input(root: &Path, relative: &Path) -> Result<PathBuf> {
    let mut path = root.to_owned();
    ensure!(
        relative.file_name().is_some(),
        "expected a file or folder inside the app"
    );
    for part in relative.components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => continue,
            _ => bail!("{} must be inside the app folder", relative.display()),
        }
        ensure!(!path.is_symlink(), "refusing symlink {}", path.display());
    }
    Ok(path)
}

pub(super) fn resources(root: &Path, files: &[PathBuf], bundle: &Path, binary: &str) -> Result<()> {
    for file in files {
        let source = input(root, file)?;
        let name = file.file_name().context("missing resource name")?;
        let lower = name.to_string_lossy().to_ascii_lowercase();
        ensure!(
            !matches!(
                lower.as_str(),
                "info.plist"
                    | "assets.car"
                    | "plugins"
                    | "frameworks"
                    | "embedded.mobileprovision"
                    | "_codesignature"
                    | "pkginfo"
                    | "assets"
            ) && !lower.eq_ignore_ascii_case(binary)
                && !lower.starts_with('.'),
            "reserved iOS bundle name `{lower}`"
        );
        let target = bundle.join(name);
        ensure!(!target.exists(), "duplicate iOS bundle resource `{lower}`");
        copy(&source, &target)?;
    }
    Ok(())
}

pub(super) fn copy(from: &Path, to: &Path) -> Result<()> {
    let kind = fs::symlink_metadata(from)
        .with_context(|| format!("reading {}", from.display()))?
        .file_type();
    if kind.is_file() {
        fs::copy(from, to).with_context(|| format!("copying {}", from.display()))?;
    } else if kind.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            if !entry.file_name().to_string_lossy().starts_with('.') {
                copy(&entry.path(), &to.join(entry.file_name()))?;
            }
        }
    } else {
        bail!(
            "refusing to bundle symlink or special file {}",
            from.display()
        );
    }
    Ok(())
}

fn swift_files(folder: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(folder).with_context(|| format!("reading {}", folder.display()))? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        let path = entry.path();
        if kind.is_dir() {
            swift_files(&path, files)?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "swift") {
            files.push(path);
        }
    }
    Ok(())
}

pub(super) fn compile_extension(
    project: &Project,
    xcode: &Xcode,
    mode: Mode,
    app: &Path,
    app_info: &Dictionary,
    ext: &Extension,
) -> Result<PathBuf> {
    let source = input(&project.dir, &ext.folder)?;
    let mut files = Vec::new();
    swift_files(&source, &mut files)?;
    ensure!(
        !files.is_empty(),
        "no Swift sources in {}",
        source.display()
    );
    files.sort();
    let bundle = app.join("PlugIns").join(format!("{}.appex", ext.name));
    fs::create_dir_all(&bundle)?;
    let simulator = mode == Mode::Simulator;
    let arch = if simulator && cfg!(target_arch = "x86_64") {
        "x86_64"
    } else {
        "arm64"
    };
    let suffix = if simulator { "-simulator" } else { "" };
    let target = format!("{arch}-apple-ios{}{suffix}", project.config.ios.minimum);
    let mut swift = xcode.xcrun(["--sdk", mode.sdk(), "swiftc"]);
    swift.args([
        "-target",
        &target,
        "-module-name",
        &ext.name,
        "-parse-as-library",
        "-application-extension",
        "-Xlinker",
        "-e",
        "-Xlinker",
        "_NSExtensionMain",
        "-O",
        "-Xlinker",
        "-rpath",
        "-Xlinker",
        "@executable_path/../../Frameworks",
    ]);
    if simulator {
        for section in simulated_entitlements(project, xcode, Some(ext))? {
            swift
                .arg("-Xlinker")
                .arg("-sectcreate")
                .arg("-Xlinker")
                .arg("__TEXT")
                .arg("-Xlinker")
                .arg(section.0)
                .arg("-Xlinker")
                .arg(section.1);
        }
    }
    shell::run(swift.args(files).arg("-o").arg(bundle.join(&ext.name)))
        .with_context(|| format!("compiling extension {}", ext.name))?;
    let mut info = Dictionary::new();
    for (key, value) in app_info {
        if key.starts_with("DT")
            || matches!(
                key.as_str(),
                "BuildMachineOSBuild"
                    | "CFBundleDevelopmentRegion"
                    | "CFBundleInfoDictionaryVersion"
                    | "CFBundleSupportedPlatforms"
                    | "UIDeviceFamily"
                    | "MinimumOSVersion"
            )
        {
            info.insert(key.clone(), value.clone());
        }
    }
    let mut point = Dictionary::new();
    point.insert(
        "NSExtensionPointIdentifier".into(),
        "com.apple.widgetkit-extension".into(),
    );
    info.insert("NSExtension".into(), point.into());
    info.insert("CFBundleDisplayName".into(), ext.name.clone().into());
    merge(&mut info, &ext.info_plist)?;
    for (key, value) in [
        ("CFBundleName", ext.name.as_str()),
        ("CFBundleIdentifier", &ext.id),
        ("CFBundleExecutable", &ext.name),
        ("CFBundlePackageType", "XPC!"),
    ] {
        info.insert(key.into(), value.into());
    }
    for key in ["CFBundleVersion", "CFBundleShortVersionString"] {
        info.insert(key.into(), app_info[key].clone());
    }
    resources(&project.dir, &ext.resources, &bundle, &ext.name)?;
    Value::Dictionary(info).to_file_xml(bundle.join("Info.plist"))?;
    Ok(bundle)
}

pub(super) fn catalog(
    project: &Project,
    xcode: &Xcode,
    mode: Mode,
    bundle: &Path,
    info: &mut Dictionary,
) -> Result<()> {
    let Some(icon) = &project.config.icon else {
        ensure!(
            mode != Mode::Store,
            "set `icon` to a square PNG for App Store export"
        );
        return Ok(());
    };
    let catalog = bundle.with_extension("xcassets");
    let set = catalog.join("AppIcon.appiconset");
    fs::create_dir_all(&set)?;
    project
        .icons
        .open(&project.dir.join(icon))?
        .save_catalog_icon(&set.join("icon.png"))?;
    let version = json!({"version":1,"author":"xcode"});
    fs::write(
        catalog.join("Contents.json"),
        json!({"info":version}).to_string(),
    )?;
    let contents = json!({
        "info": version,
        "images": [{"idiom":"universal","platform":"ios","size":"1024x1024","filename":"icon.png"}],
    });
    fs::write(set.join("Contents.json"), contents.to_string())?;
    let partial = bundle.with_extension("icons.plist");
    let mut command = xcode.xcrun([
        "actool",
        "--app-icon",
        "AppIcon",
        "--platform",
        mode.sdk(),
        "--target-device",
        "iphone",
        "--target-device",
        "ipad",
        "--minimum-deployment-target",
        &project.config.ios.minimum,
        "--output-format",
        "human-readable-text",
        "--output-partial-info-plist",
    ]);
    shell::run(
        command
            .arg(&partial)
            .arg("--compile")
            .arg(bundle)
            .arg(catalog),
    )?;
    let additions: Dictionary = plist::from_file(partial)?;
    ensure!(
        bundle.join("Assets.car").is_file() && additions.contains_key("CFBundleIcons"),
        "actool did not produce the iOS app icon"
    );
    info.extend(additions);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_localizations_and_privacy_manifest_without_parent_directory() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let app = root.join("Demo.app");
        fs::create_dir(&app)?;
        fs::create_dir_all(root.join("res/da.lproj"))?;
        fs::write(root.join("res/da.lproj/InfoPlist.strings"), "localized")?;
        fs::write(root.join("res/PrivacyInfo.xcprivacy"), "privacy")?;
        resources(
            root,
            &["res/da.lproj".into(), "res/PrivacyInfo.xcprivacy".into()],
            &app,
            "demo",
        )?;
        assert_eq!(
            fs::read_to_string(app.join("da.lproj/InfoPlist.strings"))?,
            "localized"
        );
        assert_eq!(
            fs::read_to_string(app.join("PrivacyInfo.xcprivacy"))?,
            "privacy"
        );
        Ok(())
    }

    #[test]
    fn refuses_collisions_and_paths_outside_the_app() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let app = root.join("Demo.app");
        fs::create_dir(&app)?;
        for name in [
            "Demo",
            "Info.plist",
            "PlugIns",
            "Assets.car",
            "embedded.mobileprovision",
        ] {
            fs::write(root.join(name), "no")?;
            assert!(resources(root, &[name.into()], &app, "demo").is_err());
        }
        assert!(input(root, Path::new("../private")).is_err());
        assert!(input(root, &app).is_err());
        Ok(())
    }
}

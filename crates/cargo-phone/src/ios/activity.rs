use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::{BuildArgs, Project, Xcode, shell};
use crate::config::LiveActivity;

fn source(activity: &LiveActivity) -> Result<String> {
    let name = &activity.attributes;
    ensure!(
        name.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        }),
        "live-activity.attributes must name a Swift type"
    );
    ensure!(
        !activity.sources.is_empty(),
        "live-activity.sources needs the Swift attributes file"
    );
    Ok(include_str!("../../templates/ios/Activities.swift").replace("{{attributes}}", name))
}

fn target(triple: &str, minimum: &str) -> String {
    match triple {
        "aarch64-apple-ios" => format!("arm64-apple-ios{minimum}"),
        "x86_64-apple-ios" => format!("x86_64-apple-ios{minimum}-simulator"),
        _ => format!("arm64-apple-ios{minimum}-simulator"),
    }
}

#[derive(Deserialize)]
struct TargetInfo {
    paths: Paths,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Paths {
    runtime_library_paths: Vec<String>,
}

pub(super) fn link(
    project: &Project,
    xcode: &Xcode,
    sdk: &str,
    triple: &str,
    args: &BuildArgs,
) -> Result<Vec<String>> {
    let ios = &project.config.ios;
    if ios.live_activity.is_none() && !project.config.purchases {
        return Ok(Vec::new());
    }
    let folder = project
        .output("ios")
        .join("activities")
        .join(&project.binary)
        .join(triple)
        .join(args.profile());
    fs::create_dir_all(&folder)?;
    let object = folder.join("RNPActivities.o");
    let target = target(triple, &ios.minimum);
    let path = xcode.sdk_path(sdk)?;
    let swift = || xcode.xcrun(["--sdk", sdk, "swiftc", "-sdk", &path, "-target", &target]);
    let info: TargetInfo = serde_json::from_str(&shell::read(swift().arg("-print-target-info"))?)
        .context("reading Swift library paths")?;
    let mut compile = swift();
    compile.args([
        "-parse-as-library",
        "-whole-module-optimization",
        "-emit-object",
        "-module-name",
        "PhoneActivities",
    ]);
    if args.release {
        compile.arg("-O");
    }
    if let Some(activity) = &ios.live_activity {
        let bridge = folder.join("RNPActivities.swift");
        fs::write(&bridge, source(activity)?)?;
        compile.arg(&bridge);
        for file in &activity.sources {
            let file = project.dir.join(file);
            ensure!(
                file.is_file(),
                "missing Live Activity source: {}",
                file.display()
            );
            compile.arg(file);
        }
    }
    if project.config.purchases {
        let bridge = folder.join("RNPPurchases.swift");
        fs::write(&bridge, include_str!("../../templates/ios/Purchases.swift"))?;
        compile.arg(bridge);
    }
    shell::run(compile.arg("-o").arg(&object))?;

    // Cargo tracks rustc arguments, not changes to files passed directly to the linker.
    let mut hash = DefaultHasher::new();
    fs::read(&object)?.hash(&mut hash);
    let mut flags = vec![
        format!("-Cmetadata=activities-{:x}", hash.finish()),
        format!("-Clink-arg={}", object.display()),
        format!("-Lnative={path}/usr/lib/swift"),
        "-Clink-arg=-Wl,-rpath,/usr/lib/swift".into(),
    ];
    if ios.live_activity.is_some() {
        flags.push("-Clink-arg=-Wl,-u,_OBJC_CLASS_$_RNPActivities".into());
    }
    if project.config.purchases {
        flags.push("-Clink-arg=-Wl,-u,_OBJC_CLASS_$_RNPPurchases".into());
    }
    for path in info.paths.runtime_library_paths {
        flags.push(format!("-Lnative={path}"));
    }
    Ok(flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_the_selected_sdk_and_architecture() {
        assert_eq!(target("aarch64-apple-ios", "17.0"), "arm64-apple-ios17.0");
        assert_eq!(
            target("aarch64-apple-ios-sim", "18.1"),
            "arm64-apple-ios18.1-simulator"
        );
        assert_eq!(
            target("x86_64-apple-ios", "17.0"),
            "x86_64-apple-ios17.0-simulator"
        );
    }

    #[test]
    fn specializes_only_the_type_not_its_codable_fields() -> Result<()> {
        let mut activity = LiveActivity {
            attributes: "Delivery.Attributes".into(),
            sources: vec!["widget/Model.swift".into()],
        };
        let swift = source(&activity)?;
        assert!(swift.contains("typealias RNPActivityModel = Delivery.Attributes"));
        assert!(!swift.contains("{{attributes}}"));
        activity.attributes = "Delivery; print(1)".into();
        assert!(source(&activity).is_err());
        Ok(())
    }
}

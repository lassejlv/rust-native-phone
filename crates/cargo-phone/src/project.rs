use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail};
use cargo_metadata::{CargoOpt, Metadata, MetadataCommand, Package, PackageId, TargetKind};

use crate::{Platform, config::Config, shell};

/// The app package and where its results go.
#[derive(Debug)]
pub(crate) struct Project {
    pub icons: crate::icon::IconCache,
    pub package: String,
    pub version: String,
    pub config: Config,
    /// Folder with the app's `Cargo.toml`.
    pub dir: PathBuf,
    /// The binary to build.
    pub binary: String,
    /// Cargo's folder for compiled code.
    pub target: PathBuf,
    /// Folder of the `rust-native-phone-android` crate, which has the Android sources.
    pub android_backend: Option<PathBuf>,
    /// The workspace manifest and folders of the app and its local dependencies.
    pub sources: Vec<PathBuf>,
}

impl Project {
    /// Find the app in the current folder, or the one named `package` in the workspace.
    pub(crate) fn load(package: Option<&str>) -> Result<Self> {
        let metadata = MetadataCommand::new()
            .features(CargoOpt::AllFeatures)
            .exec()
            .context("reading the package with `cargo metadata`")?;
        let members = metadata.workspace_packages();
        let app = match package {
            Some(name) => members
                .iter()
                .find(|member| member.name == name)
                .with_context(|| format!("no package named `{name}` in this workspace"))?,
            None => current(&members)?,
        };
        let config = Config::parse(&app.metadata, &app.name)?;
        let dir = parent(app.manifest_path.as_std_path());
        let binary = app
            .targets
            .iter()
            .find(|target| target.kind.contains(&TargetKind::Bin))
            .map(|target| target.name.clone())
            .with_context(|| format!("`{}` needs a src/main.rs", app.name))?;
        let android_backend = metadata
            .packages
            .iter()
            .find(|package| package.name == "rust-native-phone-android")
            .map(|package| parent(package.manifest_path.as_std_path()));
        let sources = local_packages(&metadata, &app.id)
            .map(|package| parent(package.manifest_path.as_std_path()))
            .chain([metadata
                .workspace_root
                .join("Cargo.toml")
                .into_std_path_buf()])
            .collect();
        Ok(Self {
            icons: Default::default(),
            package: app.name.to_string(),
            version: app.version.to_string(),
            config,
            dir,
            binary,
            target: metadata.target_directory.clone().into_std_path_buf(),
            android_backend,
            sources,
        })
    }

    /// The name under the app's icon.
    pub(crate) fn name(&self) -> &str {
        self.config.name.as_deref().unwrap_or(&self.package)
    }

    /// Folder for generated files and finished apps.
    pub(crate) fn output(&self, platform: &str) -> PathBuf {
        self.target.join("phone").join(platform)
    }

    /// Start a Cargo command for this app.
    pub(crate) fn cargo(&self, subcommand: &str, triple: &str) -> Command {
        let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        command
            .current_dir(&self.dir)
            .env("RNP_HTTPS_LINKS", self.config.https_links.join("\n"))
            .env(
                "RNP_LINK_SCHEME",
                self.config.scheme.as_deref().unwrap_or_default(),
            )
            .args([subcommand, "--package", &self.package])
            .args(["--bin", &self.binary, "--target", triple]);
        command
    }

    /// Type-check the app for a platform without needing its tools.
    pub(crate) fn check(&self, platform: Platform) -> Result<()> {
        let triple = match platform {
            Platform::Ios => "aarch64-apple-ios",
            Platform::Android => "aarch64-linux-android",
        };
        add_target(triple)?;
        shell::run(&mut self.cargo("check", triple))
    }
}

fn parent(manifest: &Path) -> PathBuf {
    manifest.parent().unwrap_or(manifest).to_owned()
}

/// The app and everything it depends on that isn't downloaded.
fn local_packages<'a>(
    metadata: &'a Metadata,
    app: &'a PackageId,
) -> impl Iterator<Item = &'a Package> {
    let mut used = vec![app];
    let nodes = metadata.resolve.as_ref().map_or(&[][..], |all| &all.nodes);
    let mut next = 0;
    while let Some(id) = used.get(next).copied() {
        next += 1;
        for node in nodes.iter().filter(|node| node.id == *id) {
            for dependency in &node.dependencies {
                if !used.contains(&dependency) && metadata[dependency].source.is_none() {
                    used.push(dependency);
                }
            }
        }
    }
    used.into_iter().map(|id| &metadata[id])
}

fn current<'a>(members: &'a [&'a Package]) -> Result<&'a &'a Package> {
    let here = env::current_dir()?;
    let inside = members
        .iter()
        .filter(|member| here.starts_with(parent(member.manifest_path.as_std_path())))
        .max_by_key(|member| member.manifest_path.as_str().len());
    if let Some(member) = inside.filter(|member| member.metadata.get("phone").is_some()) {
        return Ok(member);
    }
    let apps: Vec<_> = members
        .iter()
        .filter(|member| member.metadata.get("phone").is_some())
        .collect();
    match (apps.as_slice(), inside) {
        ([only], _) => Ok(only),
        ([], Some(member)) => Ok(member),
        ([], None) => bail!("there is no phone app here"),
        (several, _) => {
            let names: Vec<_> = several.iter().map(|app| app.name.as_str()).collect();
            bail!("choose an app with `--package`: {}", names.join(", "))
        }
    }
}

/// Install the standard library for a phone's processor if rustup manages Rust and lacks it.
pub(crate) fn add_target(triple: &str) -> Result<()> {
    let Ok(installed) = shell::read(&mut shell::command(
        "rustup",
        ["target", "list", "--installed"],
    )) else {
        return Ok(());
    };
    if installed.lines().any(|target| target == triple) {
        return Ok(());
    }
    shell::run(&mut shell::command("rustup", ["target", "add", triple]))
}

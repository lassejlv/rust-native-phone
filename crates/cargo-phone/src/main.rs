//! Builds and runs `rust-native-phone` apps.
//!
//! Compiles the app with Cargo, then wraps the result in an app bundle for iOS or an APK for
//! Android. Everything it generates goes in `target/phone`, so apps stay plain Rust packages.

mod android;
mod config;
mod create;
mod devtools;
mod doctor;
mod icon;
mod ios;
mod links;
mod project;
mod shell;
mod watch;

use std::{path::PathBuf, process::ExitCode};

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};

use crate::project::Project;

#[derive(Debug, Parser)]
#[command(name = "cargo", bin_name = "cargo")]
enum Cargo {
    /// Build and run Rust phone apps
    #[command(version)]
    Phone {
        #[command(subcommand)]
        command: Command,
    },
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Start a new app
    New {
        /// Folder to create
        path: PathBuf,
        /// Unique app id, such as com.example.notes
        #[arg(long)]
        id: Option<String>,
    },
    /// Build the app, open it on a phone and show what it prints
    Run {
        /// Defaults to the platform with a phone or simulator running
        platform: Option<Platform>,
        #[command(flatten)]
        build: BuildArgs,
        /// Name or id of the phone, simulator or emulator
        #[arg(long)]
        on: Option<String>,
        /// Build and open it again whenever a file changes
        #[arg(short, long)]
        watch: bool,
        /// Restart with the app's explicit debug checkpoint after each rebuild
        #[arg(long, requires = "watch", conflicts_with = "release")]
        reload: bool,
        /// Run a named native component preview instead of the main app
        #[arg(long, conflicts_with = "release", value_parser = devtools::preview_name)]
        preview: Option<String>,
        /// Print the debug view tree when its structure or layout changes
        #[arg(long, conflicts_with = "release")]
        inspect: bool,
    },
    /// Build the app for the platforms this computer can build for
    Build {
        /// Defaults to every platform this computer can build for
        platform: Option<Platform>,
        #[command(flatten)]
        build: BuildArgs,
        /// Make an Android App Bundle for Google Play instead of an APK
        #[arg(long)]
        bundle: bool,
    },
    /// Build and sign an App Store IPA locally without contacting App Store Connect
    Export {
        #[command(subcommand)]
        destination: Export,
    },
    /// Validate a signed IPA with Apple, optionally uploading it after validation
    Submit {
        #[command(subcommand)]
        destination: Submit,
    },
    /// Type-check the app for both platforms, which works on any computer
    Check {
        /// Defaults to both
        platform: Option<Platform>,
        /// Package to check
        #[arg(short, long)]
        package: Option<String>,
    },
    /// List phones, simulators and emulators
    Devices,
    /// Find out what is missing to build for each platform
    Doctor,
}

#[derive(Debug, Subcommand)]
enum Export {
    /// Export with the app's distribution identity and App Store profiles
    Ios {
        #[arg(short, long)]
        package: Option<String>,
        /// Build the device bundle without using credentials, signing or creating an IPA
        #[arg(long)]
        check: bool,
    },
}

#[derive(Debug, Subcommand)]
enum Submit {
    /// Send an IPA to Apple for validation
    Ios {
        ipa: PathBuf,
        /// Also upload the build to App Store Connect after validation
        #[arg(long)]
        upload: bool,
    },
}

#[derive(Debug, Clone, Args)]
struct BuildArgs {
    #[arg(skip)]
    devtools: devtools::Options,
    /// Build optimized code
    #[arg(short, long)]
    release: bool,
    /// Build for a real iPhone instead of the simulator
    #[arg(long)]
    device: bool,
    /// Package to build
    #[arg(short, long)]
    package: Option<String>,
}

impl BuildArgs {
    fn profile(&self) -> &'static str {
        if self.release { "release" } else { "debug" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Platform {
    Ios,
    Android,
}

fn main() -> ExitCode {
    let Cargo::Phone { command } = Cargo::parse();
    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn execute(command: Command) -> Result<()> {
    match command {
        Command::New { path, id } => create::app(&path, id.as_deref()),
        Command::Run {
            platform,
            mut build,
            on,
            watch,
            reload,
            preview,
            inspect,
        } => {
            build.devtools = devtools::Options::new(reload, preview, inspect)?;
            let package = build.package.as_deref();
            let on = on.as_deref();
            let platform = platform.map_or_else(running_platform, Ok)?;
            let project = Project::load(package)?;
            let simulator = match platform {
                Platform::Ios if !build.device => Some(ios::SimulatorRun::prepare(&project, on)?),
                _ => None,
            };
            let open = |project: &Project, again| match platform {
                Platform::Ios => match &simulator {
                    Some(run) => run.open(project, &build, again),
                    None => ios::open_on_device(project, &build, on),
                },
                Platform::Android => android::open(project, &build, on),
            };
            if watch {
                watch::run(project, package, open)
            } else {
                shell::run(&mut open(&project, false)?)
            }
        }
        Command::Build {
            platform,
            build,
            bundle,
        } => {
            let project = Project::load(build.package.as_deref())?;
            for platform in platform.map_or_else(buildable_platforms, |one| Ok(vec![one]))? {
                let output = match platform {
                    Platform::Ios => ios::build(&project, &build)?,
                    Platform::Android => android::build(&project, &build, bundle)?,
                };
                println!("{}", output.display());
            }
            Ok(())
        }
        Command::Export {
            destination: Export::Ios { package, check },
        } => {
            let project = Project::load(package.as_deref())?;
            println!("{}", ios::export(&project, check)?.display());
            Ok(())
        }
        Command::Submit {
            destination: Submit::Ios { ipa, upload },
        } => ios::submit(&ipa, upload),
        Command::Check { platform, package } => {
            let project = Project::load(package.as_deref())?;
            let platforms =
                platform.map_or_else(|| vec![Platform::Ios, Platform::Android], |one| vec![one]);
            for platform in platforms {
                project.check(platform)?;
            }
            Ok(())
        }
        Command::Devices => {
            doctor::print_devices();
            Ok(())
        }
        Command::Doctor => {
            doctor::report();
            Ok(())
        }
    }
}

fn buildable_platforms() -> Result<Vec<Platform>> {
    let mut platforms = Vec::new();
    if ios::Xcode::find().is_ok() {
        platforms.push(Platform::Ios);
    }
    if android::Toolchain::find().is_ok() {
        platforms.push(Platform::Android);
    }
    if platforms.is_empty() {
        bail!("this computer can't build for iOS or Android yet; run `cargo phone doctor`");
    }
    Ok(platforms)
}

fn running_platform() -> Result<Platform> {
    let ios = ios::Xcode::find().is_ok_and(|xcode| xcode.has_running_simulator());
    let android = android::Toolchain::find().is_ok_and(|tools| !tools.devices().is_empty());
    match (ios, android) {
        (true, false) => Ok(Platform::Ios),
        (false, true) => Ok(Platform::Android),
        (true, true) => bail!("both platforms have a phone running; say `ios` or `android`"),
        (false, false) if ios::Xcode::find().is_ok() => Ok(Platform::Ios),
        (false, false) => bail!("no phone is running; start one or say `ios` or `android`"),
    }
}

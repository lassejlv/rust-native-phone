use std::{
    collections::BTreeMap,
    env,
    io::{self, IsTerminal, Write},
    process::Command,
};

use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;

use super::{DEVICE_TARGET, Mode, SIMULATOR_TARGET, Simulator, Xcode, build_bundle, choose};
use crate::{BuildArgs, project::Project, shell};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Runtime {
    identifier: String,
    version: String,
    is_available: bool,
    #[serde(default)]
    supported_device_types: Vec<DeviceType>,
}

#[derive(Deserialize)]
struct DeviceType {
    name: String,
    identifier: String,
}

pub(super) struct Inventory {
    runtimes: Vec<Runtime>,
    pub(super) devices: Vec<Simulator>,
}

fn version(value: &str) -> [u32; 3] {
    let mut parts = value.split('.');
    std::array::from_fn(|_| parts.next().and_then(|s| s.parse().ok()).unwrap_or(0))
}

impl Xcode {
    pub(super) fn inventory(&self, minimum: Option<&str>) -> Result<Inventory> {
        #[derive(Deserialize)]
        struct List {
            runtimes: Vec<Runtime>,
            devices: BTreeMap<String, Vec<Device>>,
        }
        #[derive(Deserialize)]
        struct Device {
            #[serde(rename = "isAvailable")]
            available: bool,
            #[serde(flatten)]
            simulator: Simulator,
        }

        let json = shell::read(&mut self.xcrun(["simctl", "list", "--json"]))
            .context("listing simulator runtimes and devices")?;
        let mut list: List = serde_json::from_str(&json).context("reading the simulator list")?;
        list.runtimes.retain(|runtime| {
            runtime.is_available
                && runtime
                    .identifier
                    .starts_with("com.apple.CoreSimulator.SimRuntime.iOS-")
                && minimum.is_none_or(|min| version(&runtime.version) >= version(min))
        });
        list.runtimes
            .sort_by_key(|runtime| version(&runtime.version));
        let mut devices = Vec::new();
        for runtime in &list.runtimes {
            if let Some(group) = list.devices.remove(&runtime.identifier) {
                devices.extend(
                    group
                        .into_iter()
                        .filter(|d| d.available)
                        .map(|d| d.simulator),
                );
            }
        }
        Ok(Inventory {
            runtimes: list.runtimes,
            devices,
        })
    }

    fn show(&self, udid: &str) -> Result<()> {
        let developer = self
            .developer_dir
            .as_deref()
            .context("Xcode developer directory not found")?;
        let hub = developer
            .parent()
            .context("invalid Xcode path")?
            .join("Applications/DeviceHub.app");
        let mut open = Command::new("open");
        self.select(&mut open);
        if hub.is_dir() {
            open.arg("-a")
                .arg(hub)
                .arg(format!("devices://device/open?id={udid}"));
        } else {
            let simulator = developer.join("Applications/Simulator.app");
            ensure!(
                simulator.is_dir(),
                "neither Device Hub nor Simulator.app found in this Xcode"
            );
            open.arg("-a")
                .arg(simulator)
                .args(["--args", "-CurrentDeviceUDID", udid]);
        }
        shell::run(&mut open)
    }

    fn simulator(&self, minimum: &str, on: Option<&str>) -> Result<Simulator> {
        let mut list = self.inventory(Some(minimum))?;
        if list.runtimes.is_empty() {
            confirm(
                &format!(
                    "No simulator runtime for iOS {minimum} or later. Download and install the iOS runtime (several GB)"
                ),
                "xcodebuild -downloadPlatform iOS",
            )?;
            shell::run(&mut self.xcrun(["xcodebuild", "-downloadPlatform", "iOS"]))
                .context("downloading the iOS simulator runtime")?;
            list = self.inventory(Some(minimum))?;
        }
        if !list.devices.is_empty() {
            return choose(list.devices, on);
        }
        ensure!(
            !list.runtimes.is_empty(),
            "no available runtime for iOS {minimum} or later after download; check `cargo phone doctor`"
        );
        let (runtime, model) = list.runtimes.iter().rev().find_map(|runtime| {
            let model = runtime.supported_device_types.iter().find(|model| match on {
                Some(name) => model.name == name,
                None => model.name.starts_with("iPhone"),
            })?;
            Some((runtime, model))
        }).with_context(|| match on {
            Some(name) => format!("no available simulator or supported model matches `{name}`; run `cargo phone devices`"),
            None => "no supported iPhone model; check `xcrun simctl list devicetypes`".to_owned(),
        })?;
        confirm(
            &format!(
                "Create an {} simulator on iOS {}",
                model.name, runtime.version
            ),
            &format!(
                "xcrun simctl create '{}' {} {}",
                model.name, model.identifier, runtime.identifier
            ),
        )?;
        let udid = shell::read(&mut self.xcrun([
            "simctl",
            "create",
            &model.name,
            &model.identifier,
            &runtime.identifier,
        ]))
        .context("creating the iOS simulator")?;
        ensure!(!udid.is_empty(), "simctl create returned no simulator UDID");
        Ok(Simulator {
            name: model.name.clone(),
            udid,
            state: "Shutdown".into(),
        })
    }
}

fn confirm(question: &str, command: &str) -> Result<()> {
    if env::var_os("CI").is_none() && io::stdin().is_terminal() && io::stderr().is_terminal() {
        eprint!("{question}? [y/N] ");
        io::stderr().flush()?;
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            return Ok(());
        }
    }
    bail!("setup required; run `{command}` or rerun `cargo phone run ios` in a terminal")
}

fn installed_targets() -> Result<String> {
    shell::read(
        shell::command("rustup", ["target", "list", "--installed"]).env("RUSTUP_AUTO_INSTALL", "0"),
    )
}

pub(crate) struct SimulatorRun {
    xcode: Xcode,
    simulator: Simulator,
}

impl SimulatorRun {
    pub(crate) fn prepare(project: &Project, on: Option<&str>) -> Result<Self> {
        let xcode = Xcode::find()?;
        let simulator = xcode.simulator(&project.config.ios.minimum, on)?;
        if let Ok(targets) = installed_targets()
            && !targets.lines().any(|target| target == SIMULATOR_TARGET)
        {
            confirm(
                &format!("Install the Rust simulator target {SIMULATOR_TARGET}"),
                &format!("rustup target add {SIMULATOR_TARGET}"),
            )?;
            shell::run(&mut shell::command(
                "rustup",
                ["target", "add", SIMULATOR_TARGET],
            ))?;
        }
        Ok(Self { xcode, simulator })
    }

    pub(crate) fn open(&self, project: &Project, args: &BuildArgs, again: bool) -> Result<Command> {
        let bundle = build_bundle(project, args, &self.xcode, Mode::Simulator, true)?;
        let udid = &self.simulator.udid;
        shell::run(&mut self.xcode.xcrun(["simctl", "bootstatus", udid, "-b"]))
            .context("booting the iOS simulator")?;
        if !again && let Err(error) = self.xcode.show(udid) {
            eprintln!(
                "warning: couldn't open the simulator window for {udid}: {error:#}; continuing"
            );
        }
        let mut install = self.xcode.xcrun(["simctl", "install", udid]);
        shell::run(install.arg(&bundle)).context("installing the simulator app")?;
        println!("Opening {} on {}", project.name(), self.simulator.name);
        Ok(self.xcode.xcrun([
            "simctl",
            "launch",
            "--console-pty",
            "--terminate-running-process",
            udid,
            &project.config.id,
        ]))
    }
}

fn report_xcode() -> Result<()> {
    let xcode = Xcode::find()?;
    if let Some(dir) = &xcode.developer_dir {
        println!("ios      ok   {}", dir.display());
    }
    match shell::read(&mut xcode.xcrun(["xcodebuild", "-version"])) {
        Ok(version) => println!("ios      ok   {}", version.replace('\n', ", ")),
        Err(error) => println!("ios      --   Xcode version: {error:#}"),
    }
    for (sdk, name) in [("iphonesimulator", "simulator"), ("iphoneos", "device")] {
        match shell::read(&mut xcode.xcrun(["--sdk", sdk, "--show-sdk-version"])) {
            Ok(version) => println!("ios      ok   iOS {version} {name} SDK"),
            Err(error) => println!("ios      --   {name} SDK: {error:#}"),
        }
    }
    let list = xcode.inventory(None)?;
    if list.runtimes.is_empty() {
        println!("ios      --   no iOS runtime; run `cargo phone run ios` for setup");
    }
    for runtime in list.runtimes {
        println!("ios      ok   iOS {} runtime", runtime.version);
    }
    if list.devices.is_empty() {
        println!("ios      --   no available simulators; run `cargo phone run ios` for setup");
    }
    for device in list.devices {
        println!(
            "ios      ok   {} ({}) {}",
            device.name, device.state, device.udid
        );
    }
    Ok(())
}

pub(crate) fn report() {
    if let Err(error) = report_xcode() {
        println!("ios      --   {error:#}");
    }
    match installed_targets() {
        Ok(installed) => {
            for target in [SIMULATOR_TARGET, DEVICE_TARGET] {
                if installed.lines().any(|line| line == target) {
                    println!("ios      ok   Rust target {target}");
                } else {
                    println!("ios      --   missing Rust target; run `rustup target add {target}`");
                }
            }
        }
        Err(error) => println!("ios      --   couldn't check Rust targets with rustup: {error:#}"),
    }
}

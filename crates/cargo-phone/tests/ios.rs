//! Run the CLI against a temporary Xcode and app without touching a simulator.
#![cfg(unix)]

use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    process::{Command, Output, Stdio},
    thread,
    time::Duration,
};

use anyhow::Result;
use tempfile::TempDir;

const NO_RUNTIME: &str = r#"{
  "runtimes": [
    {"identifier":"com.apple.CoreSimulator.SimRuntime.iOS-27-3","version":"27.3","isAvailable":false},
    {"identifier":"com.apple.CoreSimulator.SimRuntime.iOS-16-0","version":"16.0","isAvailable":true},
    {"identifier":"com.apple.CoreSimulator.SimRuntime.tvOS-27-3","version":"27.3","isAvailable":true}
  ],
  "devices": {}
}"#;

const NO_DEVICE: &str = r#"{
  "runtimes": [{
    "identifier":"com.apple.CoreSimulator.SimRuntime.iOS-27-3","version":"27.3","isAvailable":true,
    "supportedDeviceTypes":[
      {"identifier":"ipad","name":"iPad"},
      {"identifier":"phone","name":"iPhone Pro"}
    ]
  }],
  "devices": {}
}"#;

const DEVICES: &str = r#"{
  "runtimes": [
    {"identifier":"com.apple.CoreSimulator.SimRuntime.iOS-27-3","version":"27.3","isAvailable":true},
    {"identifier":"com.apple.CoreSimulator.SimRuntime.iOS-27-10","version":"27.10","isAvailable":true},
    {"identifier":"com.apple.CoreSimulator.SimRuntime.watchOS-27-3","version":"27.3","isAvailable":true}
  ],
  "devices": {
    "com.apple.CoreSimulator.SimRuntime.iOS-27-3":[
      {"name":"iPad","udid":"booted-ipad","state":"Booted","isAvailable":true},
      {"name":"iPhone Pro","udid":"older","state":"Shutdown","isAvailable":true}
    ],
    "com.apple.CoreSimulator.SimRuntime.iOS-27-10":[
      {"name":"iPhone Pro","udid":"chosen","state":"Shutdown","isAvailable":true},
      {"name":"iPhone Pro","udid":"broken","state":"Booted","isAvailable":false}
    ],
    "com.apple.CoreSimulator.SimRuntime.watchOS-27-3":[
      {"name":"Watch","udid":"watch","state":"Booted","isAvailable":true}
    ]
  }
}"#;

struct App(TempDir);

impl App {
    fn new() -> Result<Self> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir_all(root.join("Xcode Beta.app/Contents/Developer"))?;
        fs::create_dir_all(root.join("Xcode Beta.app/Contents/Applications/DeviceHub.app"))?;
        fs::create_dir(root.join("src"))?;
        fs::write(root.join("src/main.rs"), "fn main() {}")?;
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname='notes'\nversion='1.0.0'\n[package.metadata.phone]\nid='com.example.notes'\n",
        )?;
        fs::write(root.join(".inventory"), DEVICES)?;
        let tool = root.join("tool");
        fs::write(&tool, include_str!("fixtures/xcode.sh"))?;
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755))?;
        for name in [
            "xcode-select",
            "xcrun",
            "open",
            "cargo",
            "rustup",
            "codesign",
            "sw_vers",
        ] {
            fs::hard_link(&tool, root.join(name))?;
        }
        Ok(Self(dir))
    }

    fn cli(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_cargo-phone"));
        self.configure(&mut command);
        command.arg("phone").args(args);
        command
    }

    fn configure(&self, command: &mut Command) {
        let root = self.0.path();
        command
            .current_dir(root)
            .env("ROOT", root)
            .env(
                "PATH",
                format!("{}:{}", root.display(), env::var("PATH").unwrap()),
            )
            .env("CARGO", root.join("cargo"))
            .env("REAL_CARGO", env!("CARGO"))
            .env("CARGO_TARGET_DIR", root.join("target"))
            .env("DEVELOPER_DIR", root.join("Xcode Beta.app"));
    }

    #[cfg(target_os = "linux")]
    fn terminal(&self, answers: &str, fail: &str) -> Result<Output> {
        use std::io::Write;

        let mut command = Command::new("script");
        self.configure(&mut command);
        let mut child = command
            .env_remove("CI")
            .env("SHELL", "/bin/sh")
            .env("CLI", env!("CARGO_BIN_EXE_cargo-phone"))
            .env("MISSING_TARGET", "1")
            .env("FAIL", fail)
            .args(["-qec", "exec \"$CLI\" phone run ios", "/dev/null"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        child.stdin.take().unwrap().write_all(answers.as_bytes())?;
        Ok(child.wait_with_output()?)
    }

    fn log(&self) -> String {
        fs::read_to_string(self.0.path().join(".log")).unwrap_or_default()
    }
}

fn success(output: Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn hub_failure_is_a_warning_and_install_and_launch_use_the_selected_udid() -> Result<()> {
    let app = App::new()?;
    let output = app
        .cli(&["run", "ios", "--on", "iPhone Pro"])
        .env("FAIL", "open")
        .output()?;
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("warning"),
        "{output:?}"
    );
    success(output);
    let log = app.log();
    assert!(log.contains("simctl bootstatus chosen -b"), "{log}");
    assert!(
        log.contains(
            "Xcode Beta.app/Contents/Applications/DeviceHub.app devices://device/open?id=chosen"
        ),
        "{log}"
    );
    assert!(log.contains("simctl install chosen "), "{log}");
    assert!(
        log.contains(
            "simctl launch --console-pty --terminate-running-process chosen com.example.notes"
        ),
        "{log}"
    );
    Ok(())
}

#[test]
fn older_xcode_uses_its_own_simulator_and_respects_an_explicit_id() -> Result<()> {
    let app = App::new()?;
    let contents = app.0.path().join("Xcode Beta.app/Contents");
    fs::remove_dir(contents.join("Applications/DeviceHub.app"))?;
    fs::create_dir_all(contents.join("Developer/Applications/Simulator.app"))?;
    success(
        app.cli(&["run", "ios", "--on", "older"])
            .env_remove("DEVELOPER_DIR")
            .output()?,
    );
    let log = app.log();
    assert!(
        log.contains("Developer/Applications/Simulator.app --args -CurrentDeviceUDID older"),
        "{log}"
    );
    assert!(log.contains("simctl install older "), "{log}");
    Ok(())
}

#[test]
fn missing_window_does_not_prevent_launch_on_the_booted_device() -> Result<()> {
    let app = App::new()?;
    fs::remove_dir(
        app.0
            .path()
            .join("Xcode Beta.app/Contents/Applications/DeviceHub.app"),
    )?;
    let output = app.cli(&["run", "ios"]).output()?;
    assert!(String::from_utf8_lossy(&output.stderr).contains("warning"));
    success(output);
    assert!(app.log().contains("booted-ipad com.example.notes"));
    Ok(())
}

#[test]
fn invalid_selection_boot_install_and_launch_errors_are_fatal() -> Result<()> {
    let app = App::new()?;
    for name in ["broken", "watch", "unknown"] {
        let output = app.cli(&["run", "ios", "--on", name]).output()?;
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(name));
    }
    assert!(!app.log().contains("cargo rustc"));
    for step in ["bootstatus", "install", "launch"] {
        let app = App::new()?;
        let output = app.cli(&["run", "ios"]).env("FAIL", step).output()?;
        assert!(!output.status.success(), "{step}: {output:?}");
        assert_eq!(app.log().contains("simctl launch"), step == "launch");
    }
    Ok(())
}

#[test]
fn doctor_reports_available_devices_targets_and_failed_probes_without_setup() -> Result<()> {
    let app = App::new()?;
    let report = || app.cli(&["doctor"]).output().map(success);
    let healthy = report()?;
    for text in [
        "Xcode 27.3",
        "Xcode Beta.app",
        "iOS 27.10 runtime",
        "iPad (Booted) booted-ipad",
        "rustup target add aarch64-apple-ios",
    ] {
        assert!(healthy.contains(text), "{healthy}");
    }
    assert!(!healthy.contains("broken") && !healthy.contains("Watch"));
    fs::write(app.0.path().join(".inventory"), NO_DEVICE)?;
    let empty = report()?;
    assert!(empty.contains("no available simulators") && !empty.contains("downloadPlatform"));
    fs::write(
        app.0.path().join(".inventory"),
        r#"{"runtimes":[],"devices":{}}"#,
    )?;
    assert!(report()?.contains("no iOS runtime"));
    fs::write(app.0.path().join(".inventory"), "malformed")?;
    assert!(report()?.contains("reading the simulator list"));
    let failed = success(app.cli(&["doctor"]).env("FAIL", "sdk").output()?);
    assert!(
        failed.contains("invalid SDK") && failed.contains("Rust target"),
        "{failed}"
    );
    let log = app.log();
    for action in [
        "downloadPlatform",
        "target add",
        "simctl create",
        "simctl boot",
        "open -a",
    ] {
        assert!(!log.contains(action), "{log}");
    }
    Ok(())
}

#[test]
fn noninteractive_setup_gives_actions_without_making_changes() -> Result<()> {
    let app = App::new()?;
    for (inventory, hint) in [
        (NO_RUNTIME, "downloadPlatform"),
        (NO_DEVICE, "simctl create"),
        (DEVICES, "rustup target add"),
    ] {
        fs::write(app.0.path().join(".inventory"), inventory)?;
        let output = app
            .cli(&["run", "ios"])
            .env_remove("CI")
            .env("MISSING_TARGET", "1")
            .output()?;
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(hint),
            "{output:?}"
        );
        assert!(!app.log().contains(hint));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn setup_requires_separate_consent_and_launches_the_created_device() -> Result<()> {
    let app = App::new()?;
    fs::write(app.0.path().join(".inventory"), NO_RUNTIME)?;
    fs::write(app.0.path().join("download"), NO_DEVICE)?;
    let transcript = success(app.terminal("yes\ny\nY\n", "")?);
    assert_eq!(transcript.matches("[y/N]").count(), 3, "{transcript}");
    let log = app.log();
    assert_eq!(log.matches("simctl list").count(), 2);
    for step in [
        "xcodebuild -downloadPlatform iOS",
        "simctl create iPhone Pro phone com.apple.CoreSimulator.SimRuntime.iOS-27-3",
        "rustup target add",
        "devices://device/open?id=new-device",
        "simctl install new-device",
        "new-device com.example.notes",
    ] {
        assert!(log.contains(step), "{log}");
    }
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn declined_or_failed_setup_stops_before_the_next_step() -> Result<()> {
    for (inventory, answers, fail, forbidden) in [
        (NO_RUNTIME, "\n", "", "downloadPlatform"),
        (NO_RUNTIME, "y\n", "download", "simctl create"),
        (NO_RUNTIME, "y\nn\n", "", "simctl create"),
        (NO_DEVICE, "yes\n", "create", "target add"),
        (DEVICES, "no\n", "", "target add"),
    ] {
        let app = App::new()?;
        fs::write(app.0.path().join(".inventory"), inventory)?;
        fs::write(app.0.path().join("download"), NO_DEVICE)?;
        let output = app.terminal(answers, fail)?;
        assert!(!output.status.success(), "{output:?}");
        assert!(!app.log().contains(forbidden), "{}", app.log());
        assert!(!app.log().contains("cargo rustc"));
    }
    Ok(())
}

#[test]
fn watch_relaunches_the_same_device_without_raising_the_window_twice() -> Result<()> {
    let app = App::new()?;
    let mut child = app
        .cli(&["run", "ios", "--watch"])
        .stdout(Stdio::null())
        .spawn()?;
    let wait = |count| {
        for _ in 0..150 {
            if app.log().matches("simctl launch").count() == count {
                return true;
            }
            thread::sleep(Duration::from_millis(40));
        }
        false
    };
    let launched = wait(1);
    fs::write(app.0.path().join(".inventory"), NO_DEVICE)?;
    fs::write(app.0.path().join("src/main.rs"), "fn main() { }")?;
    let relaunched = wait(2);
    child.kill()?;
    child.wait()?;
    let log = app.log();
    assert!(launched && relaunched, "{log}");
    assert_eq!(log.matches("open -a").count(), 1, "{log}");
    assert_eq!(
        log.matches("booted-ipad com.example.notes").count(),
        2,
        "{log}"
    );
    Ok(())
}

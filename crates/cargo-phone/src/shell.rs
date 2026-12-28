use std::{ffi::OsStr, io::ErrorKind, process::Command};

use anyhow::{Context, Result, bail};

fn name(command: &Command) -> String {
    command.get_program().to_string_lossy().into_owned()
}

/// Run a command with its output on the terminal and fail if it does.
pub(crate) fn run(command: &mut Command) -> Result<()> {
    let name = name(command);
    let status = match command.status() {
        Ok(status) => status,
        Err(error) if error.kind() == ErrorKind::NotFound => bail!("`{name}` isn't installed"),
        Err(error) => return Err(error).with_context(|| format!("starting `{name}`")),
    };
    if !status.success() {
        bail!("`{name}` failed ({status})");
    }
    Ok(())
}

/// Run a command and return what it prints.
pub(crate) fn read(command: &mut Command) -> Result<String> {
    let name = name(command);
    let output = command
        .output()
        .with_context(|| format!("starting `{name}`"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        bail!("`{name}` failed: {}", reason.trim());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Start building a command from a program and its arguments.
pub(crate) fn command<I, S>(program: impl AsRef<OsStr>, arguments: I) -> Command
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = Command::new(program);
    command.args(arguments);
    command
}

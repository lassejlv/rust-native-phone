//! Builds and opens the app again whenever its code changes.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, SystemTime},
};

use anyhow::Result;

use crate::project::Project;

const PAUSE: Duration = Duration::from_millis(400);

/// Run until the user stops it. `open` builds and opens the app, and returns the command that
/// shows what it prints. Its last argument says whether the app was opened before.
pub(crate) fn run(
    package: Option<&str>,
    open: impl Fn(&Project, bool) -> Result<Command>,
) -> Result<()> {
    let mut project = Project::load(package)?;
    let mut again = false;
    loop {
        let files = Files::find(&project);
        let app = open(&project, again).and_then(|mut logs| Ok(logs.spawn()?));
        let mut app = match app {
            Ok(app) => {
                println!("Save a file to build again, or press Ctrl+C to stop");
                Some(app)
            }
            Err(error) => {
                eprintln!("error: {error:#}\nSave a file to try again, or press Ctrl+C to stop");
                None
            }
        };
        loop {
            wait_for_change(&project, &files);
            match Project::load(package) {
                Ok(changed) => {
                    project = changed;
                    break;
                }
                Err(error) => {
                    eprintln!("error: {error:#}");
                    wait_for_change(&project, &Files::find(&project));
                }
            }
        }
        if let Some(app) = &mut app {
            // It fails if the app has closed already, which is fine.
            let _ = app.kill();
            app.wait()?;
        }
        again = true;
    }
}

/// Wait until something is different, and then until it stays the same for a moment. Editors and
/// Git often write several files.
fn wait_for_change(project: &Project, before: &Files) {
    let mut last = Files::find(project);
    while last == *before {
        thread::sleep(PAUSE);
        last = Files::find(project);
    }
    loop {
        thread::sleep(PAUSE);
        let now = Files::find(project);
        if now == last {
            return;
        }
        last = now;
    }
}

/// When each file that belongs to the app last changed, and its size.
#[derive(Debug, Default, PartialEq, Eq)]
struct Files(HashMap<PathBuf, (SystemTime, u64)>);

impl Files {
    fn find(project: &Project) -> Self {
        let mut files = Self::default();
        for folder in &project.sources {
            files.add(folder, &project.target);
        }
        files
    }

    /// Add a folder without hidden files, build results and `Cargo.lock`, which Cargo writes
    /// itself. What can't be read is left out, because files may go away at any time.
    fn add(&mut self, folder: &Path, target: &Path) {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let is_hidden = name.to_string_lossy().starts_with('.');
            if is_hidden || name == "Cargo.lock" || path == target {
                continue;
            }
            let Ok(about) = fs::metadata(&path) else {
                continue;
            };
            if about.is_dir() {
                self.add(&path, target);
            } else if let Ok(time) = about.modified() {
                self.0.insert(path, (time, about.len()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(folder: &Path) -> Files {
        let mut files = Files::default();
        files.add(folder, &folder.join("target"));
        files
    }

    #[test]
    fn notices_changed_new_and_removed_files() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let source = folder.path().join("src");
        fs::create_dir(&source)?;
        fs::write(source.join("main.rs"), "fn main() {}")?;
        let first = files(folder.path());
        assert_eq!(first, files(folder.path()));

        fs::write(source.join("main.rs"), "fn main() { run() }")?;
        let changed = files(folder.path());
        assert_ne!(first, changed);

        fs::write(source.join("state.rs"), "")?;
        assert_ne!(changed, files(folder.path()));
        fs::remove_file(source.join("state.rs"))?;
        assert_eq!(changed, files(folder.path()));
        Ok(())
    }

    #[test]
    fn ignores_what_a_build_or_an_editor_writes() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let before = files(folder.path());
        fs::create_dir(folder.path().join("target"))?;
        fs::write(folder.path().join("target/app"), "")?;
        fs::write(folder.path().join("Cargo.lock"), "")?;
        fs::write(folder.path().join(".main.rs.swp"), "")?;
        assert_eq!(before, files(folder.path()));
        Ok(())
    }
}

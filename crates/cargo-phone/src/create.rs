use std::{fs, path::Path};

use anyhow::{Context, Result, bail};

use crate::config::is_app_id;

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Write a small app that runs on both platforms.
pub(crate) fn app(path: &Path, id: Option<&str>) -> Result<()> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("the folder needs a name")?;
    let is_package_name = name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !is_package_name {
        bail!("`{name}` can't be a package name; use letters, digits, - and _");
    }
    if path.exists() {
        bail!("{} already exists", path.display());
    }
    let id = id.map_or_else(
        || format!("com.example.{}", name.replace('-', "_").to_lowercase()),
        str::to_owned,
    );
    if !is_app_id(&id) {
        bail!("the app id `{id}` should look like com.example.notes");
    }
    let fill = |template: &str| {
        template
            .replace("{{name}}", name)
            .replace("{{title}}", &title(name))
            .replace("{{id}}", &id)
            .replace("{{repository}}", REPOSITORY)
    };
    fs::create_dir_all(path.join("src"))?;
    fs::write(
        path.join("Cargo.toml"),
        fill(include_str!("../templates/app/Cargo.toml.txt")),
    )?;
    fs::write(
        path.join("src/main.rs"),
        fill(include_str!("../templates/app/main.rs.txt")),
    )?;
    fs::write(path.join(".gitignore"), "/target\n")?;
    println!("Created {name}. Next:\n");
    println!("    cd {}", path.display());
    println!("    cargo phone run ios");
    println!("    cargo phone run android");
    Ok(())
}

fn title(name: &str) -> String {
    let words: Vec<String> = name
        .split(['-', '_'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let (first, rest) = word.split_at(1);
            first.to_uppercase() + rest
        })
        .collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_an_app_whose_settings_parse() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("my-notes");
        app(&path, None)?;
        let manifest = fs::read_to_string(path.join("Cargo.toml"))?;
        assert!(manifest.contains("id = \"com.example.my_notes\""));
        assert!(manifest.contains("name = \"My Notes\""));
        assert!(app(&path, None).is_err(), "an existing folder is kept");
        Ok(())
    }

    #[test]
    fn refuses_names_cargo_would_refuse() {
        let folder = std::env::temp_dir();
        assert!(app(&folder.join("2fast"), None).is_err());
        assert!(app(&folder.join("my app"), None).is_err());
    }
}

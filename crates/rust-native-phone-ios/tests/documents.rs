//! File transfers used by the UIKit picker, exercised without UIKit.
#![cfg(unix)]

#[path = "../src/documents/files.rs"]
mod files;

use std::{fs, os::unix::fs::symlink};

use rust_native_phone_core::{DocumentError, DocumentExport};

#[test]
fn export_and_import_keep_independent_copies_and_clean_up() {
    let root = tempfile::tempdir().unwrap();
    let sample = DocumentExport::new("notes.txt", "text/plain", "Hello\n").unwrap();
    let (staging, path) = files::stage(root.path(), &sample).unwrap();
    assert_eq!(path, staging.path().join("notes.txt"));
    let (copy, size) = files::import(root.path(), &path, 6).unwrap();
    assert_eq!(size, 6);
    assert_eq!(copy.name(), "notes.txt");
    assert_ne!(copy.path().file_name(), path.file_name());
    drop(staging);
    assert!(!path.exists());
    assert_eq!(fs::read(copy.path()).unwrap(), b"Hello\n");
    drop(copy);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[test]
fn refuses_links_and_oversize_files_without_leaving_partial_copies() {
    let provider = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let source = provider.path().join("large.txt");
    let link = provider.path().join("link.txt");
    fs::write(&source, b"abc").unwrap();
    symlink(&source, &link).unwrap();
    assert_eq!(
        files::import(cache.path(), &source, 2),
        Err(DocumentError::TooLarge)
    );
    assert!(files::import(cache.path(), &link, 10).is_err());
    assert!(files::import(cache.path(), provider.path(), 10).is_err());
    assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 0);
    assert_eq!(fs::read(source).unwrap(), b"abc");
}

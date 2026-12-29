use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use rust_native_phone_core::{Document, DocumentError, DocumentExport};
use tempfile::{NamedTempFile, TempDir};

pub(super) fn stage(cache: &Path, export: &DocumentExport) -> io::Result<(TempDir, PathBuf)> {
    let directory = TempDir::new_in(cache)?;
    let path = directory.path().join(export.name());
    File::create_new(&path)?.write_all(export.bytes())?;
    Ok((directory, path))
}

pub(super) fn import(
    cache: &Path,
    source: &Path,
    limit: u64,
) -> Result<(Document, u64), DocumentError> {
    let failed = |error: io::Error| match error.kind() {
        io::ErrorKind::PermissionDenied => DocumentError::AccessDenied,
        _ => DocumentError::Failed,
    };
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(source)
        .map_err(failed)?;
    if !file.metadata().map_err(failed)?.is_file() {
        return Err(DocumentError::Failed);
    }
    let mut copy = NamedTempFile::new_in(cache).map_err(failed)?;
    let size = io::copy(&mut file.take(limit + 1), &mut copy).map_err(failed)?;
    if size > limit {
        return Err(DocumentError::TooLarge);
    }
    let name = source
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let (_, local) = copy.keep().map_err(|_| DocumentError::Failed)?;
    Ok((Document::temporary(name, local), size))
}

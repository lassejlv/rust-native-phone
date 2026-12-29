use std::{
    error::Error,
    fmt, fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{Commands, EffectKind, Reply};

/// A request for one file of any type by default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentPicker {
    types: Vec<String>,
    multiple: bool,
}

impl DocumentPicker {
    /// Offer files matching any of these MIME types. An empty list accepts all files.
    ///
    /// # Errors
    /// Returns [`DocumentError::InvalidRequest`] for malformed types, parameters or wildcards.
    pub fn new(types: impl IntoIterator<Item = impl AsRef<str>>) -> Result<Self, DocumentError> {
        let types = types
            .into_iter()
            .map(|mime| mime_type(mime.as_ref()))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            types,
            multiple: false,
        })
    }

    /// Let the user choose more than one file at a time.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }

    /// The requested MIME types, or an empty slice for any file.
    #[must_use]
    pub fn types(&self) -> &[String] {
        &self.types
    }

    /// Whether to allow more than one selection.
    #[must_use]
    pub fn allows_multiple(&self) -> bool {
        self.multiple
    }
}

fn mime_type(value: &str) -> Result<String, DocumentError> {
    let valid = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphanumeric())
            && part.len() <= 127
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$&^_.+-".contains(&b))
    };
    match value.split_once('/') {
        Some((kind, subtype)) if valid(kind) && valid(subtype) => Ok(value.to_ascii_lowercase()),
        _ => Err(DocumentError::InvalidRequest),
    }
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 255
        && !matches!(name, "." | "..")
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

/// A private copy of a selected file. Keep a clone alive while reading its path.
/// The last clone releases the temporary file. Copy it elsewhere for permanent storage.
#[derive(Clone, PartialEq, Eq)]
pub struct Document {
    name: String,
    file: Arc<LocalFile>,
}

impl fmt::Debug for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document").finish_non_exhaustive()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct LocalFile {
    path: PathBuf,
    temporary: bool,
}

impl Drop for LocalFile {
    fn drop(&mut self) {
        if self.temporary {
            let _ = fs::remove_file(&self.path);
        }
    }
}

impl Document {
    /// Reference a test file. Unlike picker results, this never deletes the file.
    pub fn new(name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self::from_file(name.into(), path.into(), false)
    }

    /// Take ownership of a platform-created private copy, never a provider's path.
    #[doc(hidden)]
    pub fn temporary(name: String, path: PathBuf) -> Self {
        Self::from_file(name, path, true)
    }

    fn from_file(name: String, path: PathBuf, temporary: bool) -> Self {
        Self {
            name: if valid_name(&name) {
                name
            } else {
                "Document".into()
            },
            file: Arc::new(LocalFile { path, temporary }),
        }
    }

    /// A provider label for display only. Never use it as a path or trust its extension.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where to read the local copy, not the original document.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.file.path
    }
}

/// Bytes to save as a new document at a user-selected destination.
#[derive(Clone, PartialEq, Eq)]
pub struct DocumentExport {
    name: String,
    mime: String,
    bytes: Vec<u8>,
}

impl DocumentExport {
    /// Suggest a single file name including its extension and a concrete MIME type.
    ///
    /// # Errors
    /// Rejects invalid names or types and content over 8 MiB.
    pub fn new(
        name: impl Into<String>,
        mime: &str,
        bytes: impl Into<Vec<u8>>,
    ) -> Result<Self, DocumentError> {
        let name = name.into();
        if !valid_name(&name) {
            return Err(DocumentError::InvalidRequest);
        }
        let mime = mime_type(mime)?;
        let bytes = bytes.into();
        if bytes.len() > 8 * 1024 * 1024 {
            return Err(DocumentError::TooLarge);
        }
        Ok(Self { name, mime, bytes })
    }

    /// Suggested file name. iOS infers the file type from its extension.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Type sent to Android's document provider.
    #[must_use]
    pub fn mime_type(&self) -> &str {
        &self.mime
    }

    /// Contents to write without conversion.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl fmt::Debug for DocumentExport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentExport")
            .field("mime", &self.mime)
            .field("length", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

/// Why the picker didn't return files or save a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DocumentError {
    /// The user closed the picker without choosing.
    Cancelled,
    /// Another document request is in progress.
    Busy,
    /// The requested picker or file type isn't available.
    Unavailable,
    /// Invalid MIME type or suggested file name.
    InvalidRequest,
    /// The provider refused access.
    AccessDenied,
    /// Too many files or too much data for a single request.
    TooLarge,
    /// The picker or file transfer failed.
    Failed,
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cancelled => "Cancelled",
            Self::Busy => "Another document request is in progress",
            Self::Unavailable => "The document picker or file type is unavailable",
            Self::InvalidRequest => "Check the file name and type",
            Self::AccessDenied => "The provider denied access to the file",
            Self::TooLarge => "Too many files or too much data",
            Self::Failed => "The document transfer failed",
        })
    }
}

impl Error for DocumentError {}

impl<M: 'static> Commands<M> {
    /// Save a copy using the system picker. No ongoing access to the destination is granted.
    pub fn export_document(
        &mut self,
        export: DocumentExport,
        message: impl FnOnce(Result<(), DocumentError>) -> M + 'static,
    ) {
        self.ask(EffectKind::ExportDocument(export), |reply| match reply {
            Reply::DocumentExported(result) => Some(message(result)),
            _ => None,
        });
    }

    /// Import private copies of files chosen in the system document picker.
    /// The selection is all or nothing, up to 32 files and 64 MiB combined.
    pub fn pick_documents(
        &mut self,
        picker: DocumentPicker,
        message: impl FnOnce(Result<Vec<Document>, DocumentError>) -> M + 'static,
    ) {
        self.ask(EffectKind::PickDocuments(picker), |reply| match reply {
            Reply::Documents(result) => Some(message(result)),
            _ => None,
        });
    }
}

use std::{
    error::Error,
    fmt,
    path::{Path, PathBuf},
};

/// A photo the user picked or took: an upright JPEG file of at most 4096 pixels on its longest
/// side, without the place it was taken.
///
/// The phone deletes the file some time after the app closes. Copy it to the app's own folder
/// to keep it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Photo {
    path: PathBuf,
}

impl Photo {
    /// Point to a photo that is already a file. Platforms do this themselves; it's here for
    /// tests.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Where the file is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Why there is no photo.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PhotoError {
    /// The user changed their mind.
    Cancelled,
    /// The user doesn't let the app use the camera. They can change that in the phone's settings.
    NotAllowed,
    /// There is no camera, such as on the iOS simulator.
    NoCamera,
    /// Something went wrong.
    Failed(String),
}

impl fmt::Display for PhotoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("no photo was chosen"),
            Self::NotAllowed => f.write_str("the app isn't allowed to use the camera"),
            Self::NoCamera => f.write_str("there is no camera"),
            Self::Failed(reason) => write!(f, "couldn't get the photo: {reason}"),
        }
    }
}

impl Error for PhotoError {}

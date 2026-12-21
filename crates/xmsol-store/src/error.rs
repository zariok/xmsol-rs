//! Error type shared by the whole crate.

use std::path::PathBuf;

/// Everything that can go wrong in `xmsol-store`.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Filesystem error, with the path involved when known.
    #[error("I/O error on {path:?}: {source}")]
    Io {
        /// Path being accessed.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// JSON (profile) could not be parsed or serialised.
    #[error("invalid profile JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// TOML settings could not be parsed.
    #[error("invalid settings TOML: {0}")]
    TomlDe(#[from] toml::de::Error),
    /// TOML settings could not be serialised.
    #[error("cannot serialise settings: {0}")]
    TomlSer(#[from] toml::ser::Error),
    /// The profile was written by a newer, incompatible version.
    #[error("unsupported profile version {found} (this build supports up to {supported})")]
    UnsupportedVersion {
        /// Version found in the file.
        found: u32,
        /// Highest version this build understands.
        supported: u32,
    },
    /// The file does not look like a profile at all.
    #[error("not an xmsol profile: {0}")]
    BadFormat(String),
    /// Legacy `.xol` binary was truncated or inconsistent.
    #[error("corrupt legacy .xol file: {0}")]
    CorruptXol(String),
    /// Too many distinct game names (the legacy format caps at 65536).
    #[error("too many game names")]
    TooManyNames,
    /// The OS configuration directory could not be determined.
    #[error("cannot determine the configuration directory")]
    NoConfigDir,
    /// `Profile::create` was asked to overwrite an existing file.
    #[error("profile {0:?} already exists")]
    AlreadyExists(PathBuf),
    /// An operation needing a file path was called on an in-memory profile.
    #[error("profile has no file path")]
    NoPath,
}

impl StoreError {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        StoreError::Io {
            path: path.into(),
            source,
        }
    }
}

/// Crate result alias.
pub type Result<T> = std::result::Result<T, StoreError>;

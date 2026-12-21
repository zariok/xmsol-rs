//! Theme error type.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("{theme}: cannot read `{file}`: {source}")]
    Io {
        theme: String,
        file: String,
        #[source]
        source: std::io::Error,
    },
    #[error("{theme}: theme.toml is not valid: {message}")]
    Parse { theme: String, message: String },
    #[error("{theme}: {message}")]
    Invalid { theme: String, message: String },
    #[error("{theme}: image `{file}` cannot be decoded: {message}")]
    Image {
        theme: String,
        file: String,
        message: String,
    },
    #[error("cannot scan {}: {source}", path.display())]
    Scan {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("unknown theme `{0}`")]
    UnknownTheme(String),
}

impl ThemeError {
    pub(crate) fn invalid(theme: &str, message: impl Into<String>) -> Self {
        ThemeError::Invalid {
            theme: theme.to_owned(),
            message: message.into(),
        }
    }
}

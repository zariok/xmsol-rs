//! Error types of the rules loader.

use std::path::PathBuf;

/// A problem found in a rules file, with its location.
///
/// `line` and `column` are the parser position when the problem was detected
/// (as the C++ program reports it: 1-based line, column counted from the last
/// newline).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// File name (or the label passed to the parse function).
    pub file: String,
    /// Line number, starting at 1.
    pub line: u32,
    /// Column.
    pub column: u32,
    /// Name of the XML element being parsed, if any.
    pub element: Option<String>,
    /// Name of the attribute concerned, if any.
    pub attribute: Option<String>,
    /// What is wrong.
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}",
            self.file, self.line, self.column, self.message
        )?;
        if let Some(e) = &self.element {
            write!(f, " (element <{e}>")?;
            if let Some(a) = &self.attribute {
                write!(f, ", attribute `{a}`")?;
            }
            write!(f, ")")?;
        } else if let Some(a) = &self.attribute {
            write!(f, " (attribute `{a}`)")?;
        }
        Ok(())
    }
}

impl std::error::Error for ParseError {}

/// Error returned by the loading functions.
#[derive(Debug, thiserror::Error)]
pub enum RulesError {
    /// A file or directory could not be read.
    #[error("{}: {source}", path.display())]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// The XML (or a rule word / attribute) is invalid.
    #[error("{0}")]
    Parse(ParseError),
    /// The game parsed, but holds a value the typed model cannot represent.
    #[error("{file}: game \"{game}\": {source}")]
    Invalid {
        /// File name.
        file: String,
        /// Game name.
        game: String,
        /// The conversion error.
        source: xmsol_core::rules::LegacyError,
    },
}

//! Loader for XM Solitaire rules files (`rules/*.xml`).
//!
//! The XML reader is a port of the original C++ one (`xml.cpp` plus the
//! element handlers at the top of `game.cpp`), so every file the original
//! accepts loads here with the same result.
//!
//! # Behaviour inherited from the C++ `loadRules`
//!
//! * A directory is read by taking every `*.xml` file (not a sub-directory),
//!   in file name order (case-insensitive, as NTFS lists them), and appending
//!   the games of each file. **There is no override mechanism**: games with
//!   the same name from several files all stay in the list; [`find_game`]
//!   returns the first one with a given name (case-insensitive), so a user
//!   file sorting *before* `standard.xml` wins a lookup by name.
//! * Files are read in "text mode" and decoded by the original home-made
//!   UTF-8 reader (1 to 3 byte sequences, byte order marks ignored,
//!   no validation). UTF-16 files are not supported (neither by the original).
//! * Games without any cell element are silently dropped (`Tgame::check`).
//!
//! # Deliberate differences
//!
//! The C++ program shows one message box for the first error of a file and
//! keeps going. Here any error (unknown element/attribute/word, overlapping
//! rule words, bad syntax) makes loading fail with a [`RulesError`] carrying
//! file, line, element and attribute. [`load_dir_lenient`] skips failing files
//! instead. Also rejected: `lines="0"` (the original crashes with a division
//! by zero when such a game is started).

mod error;
mod parser;
mod words;

pub use error::{ParseError, RulesError};
use std::path::{Path, PathBuf};
use xmsol_core::rules::GameDef;
use xmsol_core::rules::legacy::LegacyGame;

/// Parse a rules document and return the raw `Tgame` values, after
/// `Tgame::check`. `file` is only used in error messages.
///
/// Returns all games found plus every diagnostic; the strict functions below
/// turn the first diagnostic into an error.
pub fn parse_legacy_lenient(bytes: &[u8], file: &str) -> (Vec<LegacyGame>, Vec<ParseError>) {
    let mut p = parser::Parser::new(file, parser::decode(bytes));
    let games = p.parse();
    (games, p.errors)
}

/// Strict version of [`parse_legacy_lenient`].
pub fn parse_legacy(bytes: &[u8], file: &str) -> Result<Vec<LegacyGame>, RulesError> {
    let (games, errors) = parse_legacy_lenient(bytes, file);
    match errors.into_iter().next() {
        Some(e) => Err(RulesError::Parse(e)),
        None => Ok(games),
    }
}

/// Parse the contents of one rules file into typed game definitions.
/// `file` is only used in error messages.
pub fn parse_bytes(bytes: &[u8], file: &str) -> Result<Vec<GameDef>, RulesError> {
    parse_legacy(bytes, file)?
        .iter()
        .map(|g| {
            GameDef::from_legacy(g).map_err(|source| RulesError::Invalid {
                file: file.to_string(),
                game: g.name.clone(),
                source,
            })
        })
        .collect()
}

/// [`parse_bytes`] for text that is already a Rust string.
pub fn parse_str(text: &str, file: &str) -> Result<Vec<GameDef>, RulesError> {
    parse_bytes(text.as_bytes(), file)
}

/// Load one rules file.
pub fn load_file(path: impl AsRef<Path>) -> Result<Vec<GameDef>, RulesError> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|source| RulesError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_bytes(&bytes, &path.display().to_string())
}

/// The `*.xml` files of a directory in the order the original loads them.
pub fn rules_files(dir: impl AsRef<Path>) -> Result<Vec<PathBuf>, RulesError> {
    let dir = dir.as_ref();
    let io = |source| RulesError::Io {
        path: dir.to_path_buf(),
        source,
    };
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let path = entry.path();
        let is_xml = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("xml"));
        if is_xml && !path.is_dir() {
            files.push(path);
        }
    }
    files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_uppercase()));
    Ok(files)
}

/// Load every `*.xml` file of a directory (see the crate documentation for
/// ordering and duplicate handling). Fails on the first bad file.
pub fn load_dir(dir: impl AsRef<Path>) -> Result<Vec<GameDef>, RulesError> {
    let mut games = Vec::new();
    for f in rules_files(dir)? {
        games.extend(load_file(f)?);
    }
    Ok(games)
}

/// Like [`load_dir`], but files that fail to load are skipped and their
/// errors returned alongside the games of the good files.
pub fn load_dir_lenient(
    dir: impl AsRef<Path>,
) -> Result<(Vec<GameDef>, Vec<RulesError>), RulesError> {
    let mut games = Vec::new();
    let mut errors = Vec::new();
    for f in rules_files(dir)? {
        match load_file(f) {
            Ok(g) => games.extend(g),
            Err(e) => errors.push(e),
        }
    }
    Ok((games, errors))
}

/// Load a single file, or a directory of files.
pub fn load_path(path: impl AsRef<Path>) -> Result<Vec<GameDef>, RulesError> {
    let path = path.as_ref();
    if path.is_dir() {
        load_dir(path)
    } else {
        load_file(path)
    }
}

/// `findGame`: the first game with this name, ignoring case.
pub fn find_game<'a>(games: &'a [GameDef], name: &str) -> Option<&'a GameDef> {
    let lower = |s: &str| s.chars().flat_map(char::to_lowercase).collect::<String>();
    let want = lower(name);
    games.iter().find(|g| lower(&g.name) == want)
}

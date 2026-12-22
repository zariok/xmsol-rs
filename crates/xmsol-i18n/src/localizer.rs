use std::collections::BTreeMap;
use std::path::Path;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

use crate::{FALLBACK_LOCALE, id_to_key};

macro_rules! bundled {
    ($($loc:literal),* $(,)?) => {
        &[$((
            $loc,
            include_str!(concat!("../../../assets/i18n/", $loc, "/xmsol.ftl")),
            include_str!(concat!("../../../assets/i18n/", $loc, "/app.ftl")),
        )),*]
    };
}

/// Catalogues compiled into the binary: `(locale, xmsol.ftl, app.ftl)`. The first is generated
/// from the original's language files, the second holds the strings the port added.
pub const BUNDLED: &[(&str, &str, &str)] = bundled!(
    "en", "be", "ca", "cs", "de", "es", "fr", "it", "pl", "ru", "sr-Latn", "sv"
);

/// Extra catalogues (the readable game rules, `guide.ftl`) appended to the main one of their
/// locale. Languages without one show those texts in English.
pub const BUNDLED_GUIDES: &[(&str, &str)] =
    &[("en", include_str!("../../../assets/i18n/en/guide.ftl"))];

/// Errors loading catalogues.
#[derive(Debug, thiserror::Error)]
pub enum I18nError {
    /// File system error.
    #[error("{path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The locale tag is not a valid BCP-47 tag.
    #[error("invalid locale tag {0:?}")]
    BadLocale(String),
    /// The Fluent source has syntax errors.
    #[error("{locale}: Fluent syntax errors: {errors}")]
    Syntax {
        /// Locale.
        locale: String,
        /// Description of the errors.
        errors: String,
    },
    /// No English catalogue was found (it is the fallback).
    #[error("no English catalogue (`en/xmsol.ftl`) found")]
    NoFallback,
}

/// A language that can be selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    /// BCP-47 tag, also the directory name (`cs`, `sr-Latn`...).
    pub code: String,
    /// Name in the language itself (`Čeština`).
    pub native_name: String,
}

/// A message argument.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// Text.
    Str(String),
    /// Integer.
    Int(i64),
    /// Floating point number.
    Float(f64),
}

impl From<&str> for Arg {
    fn from(v: &str) -> Self {
        Arg::Str(v.to_string())
    }
}
impl From<String> for Arg {
    fn from(v: String) -> Self {
        Arg::Str(v)
    }
}
impl From<i64> for Arg {
    fn from(v: i64) -> Self {
        Arg::Int(v)
    }
}
impl From<i32> for Arg {
    fn from(v: i32) -> Self {
        Arg::Int(v.into())
    }
}
impl From<u32> for Arg {
    fn from(v: u32) -> Self {
        Arg::Int(v.into())
    }
}
impl From<usize> for Arg {
    fn from(v: usize) -> Self {
        Arg::Int(v as i64)
    }
}
impl From<f64> for Arg {
    fn from(v: f64) -> Self {
        Arg::Float(v)
    }
}

/// Named arguments for a message.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args(Vec<(String, Arg)>);

impl Args {
    /// No arguments.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a named argument (`name` without the `$`).
    pub fn with(mut self, name: &str, value: impl Into<Arg>) -> Self {
        self.0.push((name.to_string(), value.into()));
        self
    }

    /// Positional arguments for converted printf messages: `$arg1`, `$arg2`...
    pub fn positional<I, A>(values: I) -> Self
    where
        I: IntoIterator<Item = A>,
        A: Into<Arg>,
    {
        let mut a = Args::new();
        for (i, v) in values.into_iter().enumerate() {
            a = a.with(&format!("arg{}", i + 1), v);
        }
        a
    }

    fn to_fluent(&self) -> FluentArgs<'_> {
        let mut f = FluentArgs::new();
        for (k, v) in &self.0 {
            match v {
                Arg::Str(s) => f.set(k.as_str(), FluentValue::from(s.as_str())),
                Arg::Int(i) => f.set(k.as_str(), FluentValue::from(*i)),
                Arg::Float(x) => f.set(k.as_str(), FluentValue::from(*x)),
            }
        }
        f
    }
}

type Bundle = FluentBundle<FluentResource>;

struct Catalog {
    language: Language,
    bundle: Bundle,
}

/// Translator with English fallback.  Never panics on missing keys.
pub struct Localizer {
    catalogs: BTreeMap<String, Catalog>,
    current: String,
}

impl std::fmt::Debug for Localizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Localizer")
            .field("languages", &self.catalogs.keys().collect::<Vec<_>>())
            .field("current", &self.current)
            .finish()
    }
}

fn make_catalog(locale: &str, source: &str) -> Result<Catalog, I18nError> {
    let langid: LanguageIdentifier = locale
        .parse()
        .map_err(|_| I18nError::BadLocale(locale.to_string()))?;
    let res =
        FluentResource::try_new(source.to_string()).map_err(|(_, errs)| I18nError::Syntax {
            locale: locale.to_string(),
            errors: format!("{errs:?}"),
        })?;
    let mut bundle = FluentBundle::new_concurrent(vec![langid]);
    bundle.set_use_isolating(false);
    // overriding is not expected; report duplicates as syntax errors
    bundle.add_resource(res).map_err(|errs| I18nError::Syntax {
        locale: locale.to_string(),
        errors: format!("{errs:?}"),
    })?;
    let native_name = bundle
        .get_message("language-name")
        .and_then(|m| m.value())
        .map(|p| {
            let mut errs = vec![];
            bundle.format_pattern(p, None, &mut errs).into_owned()
        })
        .unwrap_or_else(|| locale.to_string());
    Ok(Catalog {
        language: Language {
            code: locale.to_string(),
            native_name,
        },
        bundle,
    })
}

impl Localizer {
    fn from_sources<'a>(
        sources: impl IntoIterator<Item = (String, std::borrow::Cow<'a, str>)>,
    ) -> Result<Self, I18nError> {
        let mut catalogs = BTreeMap::new();
        for (loc, src) in sources {
            let c = make_catalog(&loc, &src)?;
            catalogs.insert(loc, c);
        }
        if !catalogs.contains_key(FALLBACK_LOCALE) {
            return Err(I18nError::NoFallback);
        }
        Ok(Self {
            catalogs,
            current: FALLBACK_LOCALE.to_string(),
        })
    }

    /// All bundled languages, current language English.
    pub fn bundled() -> Self {
        Self::from_sources(BUNDLED.iter().map(|(l, s, app)| {
            let guide = BUNDLED_GUIDES
                .iter()
                .find(|g| g.0 == *l)
                .map_or("", |g| g.1);
            (l.to_string(), format!("{s}\n{app}\n{guide}").into())
        }))
        .expect("bundled catalogues are valid (checked by tests)")
    }

    /// Load every `<dir>/<locale>/xmsol.ftl`, with the `app.ftl` and `guide.ftl` beside it if
    /// there.  `en` is required.
    pub fn from_dir(dir: &Path) -> Result<Self, I18nError> {
        let ioerr = |p: &Path, source| I18nError::Io {
            path: p.display().to_string(),
            source,
        };
        let mut sources = Vec::new();
        for e in std::fs::read_dir(dir).map_err(|e| ioerr(dir, e))? {
            let e = e.map_err(|e| ioerr(dir, e))?;
            let file = e.path().join("xmsol.ftl");
            if file.is_file() {
                let loc = e.file_name().to_string_lossy().into_owned();
                let mut src = std::fs::read_to_string(&file).map_err(|e| ioerr(&file, e))?;
                for extra in ["app.ftl", "guide.ftl"].map(|f| e.path().join(f)) {
                    if extra.is_file() {
                        src.push('\n');
                        src.push_str(
                            &std::fs::read_to_string(&extra).map_err(|e| ioerr(&extra, e))?,
                        );
                    }
                }
                sources.push((loc, src.into()));
            }
        }
        Self::from_sources(sources)
    }

    /// Available languages, English first and the rest sorted by code.
    pub fn languages(&self) -> Vec<Language> {
        let mut v: Vec<Language> = self.catalogs.values().map(|c| c.language.clone()).collect();
        v.sort_by(|a, b| {
            (a.code != FALLBACK_LOCALE, &a.code).cmp(&(b.code != FALLBACK_LOCALE, &b.code))
        });
        v
    }

    /// Code of the selected language.
    pub fn language(&self) -> &str {
        &self.current
    }

    /// Select a language by code.  Accepts a case-insensitive exact code or a
    /// bare primary subtag (`sr` selects `sr-Latn`).  Returns false (and keeps
    /// the selection) if unknown.
    pub fn set_language(&mut self, code: &str) -> bool {
        let want = code.replace('_', "-").to_ascii_lowercase();
        let primary = want.split('-').next().unwrap_or("").to_string();
        let found = self
            .catalogs
            .keys()
            .find(|k| k.to_ascii_lowercase() == want)
            .or_else(|| {
                self.catalogs
                    .keys()
                    .find(|k| k.to_ascii_lowercase().split('-').next() == Some(&primary))
            })
            .cloned();
        match found {
            Some(k) => {
                self.current = k;
                true
            }
            None => false,
        }
    }

    fn lookup(&self, locale: &str, key: &str, args: Option<&FluentArgs>) -> Option<String> {
        let b = &self.catalogs.get(locale)?.bundle;
        let pattern = b.get_message(key)?.value()?;
        let mut errs = vec![];
        Some(b.format_pattern(pattern, args, &mut errs).into_owned())
    }

    /// True if the selected language itself (not the English fallback) has the key.
    pub fn has_own(&self, key: &str) -> bool {
        self.catalogs
            .get(&self.current)
            .is_some_and(|c| c.bundle.has_message(key))
    }

    /// Translate `key` with arguments in English, whatever the selected language.
    pub fn tr_english(&self, key: &str, args: &Args) -> String {
        self.lookup(FALLBACK_LOCALE, key, Some(&args.to_fluent()))
            .unwrap_or_else(|| key.to_string())
    }

    /// True if the key exists in the selected language or English.
    pub fn has(&self, key: &str) -> bool {
        self.catalogs
            .get(&self.current)
            .is_some_and(|c| c.bundle.has_message(key))
            || self
                .catalogs
                .get(FALLBACK_LOCALE)
                .is_some_and(|c| c.bundle.has_message(key))
    }

    /// Translate `key`; falls back to English, then to the key itself.
    pub fn tr(&self, key: &str) -> String {
        self.tr_opt(key, None)
    }

    /// Translate with arguments.
    pub fn tr_args(&self, key: &str, args: &Args) -> String {
        self.tr_opt(key, Some(&args.to_fluent()))
    }

    fn tr_opt(&self, key: &str, args: Option<&FluentArgs>) -> String {
        self.lookup(&self.current, key, args)
            .or_else(|| self.lookup(FALLBACK_LOCALE, key, args))
            .unwrap_or_else(|| key.to_string())
    }

    /// Translate a legacy numeric id.
    pub fn tr_id(&self, id: u32) -> String {
        self.tr(&id_to_key(id))
    }

    /// Translate a legacy id with printf-style positional arguments
    /// (`$arg1`, `$arg2`...).
    pub fn tr_id_args(&self, id: u32, args: &Args) -> String {
        self.tr_args(&id_to_key(id), args)
    }
}

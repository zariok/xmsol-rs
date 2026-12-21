//! Conversion of the legacy XM Solitaire `.lng` language files to Fluent.
//!
//! The original program loads `language\<Name>.lng` files with the Windows
//! "ANSI" code page of the machine, so the files are *not* UTF-8 and carry no
//! encoding marker.  The code page is therefore fixed per language here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use encoding_rs::Encoding;

use crate::id_to_key;

/// Description of one legacy language file.
#[derive(Debug, Clone, Copy)]
pub struct LegacyLang {
    /// File stem of the `.lng` file; `Česky` is matched by its `esky` suffix.
    pub stem: &'static str,
    /// BCP-47 locale tag.
    pub locale: &'static str,
    /// Native name of the language.
    pub native_name: &'static str,
    /// Windows code page of the file.
    pub encoding: &'static Encoding,
}

/// All legacy languages (English comes from `xmsol.lng` and the C++ sources).
pub fn legacy_languages() -> Vec<LegacyLang> {
    let c1250 = encoding_rs::WINDOWS_1250;
    let c1251 = encoding_rs::WINDOWS_1251;
    let c1252 = encoding_rs::WINDOWS_1252;
    let l = |stem, locale, native_name, encoding| LegacyLang {
        stem,
        locale,
        native_name,
        encoding,
    };
    vec![
        l("Belarusian", "be", "Беларуская", c1251),
        l("Catalan", "ca", "Català", c1252),
        l("Česky", "cs", "Čeština", c1250),
        l("Deutsch", "de", "Deutsch", c1252),
        l("Espanol", "es", "Español", c1252),
        l("French", "fr", "Français", c1252),
        l("Italiano", "it", "Italiano", c1252),
        l("Polski", "pl", "Polski", c1250),
        l("Russian", "ru", "Русский", c1251),
        l("Srpski", "sr-Latn", "Srpski", c1250),
        l("Swedish", "sv", "Svenska", c1252),
    ]
}

/// Errors of the conversion.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    /// I/O failure.
    #[error("{path}: {source}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
    /// The file contains bytes invalid in its code page.
    #[error("{0}: bytes invalid for the expected code page")]
    BadEncoding(String),
    /// A line is not `id=text`.
    #[error("{file}: line {line}: cannot parse")]
    BadLine {
        /// File name.
        file: String,
        /// 1-based line.
        line: usize,
    },
    /// A language file was not found.
    #[error("language file for {0} not found")]
    Missing(String),
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> ConvertError + '_ {
    move |source| ConvertError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Decode with a code page, failing on any undecodable byte.
pub fn decode(bytes: &[u8], enc: &'static Encoding, name: &str) -> Result<String, ConvertError> {
    enc.decode_without_bom_handling_and_without_replacement(bytes)
        .map(|c| c.into_owned())
        .ok_or_else(|| ConvertError::BadEncoding(name.to_string()))
}

/// Parse `.lng` text with the same rules as `lang.cpp`: `;`/`#` comments,
/// `id[ ]=text`, escapes `\n \r \t \0`, `\<newline>` continuation.
/// Lines with only whitespace are ignored.  Returns `(id, raw text)` pairs.
pub fn parse_lng(text: &str, name: &str) -> Result<Vec<(u32, String)>, ConvertError> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    let mut line = 1usize;
    loop {
        // Collect one logical line, honouring backslash-newline continuation.
        let mut buf = String::new();
        loop {
            match chars.next() {
                None => break,
                Some('\r') => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    break;
                }
                Some('\n') => break,
                Some('\\') => match chars.peek().copied() {
                    Some('\r') => {
                        chars.next();
                        if chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                        line += 1;
                    }
                    Some('\n') => {
                        chars.next();
                        line += 1;
                    }
                    Some('0') => {
                        chars.next();
                        buf.push('\0');
                    }
                    Some('n') => {
                        chars.next();
                        buf.push('\n');
                    }
                    Some('r') => {
                        chars.next();
                        buf.push('\r');
                    }
                    Some('t') => {
                        chars.next();
                        buf.push('\t');
                    }
                    Some(c) => {
                        chars.next();
                        buf.push(c);
                    }
                    None => buf.push('\\'),
                },
                Some(c) => buf.push(c),
            }
        }
        let t = buf.trim_start();
        if !t.is_empty() && !t.starts_with(';') && !t.starts_with('#') {
            let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 {
                return Err(ConvertError::BadLine {
                    file: name.to_string(),
                    line,
                });
            }
            let id: u32 = t[..digits].parse().map_err(|_| ConvertError::BadLine {
                file: name.to_string(),
                line,
            })?;
            let rest = t[digits..].trim_start_matches([' ', '\t']);
            let rest = rest.strip_prefix('=').unwrap_or(rest);
            out.push((id, rest.to_string()));
        }
        line += 1;
        if chars.peek().is_none() {
            break;
        }
    }
    Ok(out)
}

/// Remove `&` accelerator markers (`&&` becomes `&`, `(&X)` is dropped).
pub fn strip_accelerators(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '&' {
            if cs.get(i + 1) == Some(&'&') {
                out.push('&');
                i += 2;
                continue;
            }
            // "(&X)" suffix style used by some CJK/Western translations
            if out.ends_with('(') && cs.get(i + 2) == Some(&')') {
                out.pop();
                while out.ends_with(' ') {
                    out.pop();
                }
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }
        out.push(cs[i]);
        i += 1;
    }
    out
}

/// Count printf placeholders (`%s`, `%d`, `%u`) in a raw legacy string.
pub fn count_printf(s: &str) -> usize {
    let cs: Vec<char> = s.chars().collect();
    let mut n = 0;
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '%' {
            match cs.get(i + 1) {
                Some('%') => i += 1,
                Some('s' | 'd' | 'u') => n += 1,
                _ => {}
            }
        }
        i += 1;
    }
    n
}

/// Convert a raw legacy message to a Fluent pattern (single line).
///
/// Strips accelerators, turns printf placeholders into `{ $argN }`,
/// control characters into string-literal placeables, and trims.
pub fn to_fluent_pattern(raw: &str, strip_amp: bool) -> String {
    let text = if strip_amp {
        strip_accelerators(raw)
    } else {
        raw.to_string()
    };
    let text = text.trim();
    let mut out = String::new();
    let cs: Vec<char> = text.chars().collect();
    let mut arg = 0;
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        match c {
            '%' => match cs.get(i + 1) {
                Some('%') => {
                    out.push('%');
                    i += 1;
                }
                Some('s' | 'd' | 'u') => {
                    arg += 1;
                    let _ = write!(out, "{{ $arg{arg} }}");
                    i += 1;
                }
                _ => out.push('%'),
            },
            '\n' => out.push_str("{ \"\\u000A\" }"),
            '\r' => out.push_str("{ \"\\u000D\" }"),
            '\t' => out.push_str("{ \"\\u0009\" }"),
            // the NUL separators of file filters become '|'
            '\0' => out.push('|'),
            '{' => out.push_str("{ \"{\" }"),
            '}' => out.push_str("{ \"}\" }"),
            c => out.push(c),
        }
        i += 1;
    }
    // A pattern must not begin with characters that parse as syntax.
    if out.starts_with(['[', '*', '.']) {
        let first: String = out.chars().take(1).collect();
        out = format!("{{ \"{first}\" }}{}", &out[1..]);
    }
    out
}

/// One translated language ready for output.
#[derive(Debug, Clone)]
pub struct LangData {
    /// Locale tag.
    pub locale: String,
    /// Native display name.
    pub native_name: String,
    /// id -> raw (unescaped, unconverted) text.
    pub messages: BTreeMap<u32, String>,
}

/// Render a Fluent file.
pub fn render_ftl(data: &LangData, is_english: bool) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# XM-rs Solitaire strings, locale `{}`.", data.locale);
    s.push_str(
        "# GENERATED by `cargo run -p xmsol-i18n --bin lng2ftl` from the legacy .lng files.\n",
    );
    s.push_str(
        "# Keys are `m-<legacy id>`; placeholders are `$arg1`, `$arg2`... in printf order.\n",
    );
    s.push_str("# Accelerator `&` markers were removed.  File filters use `|` instead of NUL.\n\n");
    let _ = writeln!(s, "language-name = {}", data.native_name);
    for (id, raw) in &data.messages {
        let pat = to_fluent_pattern(raw, true);
        if pat.is_empty() {
            continue;
        }
        if is_english && let Some(c) = comment_for(*id) {
            let _ = write!(s, "\n# {c}\n");
        }
        let _ = writeln!(s, "{} = {}", id_to_key(*id), pat);
    }
    s
}

fn comment_for(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => "Standard dialog buttons",
        11 => "Dialog and window titles",
        20 => "Options dialog title",
        97 => "Key names",
        201 => "Menu commands",
        400 => "Menu / submenu titles",
        501 => "File filter (| separates the pairs and entries)",
        510 => "Dialog controls",
        538 => "Best scores",
        650 => "Game list columns",
        680 => "Status bar",
        730 => "Error messages",
        900 => "Rule description (game info)",
        960 => "Statistics",
        1000 => "Rank / suit / sequence / group / cell / pair words",
        1203 => "Tooltips (1000 + command id)",
        _ => return None,
    })
}

/// Result of a conversion run.
#[derive(Debug, Default)]
pub struct Report {
    /// Messages: warnings about the originals.
    pub warnings: Vec<String>,
    /// locale -> number of keys.
    pub counts: BTreeMap<String, usize>,
    /// (locale, id) of placeholder-count mismatches against English.
    pub placeholder_mismatches: Vec<(String, u32)>,
}

/// Extract English strings from the C++ sources (`lng(N, "...")` and
/// `msglng`) and the word tables.  Returns id -> text.
pub fn scan_cpp(source_dir: &Path) -> Result<BTreeMap<u32, String>, ConvertError> {
    let mut map = BTreeMap::new();
    for f in ["game.cpp", "save.cpp", "xmsol.cpp"] {
        let p = source_dir.join(f);
        let bytes = std::fs::read(&p).map_err(io(&p))?;
        let src: String = bytes.iter().map(|&b| b as char).collect();
        scan_calls(&src, &mut map);
        scan_tables(&src, &mut map);
    }
    Ok(map)
}

fn unescape_c(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => o.push('\n'),
                Some('t') => o.push('\t'),
                Some('0') => o.push('\0'),
                Some('r') => o.push('\r'),
                Some(x) => {
                    o.push('\\');
                    o.push(x)
                }
                None => {}
            }
        } else {
            o.push(c);
        }
    }
    o
}

fn scan_calls(src: &str, map: &mut BTreeMap<u32, String>) {
    for key in ["lng(", "msglng("] {
        let mut rest = src;
        while let Some(p) = rest.find(key) {
            rest = &rest[p + key.len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                continue;
            }
            let after = rest[digits.len()..].trim_start();
            let Some(after) = after.strip_prefix(',') else {
                continue;
            };
            let after = after.trim_start();
            let after = after.strip_prefix("_T(").unwrap_or(after);
            let Some(after) = after.strip_prefix('"') else {
                continue;
            };
            let mut end = 0;
            let b = after.as_bytes();
            while end < b.len() && b[end] != b'"' {
                if b[end] == b'\\' {
                    end += 1;
                }
                end += 1;
            }
            if end >= b.len() {
                continue;
            }
            let id: u32 = digits.parse().unwrap();
            // keep the first literal per id; later differing ones are warnings elsewhere
            map.entry(id).or_insert_with(|| unescape_c(&after[..end]));
        }
    }
}

fn scan_tables(src: &str, map: &mut BTreeMap<u32, String>) {
    let tables: [(&str, u32); 8] = [
        ("rankWord", 1000),
        ("colorWord", 1030),
        ("suitWord", 1050),
        ("seqWord", 1060),
        ("groupWord", 1080),
        ("cellWord", 1100),
        ("pairWord", 1120),
        ("colNames", 650),
    ];
    for (name, base) in tables {
        let pat = format!("*{name}");
        let Some(p) = src.find(&pat) else { continue };
        let Some(o) = src[p..].find('{') else {
            continue;
        };
        let body = &src[p + o + 1..];
        let Some(e) = body.find('}') else { continue };
        let mut idx = 0;
        let mut in_str = false;
        let mut cur = String::new();
        for c in body[..e].chars() {
            if c == '"' {
                if in_str {
                    map.entry(base + idx)
                        .or_insert_with(|| std::mem::take(&mut cur));
                    cur.clear();
                    idx += 1;
                }
                in_str = !in_str;
            } else if in_str {
                cur.push(c);
            }
        }
    }
}

/// Check that every string literal of the `.rc` menus/dialogs is found among
/// the English values (modulo accelerators).
pub fn check_rc(
    source_dir: &Path,
    english: &BTreeMap<u32, String>,
) -> Result<Vec<String>, ConvertError> {
    let p = source_dir.join("xmsol.rc");
    let bytes = std::fs::read(&p).map_err(io(&p))?;
    let rc: String = bytes.iter().map(|&b| b as char).collect();
    let values: BTreeSet<String> = english.values().map(|v| strip_accelerators(v)).collect();
    let mut bad = Vec::new();
    for line in rc.lines() {
        let t = line.trim_start();
        let is_ui = [
            "MENUITEM \"",
            "POPUP \"",
            "LTEXT ",
            "CTEXT ",
            "RTEXT ",
            "CAPTION ",
            "PUSHBUTTON ",
            "CONTROL ",
            "GROUPBOX ",
            "DEFPUSHBUTTON ",
        ]
        .iter()
        .any(|k| t.starts_with(k));
        if !is_ui {
            continue;
        }
        let Some(a) = t.find('"') else { continue };
        let Some(b) = t[a + 1..].find('"') else {
            continue;
        };
        let s = &t[a + 1..a + 1 + b];
        let stripped = strip_accelerators(s);
        let trivial = stripped.trim().len() <= 1
            || matches!(
                stripped.as_str(),
                "..." | ". . ." | "List1" | "XM Solitaire" | "ms" | "https://plastovicka.github.io"
            )
            || stripped.starts_with("(C)");
        if !trivial && !values.contains(&stripped) {
            bad.push(stripped);
        }
    }
    Ok(bad)
}

/// English supplement for ids that exist only in a translation.
const ENGLISH_EXTRA: &[(u32, &str)] = &[
    (739, "File %s not found"),
    (510, "(C) 2005-2024  Petr Lastovicka"),
];

/// Run the whole conversion.
pub fn run(source_dir: &Path, out_dir: &Path) -> Result<Report, ConvertError> {
    let mut report = Report::default();
    let lang_dir = source_dir.join("language");

    // --- English ---
    let p = lang_dir.join("xmsol.lng");
    let bytes = std::fs::read(&p).map_err(io(&p))?;
    let text = decode(&bytes, encoding_rs::WINDOWS_1252, "xmsol.lng")?;
    let mut en: BTreeMap<u32, String> = parse_lng(&text, "xmsol.lng")?.into_iter().collect();
    let cpp = scan_cpp(&source_dir.join("source"))?;
    for (id, s) in &cpp {
        match en.get(id) {
            None => {
                report
                    .warnings
                    .push(format!("en: id {id} only in C++ ({s:?}); added"));
                en.insert(*id, s.clone());
            }
            Some(t) if t != s => report.warnings.push(format!(
                "en: id {id} differs: xmsol.lng={t:?} C++={s:?} (kept xmsol.lng)"
            )),
            _ => {}
        }
    }
    en.remove(&ENGLISH_HELPFILE_ID);
    for (id, s) in ENGLISH_EXTRA {
        en.entry(*id).or_insert_with(|| (*s).to_string());
    }
    for s in check_rc(&source_dir.join("source"), &en)? {
        report
            .warnings
            .push(format!("en: xmsol.rc string not in English table: {s:?}"));
    }

    let en_data = LangData {
        locale: "en".into(),
        native_name: "English".into(),
        messages: en.clone(),
    };
    write_ftl(out_dir, &en_data, true)?;
    report.counts.insert("en".into(), en.len());

    // --- translations ---
    let files: Vec<PathBuf> = std::fs::read_dir(&lang_dir)
        .map_err(io(&lang_dir))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "lng"))
        .collect();
    for l in legacy_languages() {
        let path = files
            .iter()
            .find(|p| {
                let stem = p.file_stem().unwrap().to_string_lossy();
                stem == l.stem || (l.stem.ends_with("esky") && stem.ends_with("esky"))
            })
            .ok_or_else(|| ConvertError::Missing(l.stem.to_string()))?;
        let bytes = std::fs::read(path).map_err(io(path))?;
        let text = decode(&bytes, l.encoding, l.stem)?;
        let mut messages = BTreeMap::new();
        for (id, v) in parse_lng(&text, l.stem)? {
            if id == ENGLISH_HELPFILE_ID {
                continue;
            }
            if messages.insert(id, v).is_some() {
                report
                    .warnings
                    .push(format!("{}: duplicate id {id}", l.locale));
            }
        }
        for (id, v) in &messages {
            match en.get(id) {
                None => report
                    .warnings
                    .push(format!("{}: id {id} has no English", l.locale)),
                Some(e) if count_printf(e) != count_printf(v) => {
                    report
                        .placeholder_mismatches
                        .push((l.locale.to_string(), *id));
                    report.warnings.push(format!(
                        "{}: id {id} placeholder mismatch: en={e:?} {}={v:?}",
                        l.locale, l.locale
                    ));
                }
                _ => {}
            }
        }
        let n = messages.len();
        report.counts.insert(l.locale.to_string(), n);
        let data = LangData {
            locale: l.locale.into(),
            native_name: l.native_name.into(),
            messages,
        };
        write_ftl(out_dir, &data, false)?;
    }
    Ok(report)
}

/// Legacy id of the help-file name (`en.chm`), not used by the port.
pub const ENGLISH_HELPFILE_ID: u32 = 13;

fn write_ftl(out_dir: &Path, data: &LangData, is_english: bool) -> Result<(), ConvertError> {
    let dir = out_dir.join(&data.locale);
    std::fs::create_dir_all(&dir).map_err(io(&dir))?;
    let p = dir.join("xmsol.ftl");
    std::fs::write(&p, render_ftl(data, is_english)).map_err(io(&p))
}

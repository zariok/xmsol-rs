//! The readable rules of the Rules window: [`xmsol_core::guide`] sections turned into text.

use xmsol_core::guide::{self, Arg, Phrase};
use xmsol_core::rules::GameDef;
use xmsol_i18n::{Arg as FArg, Args};

use crate::strings::Tr;

/// One translated section.
#[derive(Clone, Debug, PartialEq)]
pub struct GuideSection {
    pub title: String,
    /// Board piles the section is about.
    pub piles: Vec<usize>,
    /// One sentence per bullet.
    pub lines: Vec<String>,
}

/// Translate one phrase (nested phrases first).
pub fn phrase_text(p: &Phrase, tr: &Tr) -> String {
    let mut args = Args::new();
    for (name, a) in &p.args {
        let v: FArg = match a {
            Arg::Num(n) => FArg::Int(*n as i64),
            Arg::Word(w) => FArg::Str((*w).to_owned()),
            Arg::Phrase(q) => FArg::Str(phrase_text(q, tr)),
            Arg::List(v) => FArg::Str(list_text(v, "guide-list-or", tr)),
            Arg::AndList(v) => FArg::Str(list_text(v, "guide-list-and", tr)),
        };
        args = args.with(name, v);
    }
    tr.guide(p.key, &args)
}

/// "a, b or c".
fn list_text(v: &[Phrase], last_key: &str, tr: &Tr) -> String {
    let items: Vec<String> = v.iter().map(|p| phrase_text(p, tr)).collect();
    let Some((last, rest)) = items.split_last() else {
        return String::new();
    };
    let Some(head) = rest
        .iter()
        .cloned()
        .reduce(|a, b| tr.guide("guide-list-comma", &Args::new().with("a", a).with("b", b)))
    else {
        return last.clone();
    };
    tr.guide(
        last_key,
        &Args::new().with("a", head).with("b", last.clone()),
    )
}

/// The readable rules of `def` in the selected language.
pub fn guide_sections(def: &GameDef, tr: &Tr) -> Vec<GuideSection> {
    guide::guide(def)
        .iter()
        .map(|s| GuideSection {
            title: phrase_text(&s.title, tr),
            piles: s.piles.clone(),
            lines: s.lines.iter().map(|l| phrase_text(l, tr)).collect(),
        })
        .collect()
}

/// The sections as Markdown (headings and bullets), for tests and export.
pub fn guide_markdown(sections: &[GuideSection]) -> String {
    let mut out = String::new();
    for s in sections {
        out.push_str("### ");
        out.push_str(&s.title);
        out.push_str("\n\n");
        for l in &s.lines {
            out.push_str("- ");
            out.push_str(l);
            out.push('\n');
        }
        out.push('\n');
    }
    out
}

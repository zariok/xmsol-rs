//! Translation helper: the legacy numeric ids come from the Fluent catalogues, strings the port
//! added have an English default that a catalogue may override with an `app-...` key.

use xmsol_i18n::{Args, Language, Localizer, id_to_key};

pub struct Tr {
    loc: Localizer,
}

impl Tr {
    pub fn new(language: &str) -> Tr {
        let mut loc = Localizer::bundled();
        if !language.is_empty() {
            loc.set_language(language);
        }
        Tr { loc }
    }

    pub fn language(&self) -> &str {
        self.loc.language()
    }

    pub fn set_language(&mut self, code: &str) -> bool {
        self.loc.set_language(code)
    }

    pub fn languages(&self) -> Vec<Language> {
        self.loc.languages()
    }

    /// A legacy message id (menu text, tooltip, dialog caption...).
    pub fn id(&self, id: u32) -> String {
        self.loc.tr_id(id)
    }

    /// A legacy message id with printf-style arguments.
    pub fn id_args(&self, id: u32, args: &Args) -> String {
        self.loc.tr_id_args(id, args)
    }

    /// A string the original does not have: the catalogue key `key` if present, else `default`.
    pub fn s(&self, key: &str, default: &str) -> String {
        if self.loc.has(key) {
            self.loc.tr(key)
        } else {
            default.to_owned()
        }
    }

    /// An added string (`app.ftl`) with arguments.
    pub fn args(&self, key: &str, args: &Args) -> String {
        self.loc.tr_args(key, args)
    }

    /// A message of the readable rules (`guide.ftl`): in the selected language if it has
    /// those messages, else all in English, so a sentence never mixes two languages.
    pub fn guide(&self, key: &str, args: &Args) -> String {
        if self.loc.has_own("guide-title-goal") {
            self.loc.tr_args(key, args)
        } else {
            self.loc.tr_english(key, args)
        }
    }

    /// Like [`Tr::id`] but `default` if the id is unknown.
    pub fn id_or(&self, id: u32, default: &str) -> String {
        let key = id_to_key(id);
        if self.loc.has(&key) {
            self.loc.tr(&key)
        } else {
            default.to_owned()
        }
    }
}

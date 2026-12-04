//! The language of the sentences the board writes itself: reminders, questions, refusals, and
//! history. It follows the language saved in the display preferences: `ja` gives Japanese,
//! anything else, and no saved language, gives English. Rule ids, kinds, commands, options, IDs,
//! and JSON keys are never translated.

use std::path::Path;

use super::preferences::PreferencesStore;

/// A language the board's own sentences are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Ja,
}

impl Lang {
    /// The language for a saved locale; English when there is none.
    pub fn from_locale(locale: Option<&str>) -> Lang {
        match locale {
            Some("ja") => Lang::Ja,
            _ => Lang::En,
        }
    }

    /// `en` or `ja`, by language.
    pub fn pick<'a>(self, en: &'a str, ja: &'a str) -> &'a str {
        match self {
            Lang::En => en,
            Lang::Ja => ja,
        }
    }
}

/// The language saved under the data area that holds `shared`, English included, or `None`
/// when no usable file is saved. Read on every call, so a change applies to the next use.
pub(crate) fn saved_language(shared: &Path) -> Option<String> {
    PreferencesStore::new(shared.parent()?)
        .read_saved()
        .map(|saved| saved.locale)
}

/// The language the board writes its own questions in: Japanese when the saved language is
/// Japanese, English otherwise. Needs no running server.
pub(crate) fn saved_lang(shared: &Path) -> Lang {
    Lang::from_locale(saved_language(shared).as_deref())
}

/// [`saved_lang`] for the data area `data_dir` itself, the folder that holds `shared`.
pub(crate) fn saved_lang_in(data_dir: &Path) -> Lang {
    let saved = PreferencesStore::new(data_dir).read_saved();
    Lang::from_locale(saved.map(|saved| saved.locale).as_deref())
}

//! The words of the tray icon's menu and of its question when quitting
//! (docs/concept-app-window.md section 9.2). They live with the other texts in `web/lang`, one file
//! per language, and are read from the files the program carries; the language is the system's,
//! since the page's own choice is kept in the browser, where the server cannot read it.

use crate::server::{Busy, embedded_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
    French,
    Italian,
    Spanish,
}

impl Language {
    fn file(self) -> &'static str {
        match self {
            Language::English => "lang/en.js",
            Language::German => "lang/de.js",
            Language::French => "lang/fr.js",
            Language::Italian => "lang/it.js",
            Language::Spanish => "lang/es.js",
        }
    }

    /// The language of a Windows language id (`GetUserDefaultUILanguage`): its low ten bits name the
    /// language, the rest the country. Any other language reads English.
    pub fn of_language_id(id: u16) -> Language {
        match id & 0x3ff {
            0x07 => Language::German,
            0x0c => Language::French,
            0x10 => Language::Italian,
            0x0a => Language::Spanish,
            _ => Language::English,
        }
    }
}

/// The language Windows shows its own texts in, which the question's *Yes* and *No* are in too.
#[cfg(windows)]
pub fn system_language() -> Language {
    // SAFETY: takes and returns plain numbers
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    Language::of_language_id(id)
}

/// The text of `key` in `language`, with each `{name}` replaced; the key itself if there is none,
/// which the language test of the page rules out.
pub fn text(language: Language, key: &str, values: &[(&str, &str)]) -> String {
    let source = embedded_text(language.file()).unwrap_or_default();
    let mut text = find(&source, key).unwrap_or_else(|| key.to_string());
    for (name, value) in values {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// The value of `"key": "…"` in a language file, as the page reads it.
fn find(source: &str, key: &str) -> Option<String> {
    let start = source.find(&format!("\"{key}\": \""))? + key.len() + 5;
    let mut text = String::new();
    let mut characters = source[start..].chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => return Some(text),
            '\\' => text.push(characters.next()?),
            other => text.push(other),
        }
    }
    None
}

/// What runs, in words, for the question: "a search, a recording".
fn running_list(language: Language, busy: &Busy) -> String {
    let word = |key: &str| text(language, key, &[]);
    let held = match busy.held {
        0 => None,
        1 => Some(word("tray.what.heldOne")),
        count => Some(text(
            language,
            "tray.what.held",
            &[("n", &count.to_string())],
        )),
    };
    [
        (busy.search, "tray.what.search"),
        (busy.reading, "tray.what.reading"),
        (busy.object_lists, "tray.what.lists"),
        (busy.recording, "tray.what.recording"),
        (busy.capture, "tray.what.capture"),
    ]
    .into_iter()
    .filter(|(running, _)| *running)
    .map(|(_, key)| word(key))
    .chain(held)
    .collect::<Vec<_>>()
    .join(", ")
}

/// The question before quitting while something runs.
pub fn quit_question(language: Language, busy: &Busy) -> String {
    text(
        language,
        "tray.ask",
        &[("list", &running_list(language, busy))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Language; 5] = [
        Language::English,
        Language::German,
        Language::French,
        Language::Italian,
        Language::Spanish,
    ];

    #[test]
    fn the_language_follows_the_language_id_of_the_system() {
        // 0x0807 is German (Switzerland), 0x040c French (France), 0x0409 English (US)
        assert_eq!(Language::of_language_id(0x0807), Language::German);
        assert_eq!(Language::of_language_id(0x040c), Language::French);
        assert_eq!(Language::of_language_id(0x0410), Language::Italian);
        assert_eq!(Language::of_language_id(0x0c0a), Language::Spanish);
        assert_eq!(Language::of_language_id(0x0409), Language::English);
        assert_eq!(Language::of_language_id(0x0411), Language::English);
    }

    #[test]
    fn every_text_of_the_tray_is_there_in_every_language() {
        for language in ALL {
            for key in [
                "tray.open",
                "tray.messages",
                "tray.quit",
                "tray.ask",
                "tray.tooltip",
                "tray.what.search",
                "tray.what.reading",
                "tray.what.lists",
                "tray.what.recording",
                "tray.what.capture",
                "tray.what.heldOne",
                "tray.what.held",
                "tray.address",
            ] {
                assert_ne!(text(language, key, &[]), key, "{language:#?} lacks {key}");
            }
        }
    }

    #[test]
    fn the_menu_reads_as_the_concept_words_it() {
        assert_eq!(text(Language::English, "tray.quit", &[]), "Quit BACnetIO");
        assert_eq!(
            text(Language::German, "tray.messages", &[]),
            "Meldungen anzeigen"
        );
        assert_eq!(text(Language::French, "tray.open", &[]), "Ouvrir BACnetIO");
        assert_eq!(
            text(
                Language::Spanish,
                "tray.tooltip",
                &[("address", "http://127.0.0.1:8081/")]
            ),
            "BACnetIO — http://127.0.0.1:8081/"
        );
    }

    #[test]
    fn the_question_names_what_runs_and_a_held_value() {
        let busy = Busy {
            search: true,
            recording: true,
            held: 2,
            ..Busy::default()
        };
        assert_eq!(
            quit_question(Language::English, &busy),
            "Still running: a search, a recording, 2 held values (stay in the device). Quit BACnetIO anyway?"
        );
        let one = Busy {
            held: 1,
            ..Busy::default()
        };
        assert_eq!(
            quit_question(Language::German, &one),
            "Es läuft noch: 1 gehaltener Wert (bleibt im Gerät). BACnetIO trotzdem beenden?"
        );
    }

    #[test]
    fn a_text_with_a_quote_reads_as_the_page_reads_it() {
        assert_eq!(
            find(r#"{"a.b": "it's \"x\" \\ y", "c": "d"}"#, "a.b").as_deref(),
            Some(r#"it's "x" \ y"#)
        );
        assert_eq!(find(r#"{"a.b": "x"}"#, "a.c"), None);
    }
}

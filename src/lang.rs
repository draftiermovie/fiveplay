//! Languages (Settings > Language): English, Dutch, German, French,
//! Spanish, Italian, Portuguese (Brazil), Polish, Turkish, Russian, Ukrainian.
//!
//! The code writes its texts in English and passes them through [`tr`] just
//! before they are shown. `assets/lang/strings.txt` holds the translations,
//! one line per text with `{}` for values; anything not in it stays English.
//! Texts made of parts joined with ` / ` are translated part by part.
use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Language {
    #[default]
    English,
    Dutch,
    German,
    French,
    Spanish,
    Italian,
    Portuguese,
    Polish,
    Turkish,
    Russian,
    Ukrainian,
}
impl Language {
    pub const ALL: [Language; 11] = [
        Language::English,
        Language::Dutch,
        Language::German,
        Language::French,
        Language::Spanish,
        Language::Italian,
        Language::Portuguese,
        Language::Polish,
        Language::Turkish,
        Language::Russian,
        Language::Ukrainian,
    ];
    /// Its own name, never translated.
    pub fn label(self) -> &'static str {
        match self {
            Language::English => "ENGLISH",
            Language::Dutch => "NEDERLANDS",
            Language::German => "DEUTSCH",
            Language::French => "FRANÇAIS",
            Language::Spanish => "ESPAÑOL",
            Language::Italian => "ITALIANO",
            Language::Portuguese => "PORTUGUÊS",
            Language::Polish => "POLSKI",
            Language::Turkish => "TÜRKÇE",
            Language::Russian => "РУССКИЙ",
            Language::Ukrainian => "УКРАЇНСЬКА",
        }
    }
    /// Code in the save file.
    pub fn key(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Dutch => "nl",
            Language::German => "de",
            Language::French => "fr",
            Language::Spanish => "es",
            Language::Italian => "it",
            Language::Portuguese => "pt",
            Language::Polish => "pl",
            Language::Turkish => "tr",
            Language::Russian => "ru",
            Language::Ukrainian => "uk",
        }
    }
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);
/// Texts already translated into the current language.
static DONE: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
/// Forget the oldest results past this many (timers make new texts).
const CACHE: usize = 4000;

/// Keeps `tr` on the language chosen in Settings.
pub fn follow(settings: bevy::prelude::Res<crate::game::Settings>) {
    set(settings.language);
}
pub fn set(language: Language) {
    let now = language as usize;
    if CURRENT.swap(now, Ordering::Relaxed) != now
        && let Ok(mut done) = DONE.lock()
    {
        done.clear();
    }
}

/// One line of the table: English and its translations.
type Row = [&'static str; Language::ALL.len()];
struct Table {
    exact: HashMap<&'static str, Row>,
    /// Texts with `{}`, the ones with the most fixed text first.
    patterns: Vec<Row>,
}
static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let mut exact = HashMap::new();
    let mut patterns = Vec::new();
    for row in rows() {
        if row[0].contains("{}") {
            patterns.push(row);
        } else {
            exact.insert(row[0], row);
        }
    }
    patterns.sort_by_key(|r: &Row| std::cmp::Reverse(r[0].len()));
    Table { exact, patterns }
});
fn rows() -> impl Iterator<Item = Row> {
    include_str!("../assets/lang/strings.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with("//"))
        .filter_map(|l| {
            let parts: Vec<&'static str> = l.split(" | ").collect();
            parts.try_into().ok()
        })
}

/// `text` in the chosen language.
pub fn tr(text: &str) -> String {
    let language = CURRENT.load(Ordering::Relaxed);
    if language == 0 || text.is_empty() {
        return text.into();
    }
    if let Some(found) = DONE.lock().ok().and_then(|d| d.get(text).cloned()) {
        return found;
    }
    let result = translate(text, language);
    if let Ok(mut done) = DONE.lock() {
        if done.len() >= CACHE {
            done.clear();
        }
        done.insert(text.into(), result.clone());
    }
    result
}

/// What joins the parts of a longer text, widest first.
const JOINTS: [&str; 7] = [
    "\n",
    "     /     ",
    "   /   ",
    "    ",
    "  /  ",
    "   ",
    " / ",
];
fn translate(text: &str, language: usize) -> String {
    if let Some(row) = TABLE.exact.get(text) {
        return row[language].into();
    }
    for joint in JOINTS {
        if text.contains(joint) {
            return text
                .split(joint)
                .map(|part| translate(part, language))
                .collect::<Vec<_>>()
                .join(joint);
        }
    }
    // Spacing around a text is layout, not part of it.
    let inner = text.trim();
    if inner.len() < text.len() && !inner.is_empty() {
        let start = text.len() - text.trim_start().len();
        let (before, rest) = text.split_at(start);
        return format!(
            "{before}{}{}",
            translate(inner, language),
            &rest[inner.len()..]
        );
    }
    for row in &TABLE.patterns {
        if let Some(values) = capture(row[0], text) {
            let mut out = String::new();
            let mut values = values.into_iter();
            for (i, fixed) in row[language].split("{}").enumerate() {
                if i > 0 {
                    // A value can be a text of its own (a flag's colour).
                    let value = values.next().unwrap_or_default();
                    match TABLE.exact.get(value) {
                        Some(row) => out.push_str(row[language]),
                        None => out.push_str(value),
                    }
                }
                out.push_str(fixed);
            }
            return out;
        }
    }
    text.into()
}
/// The values in `text` where `pattern` has `{}`, if it matches.
fn capture<'a>(pattern: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let mut parts = pattern.split("{}");
    let mut rest = text.strip_prefix(parts.next()?)?;
    let mut values = Vec::new();
    let parts: Vec<&str> = parts.collect();
    for (i, fixed) in parts.iter().enumerate() {
        let end = if i + 1 == parts.len() {
            rest.strip_suffix(fixed)?.len()
        } else {
            rest.find(fixed)?
        };
        if end == 0 {
            return None;
        }
        values.push(&rest[..end]);
        rest = &rest[end + fixed.len()..];
    }
    Some(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NL: usize = Language::Dutch as usize;
    #[test]
    fn every_line_is_complete_and_keeps_its_values() {
        let lines = include_str!("../assets/lang/strings.txt")
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with("//"))
            .count();
        assert_eq!(
            rows().count(),
            lines,
            "a line without a column for every language"
        );
        let mut seen = std::collections::HashSet::new();
        for row in rows() {
            assert!(seen.insert(row[0]), "{} is there twice", row[0]);
            let n = row[0].matches("{}").count();
            for text in row {
                assert!(!text.trim().is_empty(), "{} has a gap", row[0]);
                assert_eq!(text.matches("{}").count(), n, "{text}");
            }
        }
    }
    #[test]
    fn texts_are_translated_whole_in_parts_and_around_values() {
        assert_eq!(translate("SETTINGS", NL), "INSTELLINGEN");
        assert_eq!(translate("#  PLAYER", NL), "#  SPELER");
        assert_eq!(
            translate("YOU HAVE THE FLAG  /  RETURN TO BASE", NL),
            "JIJ HEBT DE VLAG  /  GA NAAR DE BASIS"
        );
        assert_eq!(
            translate("STREAK 2  /  RADAR SCAN AT 3", NL),
            "REEKS 2  /  RADARSCAN BIJ 3"
        );
        assert_eq!(
            translate("BEN TOOK THE RED FLAG", NL),
            "BEN PAKTE DE VLAG VAN ROOD"
        );
        assert_eq!(
            translate("WASD MOVE    LMB FIRE", NL),
            "WASD LOPEN    LMB SCHIETEN"
        );
        assert_eq!(
            translate("AR-05 / ASSAULT  /  RELOADING", NL),
            "AR-05 / AANVAL  /  HERLADEN"
        );
        // Unknown texts and names stay as they are.
        assert_eq!(translate("SENTINEL 04", NL), "SENTINEL 04");
        assert_eq!(translate("120 FPS / 8.3 MS", NL), "120 FPS / 8.3 MS");
    }
}

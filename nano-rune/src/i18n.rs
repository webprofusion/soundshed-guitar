//! The UI's text, by key. The English is in core/ui/data/strings/en.json, which the web UI and
//! Nano Q use too; tools/gen-ui-strings.mjs builds it in (strings_en.rs). A placeholder is
//! `{name}`. An entry with "one" and "other" picks by its `count`. core/ui/data/strings/cases.json
//! holds this, the web UI's i18n.ts and Nano Q's Strings.cpp to the same answers.

use crate::strings_en::{DATA, ENGLISH, TRANSLATIONS};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{Mutex, OnceLock, RwLock};

/// The code of the test language: the English accented, a third longer and in brackets, so that
/// text which is typed in, cut off or in a font without its letters shows.
pub const TEST_LANGUAGE: &str = "qps";

/// One string as the catalogue has it; `one` is empty when it does not depend on a count.
#[derive(Clone, Copy, Debug)]
pub struct StringEntry {
    pub key: &'static str,
    pub one: &'static str,
    pub other: &'static str,
}

/// A language other than English. Never freed: the text in it is handed out as `'static`.
struct Table {
    code: &'static str,
    by_key: HashMap<&'static str, StringEntry>,
    by_english: HashMap<&'static str, &'static str>,
}

/// `None` for English.
static TABLE: RwLock<Option<&'static Table>> = RwLock::new(None);

fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn table() -> Option<&'static Table> {
    *TABLE.read().unwrap_or_else(|e| e.into_inner())
}

/// Chooses the language by its code; one the app does not have is English. Text handed out already
/// stays as it is.
pub fn set_language(code: &str) {
    static MADE: Mutex<Vec<&'static Table>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let mut chosen = made.iter().copied().find(|t| t.code == code);

    if chosen.is_none() {
        let table = if code == TEST_LANGUAGE {
            let make = |text: &str| {
                if text.is_empty() {
                    ""
                } else {
                    leak(test_language_text(text))
                }
            };
            Some(Table {
                code: TEST_LANGUAGE,
                by_key: ENGLISH
                    .iter()
                    .map(|e| {
                        (
                            e.key,
                            StringEntry {
                                key: e.key,
                                one: make(e.one),
                                other: make(e.other),
                            },
                        )
                    })
                    .collect(),
                by_english: DATA.iter().map(|e| (e.other, make(e.other))).collect(),
            })
        } else {
            TRANSLATIONS.iter().find(|(c, _)| *c == code).map(|(code, entries)| {
                let by_key: HashMap<&'static str, StringEntry> = entries.iter().map(|e| (e.key, *e)).collect();
                let by_english = DATA
                    .iter()
                    .filter_map(|e| by_key.get(e.key).map(|t| (e.other, t.other)))
                    .collect();
                Table {
                    code,
                    by_key,
                    by_english,
                }
            })
        };

        if let Some(table) = table {
            let table: &'static Table = Box::leak(Box::new(table));
            made.push(table);
            chosen = Some(table);
        }
    }

    *TABLE.write().unwrap_or_else(|e| e.into_inner()) = chosen;
}

/// The code of the chosen language.
pub fn language() -> &'static str {
    table().map_or("en", |t| t.code)
}

fn find(key: &str) -> Option<&'static StringEntry> {
    static BY_KEY: OnceLock<HashMap<&'static str, &'static StringEntry>> = OnceLock::new();
    table().and_then(|t| t.by_key.get(key)).or_else(|| {
        BY_KEY
            .get_or_init(|| ENGLISH.iter().map(|e| (e.key, e)).collect())
            .get(key)
            .copied()
    })
}

/// Text from the shared data files (a help topic, a feature's name) in the app's language, found by
/// its English.
pub fn tr_text(english: &str) -> &str {
    table()
        .and_then(|t| t.by_english.get(english))
        .copied()
        .unwrap_or(english)
}

/// `text` in the test language.
pub fn test_language_text(text: &str) -> String {
    const PLAIN: &str = "AaCcEeIiLlNnOoSsUuYyZz";
    const MARKED: &str = "ĄąČčĘęĮįŁłŇňŐőŠšŮůŸÿŽž";
    const PADDING: &str = "one two three four five six seven eight nine ten ";
    let trimmed = text.trim_matches([' ', '\n']);
    let (mut marked, mut length, mut letters, mut placeholder) = (String::new(), 0usize, 0usize, false);

    for c in trimmed.chars() {
        placeholder |= c == '{';

        if placeholder {
            marked.push(c);
        } else {
            marked.push(PLAIN.find(c).and_then(|at| MARKED.chars().nth(at)).unwrap_or(c));
            length += 1;
            letters += usize::from(c.is_ascii_alphabetic());
        }

        placeholder &= c != '}';
    }

    if letters == 0 {
        return text.to_string();
    }

    let padding: String = PADDING.chars().cycle().take((length * 35).div_ceil(100)).collect();
    let start = text.len() - text.trim_start_matches([' ', '\n']).len();
    format!(
        "{}[{marked} {}]{}",
        &text[..start],
        padding.trim_end(),
        &text[start + trimmed.len()..]
    )
}

/// The text for a key: itself when the catalogue has none.
pub fn tr(key: &str) -> &'static str {
    if let Some(entry) = find(key) {
        return entry.other;
    }

    // Every key in the code is in the catalogue (npm run check:strings), so this is one made at
    // run time; each is kept once.
    static UNKNOWN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut unknown = UNKNOWN.lock().unwrap_or_else(|e| e.into_inner());

    if let Some(kept) = unknown.iter().copied().find(|k| *k == key) {
        return kept;
    }

    let kept = leak(key.to_string());
    unknown.push(kept);
    kept
}

/// The text for a key in capitals, for a heading or badge drawn that way.
pub fn tr_upper(key: &str) -> &'static str {
    static UPPER: Mutex<Option<HashMap<&'static str, &'static str>>> = Mutex::new(None);
    let text = tr(key);
    let mut upper = UPPER.lock().unwrap_or_else(|e| e.into_inner());
    upper
        .get_or_insert_with(HashMap::new)
        .entry(text)
        .or_insert_with(|| leak(text.to_uppercase()))
}

/// The text for a key with its placeholders filled in: `tr_args("looper.bars", &[("count", &4)])`.
pub fn tr_args(key: &str, args: &[(&str, &dyn Display)]) -> String {
    match find(key) {
        Some(entry) => format_entry(entry, args),
        None => key.to_string(),
    }
}

/// `entry` with its placeholders filled in; one that `args` does not have stays as it is.
pub fn format_entry(entry: &StringEntry, args: &[(&str, &dyn Display)]) -> String {
    let find = |name: &str| args.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string());
    let one = !entry.one.is_empty() && find("count").as_deref() == Some("1");
    let mut rest = if one { entry.one } else { entry.other };
    let mut out = String::with_capacity(rest.len() + 16);

    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else { break };
        out.push_str(&rest[..open]);
        let placeholder = &rest[open..=open + len];
        out.push_str(&find(&placeholder[1..placeholder.len() - 1]).unwrap_or_else(|| placeholder.to_string()));
        rest = &rest[open + len + 1..];
    }

    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_the_shared_cases() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../../core/ui/data/strings/cases.json")).unwrap();

        for case in doc["cases"].as_array().unwrap() {
            let key = case["key"].as_str().unwrap();
            let leak = |v: &serde_json::Value| -> &'static str {
                Box::leak(v.as_str().unwrap_or("").to_string().into_boxed_str())
            };
            let source = &doc["strings"][key];
            let args: Vec<(String, String)> = case["args"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()),
                    )
                })
                .collect();
            let borrowed: Vec<(&str, &dyn Display)> =
                args.iter().map(|(k, v)| (k.as_str(), v as &dyn Display)).collect();
            let got = if source.is_null() {
                tr_args(key, &borrowed)
            } else {
                let other = if source.is_string() {
                    leak(source)
                } else {
                    leak(&source["other"])
                };
                format_entry(
                    &StringEntry {
                        key: "",
                        one: leak(&source["one"]),
                        other,
                    },
                    &borrowed,
                )
            };
            assert_eq!(got, case["text"].as_str().unwrap());
        }
    }

    #[test]
    fn makes_the_test_language() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../../core/ui/data/strings/cases.json")).unwrap();

        for case in doc["testLanguage"].as_array().unwrap() {
            assert_eq!(
                test_language_text(case["text"].as_str().unwrap()),
                case["test"].as_str().unwrap()
            );
        }
    }
}

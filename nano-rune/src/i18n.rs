//! The UI's text, by key. The English is in core/ui/data/strings/en.json, which the web UI and
//! Nano Q use too; tools/gen-ui-strings.mjs builds it in (strings_en.rs). A placeholder is
//! `{name}`. An entry with "one" and "other" picks by its `count`. core/ui/data/strings/cases.json
//! holds this, the web UI's i18n.ts and Nano Q's Strings.cpp to the same answers.

use crate::strings_en::ENGLISH;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{Mutex, OnceLock};

/// One string as the catalogue has it; `one` is empty when it does not depend on a count.
#[derive(Clone, Copy, Debug)]
pub struct StringEntry {
    pub key: &'static str,
    pub one: &'static str,
    pub other: &'static str,
}

fn find(key: &str) -> Option<&'static StringEntry> {
    static BY_KEY: OnceLock<HashMap<&'static str, &'static StringEntry>> = OnceLock::new();
    BY_KEY.get_or_init(|| ENGLISH.iter().map(|e| (e.key, e)).collect()).get(key).copied()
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
    let kept: &'static str = Box::leak(key.to_string().into_boxed_str());
    unknown.push(kept);
    kept
}

/// The text for a key in capitals, for a heading or badge drawn that way.
pub fn tr_upper(key: &str) -> &'static str {
    static UPPER: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
    let mut upper = UPPER.lock().unwrap_or_else(|e| e.into_inner());
    let upper = upper.get_or_insert_with(HashMap::new);
    if let Some(text) = upper.get(key) {
        return text;
    }
    let text: &'static str = Box::leak(tr(key).to_uppercase().into_boxed_str());
    upper.insert(key.to_string(), text);
    text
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
        let doc: serde_json::Value = serde_json::from_str(include_str!("../../core/ui/data/strings/cases.json")).unwrap();
        for case in doc["cases"].as_array().unwrap() {
            let key = case["key"].as_str().unwrap();
            let leak = |v: &serde_json::Value| -> &'static str { Box::leak(v.as_str().unwrap_or("").to_string().into_boxed_str()) };
            let source = &doc["strings"][key];
            let args: Vec<(String, String)> = case["args"].as_object().unwrap().iter()
                .map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())))
                .collect();
            let borrowed: Vec<(&str, &dyn Display)> = args.iter().map(|(k, v)| (k.as_str(), v as &dyn Display)).collect();
            let got = if source.is_null() {
                tr_args(key, &borrowed)
            } else {
                let other = if source.is_string() { leak(source) } else { leak(&source["other"]) };
                format_entry(&StringEntry { key: "", one: leak(&source["one"]), other }, &borrowed)
            };
            assert_eq!(got, case["text"].as_str().unwrap());
        }
    }
}

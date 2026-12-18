//! Saved filters for the library of models and IRs, in the one format all three UIs keep in the
//! app setting `resources.savedFilters`: an array of flat objects, a filter's fields and its name
//! (the web UI's `tonesPanel/savedFilters.ts`, Nano Q's `LibraryManager` `SavedFilter`).

use serde_json::{Value, json};

use crate::i18n::{tr, tr_args};
use crate::model::LibraryResource;

const MAX_SAVED_FILTERS: usize = 24;
const MAX_NAME_CHARS: usize = 40;

/// A search, its selects, the favourites switch and its tags. "all" is a select left alone.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryFilter {
    pub query: String,
    pub kind: String,
    pub category: String,
    pub architecture: String,
    pub creator: String,
    pub source: String,
    pub usage: String,
    pub sort: String,
    pub favorites_only: bool,
    pub tags: Vec<String>,
}

impl Default for LibraryFilter {
    fn default() -> Self {
        let all = || "all".to_string();
        Self {
            query: String::new(),
            kind: all(),
            category: all(),
            architecture: all(),
            creator: all(),
            source: all(),
            usage: all(),
            sort: "name".to_string(),
            favorites_only: false,
            tags: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedFilter {
    pub name: String,
    pub filter: LibraryFilter,
}

/// A tag as tags are compared: trimmed, each run of spaces one space, lower case.
fn tag_key(tag: &str) -> String {
    tag.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The kind of gear a category names, whichever way it is spelled (`KindLabel` in ModelsIrs.cpp).
fn category_key(category: &str) -> String {
    let key: String = category
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_lowercase();

    match key.as_str() {
        "amp" | "amps" | "amplifier" | "amplifiers" => "amp".into(),
        "pedal" | "pedals" => "pedal".into(),
        "preamp" | "preamps" | "preamplifier" | "preamplifiers" | "outboard" => "preamp".into(),
        "fullrig" | "fullrigs" => "fullrig".into(),
        "cab" | "cabs" | "cabinet" | "cabinets" | "cabir" | "cabirs" | "cabinetir" | "cabinetirs" => "cab".into(),
        "reverb" | "reverbs" | "reverbir" | "reverbirs" => "reverb".into(),
        _ => category.trim().to_lowercase(),
    }
}

impl LibraryFilter {
    /// The conditions Rune's toolbar has no control for. It shows one tag, the first.
    pub fn without_toolbar_fields(&self) -> Self {
        Self {
            category: self.category.clone(),
            creator: self.creator.clone(),
            source: self.source.clone(),
            usage: self.usage.clone(),
            tags: self.tags.iter().skip(1).cloned().collect(),
            ..Self::default()
        }
    }

    /// Whether anything is narrowing the list. The sort order is not a filter.
    pub fn is_active(&self) -> bool {
        *self
            != Self {
                sort: self.sort.clone(),
                ..Self::default()
            }
    }

    /// Whether a library entry meets the conditions `without_toolbar_fields` keeps.
    pub fn admits(&self, r: &LibraryResource) -> bool {
        let usage = match self.usage.as_str() {
            "used" => r.in_use,
            "unused" => !r.in_use,
            "missing" => r.file_missing,
            _ => true,
        };

        usage
            && (self.category == "all" || category_key(&self.category) == category_key(&r.category))
            && (self.creator == "all" || self.creator.trim().to_lowercase() == r.creator.trim().to_lowercase())
            && (self.source == "all" || self.source == r.origin)
            && self
                .tags
                .iter()
                .all(|t| r.tags.iter().any(|have| tag_key(have) == tag_key(t)))
    }

    /// What it keeps, in a few words, as the other UIs put it: `★ Models A2 by sam Unused #gold "plexi"`.
    pub fn describe(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut select = |value: &str, labels: &[(&str, &str)]| {
            if value != "all" {
                parts.push(
                    labels
                        .iter()
                        .find(|(k, _)| *k == value)
                        .map_or(value, |(_, l)| *l)
                        .to_string(),
                );
            }
        };
        select(if self.favorites_only { "★" } else { "all" }, &[]);
        select(&self.kind, &[("nam", tr("common.models")), ("ir", tr("common.irs"))]);
        select(&self.category, &[]);
        select(&self.architecture, &[]);
        let by = tr_args("common.by", &[("author", &self.creator)]);
        select(if self.creator == "all" { "all" } else { &by }, &[]);
        select(
            &self.source,
            &[
                ("built-in", tr("library.builtIn")),
                ("local", tr("library.local")),
                ("tone3000", "Tone3000"),
                ("imported", tr("common.imported2")),
            ],
        );
        select(
            &self.usage,
            &[
                ("used", tr("common.inUse2")),
                ("unused", tr("common.unused")),
                ("missing", tr("library.fileNotFound")),
            ],
        );
        parts.extend(self.tags.iter().map(|t| format!("#{t}")));

        if !self.query.trim().is_empty() {
            parts.push(format!("\"{}\"", self.query.trim()));
        }

        if parts.is_empty() {
            tr("common.everything").to_string()
        } else {
            parts.join(" ")
        }
    }
}

/// Where an entry came from: "tone3000", "built-in", "local", "imported" or "unknown" (`Origin` in
/// LibraryManager.cpp). `provider` is its metadata's provider, archiveProvider or source.
pub fn resource_origin(provider: &str, origin: &str, file_path: &str, in_app_data: bool) -> &'static str {
    match provider.trim().to_lowercase().as_str() {
        "tone3000" => return "tone3000",
        "built-in" | "builtin" | "factory" => return "built-in",
        "local" => return "local",
        _ if origin.trim().eq_ignore_ascii_case("folder-browser") => return "local",
        "presetarchive" | "blendarchive" | "factory-archives" | "remote" | "generatedpack" | "zipimport"
        | "tonesharingapi" | "imported" | "manual" => return "imported",
        _ => {}
    }

    if file_path.is_empty() {
        return "unknown";
    }

    let path = file_path.to_lowercase().replace('\\', "/");
    let has = |parts: &[&str]| parts.iter().any(|p| path.contains(p));

    if has(&["/content/tone3000/"]) {
        "tone3000"
    } else if in_app_data
        || has(&[
            "/content/presetarchive/",
            "/content/blendarchive/",
            "/content/factory-archives/",
            "/content/remote/",
            "/imports/",
        ])
    {
        "imported"
    } else if has(&["/assets/", "/factory/", "/bundled/"]) {
        "built-in"
    } else {
        "local"
    }
}

/// An entry as Rune kept it before it took up the shared format: {id, name, search, kind, arch, tag}.
fn is_old_format(entry: &Value) -> bool {
    entry.get("query").is_none() && ["search", "kind", "arch", "tag"].iter().any(|k| entry.get(k).is_some())
}

/// Reads the setting, dropping what is not a named filter. Rune's old format is read too.
pub fn parse(setting: Option<&Value>) -> Vec<SavedFilter> {
    let entries = setting.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    entries
        .iter()
        .filter_map(|e| {
            let text = |key: &str, fallback: &str| {
                let v = e.get(key).and_then(Value::as_str).unwrap_or("").trim();

                if v.is_empty() {
                    fallback.to_string()
                } else {
                    v.to_string()
                }
            };
            let name = text("name", "");

            if name.is_empty() {
                return None;
            }

            let filter = if is_old_format(e) {
                let arch = text("arch", "any");
                LibraryFilter {
                    query: text("search", ""),
                    kind: text("kind", "all"),
                    architecture: if arch == "any" { "all".to_string() } else { arch },
                    tags: Some(text("tag", "")).filter(|t| !t.is_empty()).into_iter().collect(),
                    ..Default::default()
                }
            } else {
                LibraryFilter {
                    query: text("query", ""),
                    kind: text("type", "all"),
                    category: text("category", "all"),
                    architecture: text("architecture", "all"),
                    creator: text("creator", "all"),
                    source: text("source", "all"),
                    usage: text("usage", "all"),
                    sort: text("sort", "name"),
                    favorites_only: e.get("favoritesOnly").and_then(Value::as_bool).unwrap_or(false),
                    tags: e
                        .get("tags")
                        .and_then(Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .filter(|t| !t.trim().is_empty())
                                .map(String::from)
                                .collect()
                        })
                        .unwrap_or_default(),
                }
            };
            Some(SavedFilter { name, filter })
        })
        .collect()
}

/// The setting's value for `filters`.
pub fn to_setting(filters: &[SavedFilter]) -> Value {
    filters
        .iter()
        .map(|SavedFilter { name, filter: f }| {
            json!({
                "name": name,
                "query": f.query,
                "type": f.kind,
                "category": f.category,
                "architecture": f.architecture,
                "creator": f.creator,
                "source": f.source,
                "usage": f.usage,
                "sort": f.sort,
                "favoritesOnly": f.favorites_only,
                "tags": f.tags,
            })
        })
        .collect()
}

/// `filters` with `filter` saved as `name`: in place of one of that name, otherwise at the end.
pub fn with_saved(mut filters: Vec<SavedFilter>, name: &str, filter: LibraryFilter) -> Vec<SavedFilter> {
    let saved = SavedFilter {
        name: name.trim().chars().take(MAX_NAME_CHARS).collect(),
        filter,
    };

    match filters
        .iter_mut()
        .find(|f| f.name.to_lowercase() == saved.name.to_lowercase())
    {
        Some(same) => *same = saved,
        None => filters.push(saved),
    }

    let over = filters.len().saturating_sub(MAX_SAVED_FILTERS);
    filters.drain(..over);
    filters
}

/// The setting rewritten in the shared format when it still holds entries in Rune's old one, which
/// the other UIs read as empty filters. Two of one name, which the old format allowed, get a number.
pub fn upgraded(setting: Option<&Value>) -> Option<Value> {
    if !setting?.as_array()?.iter().any(is_old_format) {
        return None;
    }

    let mut filters: Vec<SavedFilter> = Vec::new();

    for mut saved in parse(setting) {
        let name = saved.name.clone();
        let mut n = 2;

        while filters
            .iter()
            .any(|f| f.name.to_lowercase() == saved.name.to_lowercase())
        {
            saved.name = format!("{name} {n}");
            n += 1;
        }

        filters.push(saved);
    }

    Some(to_setting(&filters))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_entries_are_rewritten_once() {
        let old = json!([
            {"id": "flt-1", "name": "Gain", "search": "gain", "kind": "nam", "arch": "any", "tag": "Metal"},
            {"id": "flt-2", "name": "gain", "search": "", "kind": "ir", "arch": "A2", "tag": ""},
            {"name": "Web", "query": "fender", "type": "nam", "usage": "unused", "tags": ["a", "b"]},
        ]);
        let new = upgraded(Some(&old)).expect("old entries");
        let filters = parse(Some(&new));
        assert_eq!(
            filters.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
            ["Gain", "gain 2", "Web"]
        );
        assert_eq!(new[0]["query"], "gain");
        assert_eq!(new[0]["type"], "nam");
        assert_eq!(new[0]["architecture"], "all");
        assert_eq!(new[0]["tags"], json!(["Metal"]));
        assert_eq!(new[1]["architecture"], "A2");
        assert_eq!(new[2]["usage"], "unused");
        assert_eq!(new[2]["tags"], json!(["a", "b"]));
        assert_eq!(upgraded(Some(&new)), None);
        assert_eq!(upgraded(None), None);
    }

    #[test]
    fn saving_replaces_a_name_whatever_its_case_and_keeps_the_newest() {
        let mut filters = Vec::new();

        for i in 0..30 {
            filters = with_saved(filters, &format!("f{i}"), LibraryFilter::default());
        }

        assert_eq!((filters.len(), filters[0].name.as_str()), (MAX_SAVED_FILTERS, "f6"));
        filters = with_saved(
            filters,
            " F7 ",
            LibraryFilter {
                kind: "ir".into(),
                ..Default::default()
            },
        );
        assert_eq!(
            (filters.len(), filters[1].name.as_str(), filters[1].filter.kind.as_str()),
            (MAX_SAVED_FILTERS, "F7", "ir")
        );
        assert_eq!(
            with_saved(Vec::new(), &"x".repeat(60), LibraryFilter::default())[0]
                .name
                .len(),
            MAX_NAME_CHARS
        );
    }

    #[test]
    fn conditions_without_a_control_still_narrow_the_list() {
        let amp = LibraryResource {
            category: "Amplifier".into(),
            creator: "Sam".into(),
            origin: "tone3000".into(),
            in_use: true,
            tags: vec!["High  Gain".into(), "Lead".into()],
            ..Default::default()
        };
        let all = LibraryFilter::default();
        assert!(all.admits(&amp) && !all.is_active());

        for (filter, admits) in [
            (
                LibraryFilter {
                    category: "amp".into(),
                    ..all.clone()
                },
                true,
            ),
            (
                LibraryFilter {
                    category: "cab".into(),
                    ..all.clone()
                },
                false,
            ),
            (
                LibraryFilter {
                    creator: "sam".into(),
                    ..all.clone()
                },
                true,
            ),
            (
                LibraryFilter {
                    source: "local".into(),
                    ..all.clone()
                },
                false,
            ),
            (
                LibraryFilter {
                    usage: "used".into(),
                    ..all.clone()
                },
                true,
            ),
            (
                LibraryFilter {
                    usage: "unused".into(),
                    ..all.clone()
                },
                false,
            ),
            (
                LibraryFilter {
                    usage: "missing".into(),
                    ..all.clone()
                },
                false,
            ),
            (
                LibraryFilter {
                    tags: vec!["lead".into(), "high gain".into()],
                    ..all.clone()
                },
                true,
            ),
            (
                LibraryFilter {
                    tags: vec!["lead".into(), "clean".into()],
                    ..all.clone()
                },
                false,
            ),
        ] {
            assert_eq!(filter.admits(&amp), admits, "{filter:?}");
            assert!(filter.is_active());
        }
    }
}

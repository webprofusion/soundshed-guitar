//! Saved filters for the library of models and IRs, in the one format all three UIs keep in the
//! app setting `resources.savedFilters`: an array of flat objects, a filter's fields and its name
//! (the web UI's `tonesPanel/savedFilters.ts`, Nano Q's `LibraryManager` `SavedFilter`).

use serde_json::{Value, json};

use crate::i18n::{tr, tr_args};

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

impl LibraryFilter {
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

/// Reads the setting, dropping what is not a named filter.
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

            let filter = LibraryFilter {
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
            };
            Some(SavedFilter { name, filter })
        })
        .take(MAX_SAVED_FILTERS)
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
        filter: LibraryFilter {
            query: filter.query.trim().to_string(),
            ..filter
        },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_shared_format_is_read() {
        let kept = json!([
            {"id": "flt-1", "name": "Gain", "search": "gain", "kind": "nam", "arch": "A2", "tag": "Metal"},
            {"name": "Web", "query": " fender ", "type": "nam", "usage": "unused", "tags": ["a", "", 3]},
            {"query": "no name"},
            "text",
        ]);
        let filters = parse(Some(&kept));
        assert_eq!(filters.len(), 2);
        assert_eq!(filters[0].filter, LibraryFilter::default());
        assert_eq!(filters[1].filter.query, "fender");
        assert_eq!(filters[1].filter.usage, "unused");
        assert_eq!(filters[1].filter.tags, ["a"]);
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
}

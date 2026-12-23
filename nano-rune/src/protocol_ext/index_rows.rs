//! The files the engine lists: `localIndexResults` pages and `resourceFolderListing`, which send
//! a file the same way.

use serde_json::Value;

use crate::i18n::tr_args;
use crate::model::ClientState;
use crate::model_ext::{FolderListing, LocalIndexEntry, ResourceUse};

/// An object's plain values as text, by key.
pub(crate) fn meta_pairs(v: Option<&Value>) -> Vec<(String, String)> {
    v.and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| {
                    let text = match v {
                        Value::String(s) => s.trim().to_string(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => return None,
                    };

                    (!text.is_empty()).then(|| (k.clone(), text))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn text(f: &Value, key: &str) -> String {
    f.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn texts(f: &Value, key: &str) -> Vec<String> {
    f.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

/// What uses a library entry, as `resourceUsageInfo` and the library itself list it.
pub(crate) fn parse_uses(v: Option<&Value>) -> Vec<ResourceUse> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|u| ResourceUse {
            kind: text(u, "kind"),
            id: text(u, "id"),
            name: text(u, "name"),
            effect_type: text(u, "effectType"),
        })
        .collect()
}

/// "A1", "A2", "Custom" or "" (`normalizeNamArchitectureBadge`).
pub(crate) fn architecture_badge(raw: &str) -> &'static str {
    let t = raw.trim().to_lowercase();

    match t.as_str() {
        "" => "",
        "1" | "a1" => "A1",
        "2" | "a2" => "A2",
        "custom" => "Custom",
        _ if t.contains("slimmable") || t.contains("a2") || t.contains("wavenet2") => "A2",
        _ if t.contains("wavenet") || t.contains("a1") => "A1",
        _ => "",
    }
}

pub(crate) fn parse_index_file(f: &Value) -> LocalIndexEntry {
    let metadata = meta_pairs(f.get("metadata"));
    let external = meta_pairs(f.get("externalMetadata"));
    // What the file itself says goes before what was looked up for it.
    let find = |keys: &[&str]| {
        keys.iter()
            .find_map(|k| {
                metadata
                    .iter()
                    .chain(external.iter())
                    .find(|(have, _)| have == k)
                    .map(|(_, v)| v.clone())
            })
            .unwrap_or_default()
    };
    let name = text(f, "name");
    let display_name = Some(text(f, "displayName"))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| name.clone());
    let architecture = find(&["architectureVersion", "architecture_version", "architecture"]);
    LocalIndexEntry {
        display_name,
        name,
        path: text(f, "path"),
        resource_type: Some(text(f, "resourceType"))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "nam".to_string()),
        category: text(f, "category"),
        tags: texts(f, "tags"),
        size_bytes: f.get("sizeBytes").and_then(Value::as_u64).unwrap_or(0),
        index_entry_id: text(f, "indexEntryId"),
        content_hash: text(f, "contentHash"),
        index_status: text(f, "indexStatus"),
        already_in_library: f.get("alreadyInLibrary").and_then(Value::as_bool).unwrap_or(false),
        library_id: text(f, "libraryId"),
        architecture_version: architecture_badge(&architecture).to_string(),
        architecture,
        creator: find(&["creatorName", "authorUsername", "modeledBy", "creator"]),
        gear: find(&["gear", "gearMake"]),
        image_url: find(&["imageUrl"]),
        duplicate_count: f.get("duplicateCount").and_then(Value::as_u64).unwrap_or(1) as usize,
        moved: f.get("movedOrHasOtherCopy").and_then(Value::as_bool).unwrap_or(false),
        other_locations: texts(f, "otherLocations"),
        mtime_ns: f.get("mtimeNs").and_then(Value::as_i64).unwrap_or(0),
        metadata: metadata.into(),
        external: external.into(),
    }
}

/// `localIndexStatus`: whether a scan runs, how many files the index knows, and what is in them.
pub(crate) fn apply_index_status(state: &mut ClientState, m: &Value) {
    let idx = &mut state.ext.local_index;
    let was_running = std::mem::replace(
        &mut idx.running,
        m.get("running").and_then(Value::as_bool).unwrap_or(false),
    );

    if let Some(available) = m.get("maintenanceAvailable").and_then(Value::as_bool) {
        idx.maintained_elsewhere = !available;
    }

    let counts = |i: &crate::model_ext::LocalIndexState| {
        (
            i.total_entries,
            i.present_locations,
            i.missing_locations,
            i.offline_locations,
        )
    };
    let before = counts(idx);

    if let Some(st) = m.get("stats") {
        let n = |key: &str| st.get(key).and_then(Value::as_u64).unwrap_or(0) as usize;
        idx.total_entries = n("totalEntries");
        idx.present_locations = n("presentLocations");
        idx.offline_locations = n("offlineLocations");
        idx.missing_locations = n("missingLocations");
        idx.duplicate_entries = n("duplicateEntries");
    }

    if let Some(facets) = m.get("facets") {
        idx.categories = facets
            .get("categories")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|c| {
                let count = c.get("count").and_then(Value::as_u64).unwrap_or(0) as usize;
                (text(c, "resourceType"), text(c, "category"), count)
            })
            .collect();
        idx.all_facet_total = idx.categories.iter().map(|c| c.2).sum();
        idx.all_tags = ["tagCounts", "namTagCounts", "irTagCounts"].map(|key| {
            facets
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|p| Some((p.get(0)?.as_str()?.to_string(), p.get(1)?.as_u64()? as usize)))
                .collect()
        });
    }

    let removed = m.get("removedMissing").and_then(Value::as_u64).unwrap_or(0);

    if removed > 0 || (!idx.running && (was_running || before != counts(idx))) {
        idx.revision += 1;
    }

    if removed > 0 {
        state.set_toast(tr_args(
            "library.removedNotFoundEntriesFrom",
            &[("removed", &removed), ("count", &removed)],
        ));
    }
}

/// `resourceFolderListing`: the folder's own files, and the folders in it.
pub(crate) fn parse_folder_listing(m: &Value) -> FolderListing {
    let list = |key: &str| m.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    FolderListing {
        path: text(m, "path"),
        parent: text(m, "parent"),
        dirs: list("dirs")
            .iter()
            .filter_map(|d| {
                let path = text(d, "path");
                (!path.is_empty()).then(|| (text(d, "name"), path))
            })
            .collect(),
        files: list("files").iter().map(parse_index_file).collect(),
        truncated: m.get("truncated").and_then(Value::as_bool).unwrap_or(false),
        loading: false,
        error: None,
    }
}

/// `resourceFolderMetadata`: what each listed file turned out to say, by its path.
pub(crate) fn apply_folder_metadata(listing: &mut FolderListing, m: &Value) -> bool {
    let mut any = false;

    for item in m.get("items").and_then(Value::as_array).into_iter().flatten() {
        let path = text(item, "path");

        if let Some(at) = listing.files.iter().position(|f| f.path == path) {
            let old = &listing.files[at];
            let mut merged = serde_json::json!({
                "metadata": item.get("metadata").cloned().unwrap_or_default(),
                "externalMetadata": old.external.iter().cloned().map(|(k, v)| (k, Value::String(v))).collect::<serde_json::Map<_, _>>(),
            });
            merged["path"] = path.into();
            let read = parse_index_file(&merged);
            let old = &mut listing.files[at];
            old.metadata = read.metadata;
            old.architecture = read.architecture;
            old.architecture_version = read.architecture_version;
            old.creator = read.creator;
            old.gear = read.gear;
            old.image_url = read.image_url;
            any = true;
        }
    }

    any
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_listing_has_its_folders_and_files() {
        let mut l = parse_folder_listing(&json!({
            "path": "D:/tones", "parent": "D:/", "truncated": true,
            "dirs": [{"name": "Amps", "path": "D:/tones/Amps"}, {"name": "x"}],
            "files": [{"name": "a.nam", "path": "D:/tones/a.nam", "resourceType": "nam", "sizeBytes": 12}],
        }));
        assert_eq!(l.dirs, [("Amps".to_string(), "D:/tones/Amps".to_string())]);
        assert_eq!((l.files.len(), l.files[0].size_bytes), (1, 12));
        assert!(l.truncated && l.files[0].index_status.is_empty());

        assert!(apply_folder_metadata(
            &mut l,
            &json!({"items": [{"path": "D:/tones/a.nam", "metadata": {"architectureVersion": 2, "modeledBy": "sam"}}]})
        ));
        assert_eq!(l.files[0].architecture_version, "A2");
        assert_eq!(l.files[0].creator, "sam");
        assert!(!apply_folder_metadata(&mut l, &json!({"items": [{"path": "gone"}]})));
    }

    #[test]
    fn a_change_of_the_index_is_noticed_once_the_scan_is_over() {
        let mut state = ClientState::default();
        let status = |running: bool, total: u64| {
            json!({"running": running, "stats": {"totalEntries": total},
                "facets": {"categories": [{"resourceType": "nam", "category": "amp", "count": 3}], "tagCounts": [["live", 2]]}})
        };
        apply_index_status(&mut state, &status(true, 5));
        assert_eq!(state.ext.local_index.revision, 0);
        apply_index_status(&mut state, &status(false, 5));
        apply_index_status(&mut state, &status(false, 5));
        let idx = &state.ext.local_index;
        assert_eq!((idx.revision, idx.all_facet_total), (1, 3));
        assert_eq!(idx.all_tags[0], [("live".to_string(), 2)]);
    }

    #[test]
    fn what_was_looked_up_fills_what_the_file_lacks() {
        let f = parse_index_file(&json!({
            "name": "a.nam", "displayName": "", "path": "p",
            "metadata": {"architecture": "WaveNet"},
            "externalMetadata": {"authorUsername": "kim", "toneId": 7},
        }));
        assert_eq!((f.display_name.as_str(), f.creator.as_str()), ("a.nam", "kim"));
        assert_eq!(f.architecture_version, "A1");
        assert_eq!(f.external.iter().find(|p| p.0 == "toneId").unwrap().1, "7");
    }
}

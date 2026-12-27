//! One model or IR in a list, whether an entry of the library or a file in a folder
//! (`resourceBrowser/resourceRow.ts`).

use std::sync::Arc;

use crate::app_state::AppState;
use crate::i18n::tr;
use crate::model::LibraryResource;
use crate::model_ext::LocalIndexEntry;
use crate::protocol_ext::architecture_badge;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowStatus {
    #[default]
    Ok,
    NotFound,
    /// Not found here, though a file with its bytes is somewhere else.
    Moved,
    Offline,
}

#[derive(Clone, Debug, Default)]
pub struct LibRow {
    pub key: String,
    pub origin_is_library: bool,
    pub name: String,
    /// "nam" or "ir".
    pub resource_type: String,
    pub category: String,
    pub creator: String,
    pub gear: String,
    pub tone_type: String,
    pub architecture: String,
    pub file_path: String,
    /// The entry it is, or the one the file is filed under.
    pub library_id: String,
    pub in_library: bool,
    pub index_entry_id: String,
    pub content_hash: String,
    pub status: RowStatus,
    pub tags: Vec<String>,
    pub size_bytes: u64,
    /// When it was added, or the file last changed.
    pub added_ms: i64,
    pub pack_key: String,
    pub pack_title: String,
    pub image_url: String,
    pub in_use: bool,
    /// Loaded in the chain now.
    pub live: bool,
    pub built_in: bool,
    /// "tone3000", "built-in", "local", "imported" or "unknown"; empty for a file.
    pub origin: String,
    pub in_app_data: Option<bool>,
    pub copies: usize,
    pub not_indexed: bool,
    pub folder_label: String,
    pub folder_path: String,
    pub description: String,
    pub metadata: Arc<[(String, String)]>,
    pub external: Arc<[(String, String)]>,
    pub other_locations: Vec<String>,
}

pub fn find_meta<'a>(pairs: &'a [(String, String)], key: &str) -> &'a str {
    pairs.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v.as_str())
}

impl LibRow {
    /// A value of its metadata, or of what was looked up for it.
    pub fn meta(&self, key: &str) -> &str {
        let own = find_meta(&self.metadata, key);

        if own.is_empty() {
            find_meta(&self.external, key)
        } else {
            own
        }
    }

    pub fn is_available(&self) -> bool {
        self.status == RowStatus::Ok
    }

    pub fn favourite_key(&self) -> &str {
        if self.library_id.is_empty() {
            &self.index_entry_id
        } else {
            &self.library_id
        }
    }
}

/// What the chain and the favourites say about every row, read once for a list.
pub struct RowContext<'a> {
    s: &'a AppState,
    live_ids: Vec<(&'a str, &'a str)>,
    live_paths: Vec<String>,
    copies: std::collections::HashMap<(&'a str, &'a str), usize>,
    by_path: std::collections::HashMap<String, &'a LibraryResource>,
}

pub fn norm_path(p: &str) -> String {
    p.replace('\\', "/").to_lowercase()
}

fn parent_of(path: &str) -> &str {
    path.rfind(['/', '\\']).filter(|i| *i > 0).map_or("", |i| &path[..i])
}

impl<'a> RowContext<'a> {
    pub fn new(s: &'a AppState) -> Self {
        let mut live_ids = Vec::new();
        let mut live_paths = Vec::new();

        for n in s.client.active_preset.iter().flat_map(|p| p.graph.nodes.iter()) {
            for r in (0..4).filter_map(|i| n.resource_at(i)) {
                if !r.resource_id.is_empty() {
                    live_ids.push((r.resource_type.as_str(), r.resource_id.as_str()));
                }

                if !r.file_path.is_empty() {
                    live_paths.push(norm_path(&r.file_path));
                }
            }
        }

        let mut copies = std::collections::HashMap::new();
        let mut by_path = std::collections::HashMap::new();

        for (rtype, list) in &s.client.resources {
            for r in list {
                if !r.file_hash.is_empty() {
                    *copies.entry((rtype.as_str(), r.file_hash.as_str())).or_insert(0) += 1;
                }

                if !r.file_path.is_empty() {
                    by_path.insert(norm_path(&r.file_path), r);
                }
            }
        }

        Self {
            s,
            live_ids,
            live_paths,
            copies,
            by_path,
        }
    }

    pub fn is_favourite(&self, row: &LibRow) -> bool {
        is_favourite(self.s, row)
    }

    pub fn library_row(&self, r: &LibraryResource) -> LibRow {
        let live = self
            .live_ids
            .iter()
            .any(|(t, id)| *id == r.id && t.eq_ignore_ascii_case(&r.resource_type));
        let meta = |k: &str| find_meta(&r.metadata, k);
        let added = Some(meta("importedAt"))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| meta("createdAt"));
        LibRow {
            key: format!("lib:{}:{}", r.resource_type, r.id),
            origin_is_library: true,
            in_library: true,
            name: if r.name.trim().is_empty() {
                r.id.clone()
            } else {
                r.name.trim().to_string()
            },
            resource_type: r.resource_type.to_lowercase(),
            category: r.category.trim().to_string(),
            creator: r.creator.clone(),
            gear: gear_label(meta("gearMake"), meta("gearModel")),
            tone_type: tone_type_label(meta("toneType")),
            architecture: if r.resource_type.eq_ignore_ascii_case("ir") {
                String::new()
            } else {
                let a = if r.architecture_version.is_empty() {
                    &r.architecture
                } else {
                    &r.architecture_version
                };
                architecture_badge(a).to_string()
            },
            file_path: r.file_path.clone(),
            library_id: r.id.clone(),
            content_hash: r.file_hash.clone(),
            status: if r.file_missing {
                RowStatus::NotFound
            } else {
                RowStatus::Ok
            },
            tags: r.tags.clone(),
            size_bytes: r.size_bytes,
            added_ms: iso_to_ms(added),
            pack_key: r.pack_key.clone(),
            pack_title: r.pack_title.clone(),
            image_url: r.image_url.clone(),
            in_use: live || r.in_use,
            live,
            built_in: is_factory_provider(&r.provider),
            origin: r.origin.clone(),
            in_app_data: r.in_app_data,
            copies: self
                .copies
                .get(&(r.resource_type.as_str(), r.file_hash.as_str()))
                .copied()
                .unwrap_or(1),
            description: r.description.clone(),
            metadata: r.metadata.clone(),
            ..Default::default()
        }
    }

    /// A file of the index or of a folder. `base` is the folder the list is rooted at; the row says
    /// where below it the file is. `None` when the list is of one folder.
    pub fn file_row(&self, f: &LocalIndexEntry, base: Option<&str>) -> LibRow {
        let entry = self.by_path.get(&norm_path(&f.path)).copied().or_else(|| {
            (!f.library_id.is_empty())
                .then(|| self.s.client.find_library_resource(&f.resource_type, &f.library_id))
                .flatten()
        });
        let library_id = entry.map_or(f.library_id.clone(), |e| e.id.clone());
        let live = self.live_paths.contains(&norm_path(&f.path))
            || (!library_id.is_empty() && self.live_ids.iter().any(|(_, id)| *id == library_id));
        let is_ir = f.resource_type.eq_ignore_ascii_case("ir");
        let own = |k: &str| {
            let v = find_meta(&f.metadata, k);

            if v.is_empty() { find_meta(&f.external, k) } else { v }
        };

        let status = match f.index_status.as_str() {
            "offline" => RowStatus::Offline,
            "missing" if f.moved => RowStatus::Moved,
            "missing" => RowStatus::NotFound,
            _ => RowStatus::Ok,
        };

        let parent = parent_of(&f.path);
        LibRow {
            key: format!("file:{}", f.path),
            origin_is_library: false,
            in_library: entry.is_some() || f.already_in_library,
            name: entry
                .map(|e| e.name.trim())
                .filter(|n| !n.is_empty())
                .unwrap_or(f.display_name.trim())
                .to_string(),
            resource_type: if is_ir { "ir" } else { "nam" }.to_string(),
            category: entry.map_or(&f.category, |e| &e.category).trim().to_string(),
            creator: if f.creator.is_empty() {
                entry.map(|e| e.creator.clone()).unwrap_or_default()
            } else {
                f.creator.clone()
            },
            gear: if is_ir {
                String::new()
            } else {
                gear_label(own("gearMake"), own("gearModel"))
            },
            tone_type: if is_ir {
                String::new()
            } else {
                tone_type_label(own("toneType"))
            },
            architecture: if is_ir {
                String::new()
            } else {
                f.architecture_version.clone()
            },
            file_path: f.path.clone(),
            library_id,
            index_entry_id: f.index_entry_id.clone(),
            content_hash: f.content_hash.clone(),
            status,
            tags: entry.map_or_else(|| f.tags.clone(), |e| e.tags.clone()),
            built_in: entry.is_some_and(|e| is_factory_provider(&e.provider)),
            size_bytes: f.size_bytes,
            added_ms: f.mtime_ns / 1_000_000,
            image_url: entry
                .map(|e| e.image_url.clone())
                .filter(|u| !u.is_empty())
                .unwrap_or_else(|| f.image_url.clone()),
            in_use: live || entry.is_some_and(|e| e.in_use),
            live,
            copies: f.duplicate_count.max(1),
            not_indexed: f.index_status.is_empty() && f.index_entry_id.is_empty() && f.content_hash.is_empty(),
            folder_label: base.map(|b| folder_label_within(parent, b)).unwrap_or_default(),
            folder_path: base.map(|_| parent.to_string()).unwrap_or_default(),
            description: entry.map(|e| e.description.clone()).unwrap_or_default(),
            metadata: f.metadata.clone(),
            external: if f.external.is_empty() {
                entry.map_or_else(Default::default, |e| e.metadata.clone())
            } else {
                f.external.clone()
            },
            other_locations: f.other_locations.clone(),
            ..Default::default()
        }
    }
}

/// What comes with the app, which has no Edit (`isFactoryProvider` in `resourceBrowser/factoryProvider.ts`).
pub fn is_factory_provider(provider: &str) -> bool {
    matches!(
        provider.trim().to_lowercase().as_str(),
        "built-in" | "builtin" | "factory" | "factory-archives"
    )
}

pub fn is_favourite(s: &AppState, row: &LibRow) -> bool {
    let fav = &s.client.ext.resource_favorites;
    let has = |k: &str| !k.is_empty() && fav.contains(k);
    has(&row.library_id)
        || has(&row.index_entry_id)
        || (!row.content_hash.is_empty() && fav.contains(&format!("idx:{}", row.content_hash)))
}

fn folder_label_within(parent: &str, base: &str) -> String {
    let forward = parent.replace('\\', "/");
    let base = base.replace('\\', "/");
    let base = base.trim_end_matches('/');

    if base.is_empty() {
        return forward;
    }

    match forward.get(..base.len()) {
        Some(head) if head.eq_ignore_ascii_case(base) => forward[base.len()..].trim_start_matches('/').to_string(),
        _ => forward,
    }
}

/// "2024-05-01T10:20:30.500Z" as milliseconds since 1970; 0 when it is no such date.
pub fn iso_to_ms(text: &str) -> i64 {
    let num = |from: usize, to: usize| text.get(from..to).and_then(|t| t.parse::<i64>().ok());
    let (Some(y), Some(m), Some(d)) = (num(0, 4), num(5, 7), num(8, 10)) else {
        return 0;
    };
    let (h, min, s) = (
        num(11, 13).unwrap_or(0),
        num(14, 16).unwrap_or(0),
        num(17, 19).unwrap_or(0),
    );
    // Days since 1970 of a civil date (Howard Hinnant's days_from_civil).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    (((days * 24 + h) * 60 + min) * 60 + s) * 1000
}

/// Lower case, each run of anything but letters and digits as one space, padded to match words.
pub fn as_words(text: &str) -> String {
    let words: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    format!(" {} ", words.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Whether a gear or tone type is the text of a form nobody filled in.
pub fn is_placeholder(gear: &str) -> bool {
    let w = as_words(gear);
    (w.contains(" make ") && w.contains(" model "))
        || w.contains(" null ")
        || [" unknown ", " n a ", " none ", " other "].contains(&w.as_str())
}

pub fn gear_label(make: &str, model: &str) -> String {
    let (make, model) = (make.trim(), model.trim());
    let gear = if make.is_empty() || model.to_lowercase().starts_with(&make.to_lowercase()) {
        model.to_string()
    } else {
        format!("{make} {model}").trim().to_string()
    };

    if is_placeholder(&gear) { String::new() } else { gear }
}

pub fn tone_type_label(tone_type: &str) -> String {
    let text = tone_type.replace('_', " ").trim().to_string();

    if is_placeholder(&text) { String::new() } else { text }
}

/// What a category is shown as: the six kinds by one name each, anything else as written.
pub fn kind_name(category: &str) -> String {
    let text = category.trim();
    let normal = text.to_lowercase().replace('_', " ");
    let bare = normal.strip_suffix(" irs").or(normal.strip_suffix(" ir"));

    match normal.as_str() {
        "full rig" | "full rigs" | "full-rig" | "full-rigs" | "fullrig" | "fullrigs" => tr("library.fullRigs"),
        "preamp" | "preamps" | "pre-amp" | "pre-amps" | "pre amp" | "pre amps" | "preamplifier" | "preamplifiers" => {
            tr("common.preamps")
        }
        "amp" | "amps" | "amplifier" | "amplifiers" => tr("common.amps"),
        "pedal" | "pedals" => tr("common.pedals"),
        "cab" | "cabs" | "cabinet" | "cabinets" => tr("library.cabs"),
        "reverb" | "reverbs" => tr("library.reverbs"),
        _ => match bare {
            Some("cab" | "cabs" | "cabinet" | "cabinets") => tr("library.cabs"),
            Some("reverb" | "reverbs") => tr("library.reverbs"),
            _ => text,
        },
    }

    .to_string()
}

pub fn type_label(resource_type: &str) -> &'static str {
    if resource_type.eq_ignore_ascii_case("ir") {
        tr("common.ir")
    } else {
        tr("common.model")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_sort_as_times() {
        assert_eq!(iso_to_ms("1970-01-02T00:00:01Z"), 86_401_000);
        assert_eq!(iso_to_ms("2024-02-29T12:00:00.123Z"), 1_709_208_000_000);
        assert_eq!(iso_to_ms("yesterday"), 0);
    }

    #[test]
    fn a_gear_nobody_filled_in_is_not_shown() {
        assert_eq!(gear_label("Unknown-Make", "Any Model"), "");
        assert_eq!(gear_label("Fender", "Fender Twin"), "Fender Twin");
        assert_eq!(gear_label("Fender", "Twin"), "Fender Twin");
        assert_eq!(gear_label("", "N/A"), "");
        assert_eq!(tone_type_label("T3K-Null"), "");
        assert_eq!(tone_type_label("high_gain"), "high gain");
    }

    #[test]
    fn a_folder_is_named_from_the_one_listed() {
        assert_eq!(folder_label_within("D:\\T\\Amps\\Hot", "D:/T"), "Amps/Hot");
        assert_eq!(folder_label_within("D:\\T", "D:/T/"), "");
        assert_eq!(folder_label_within("D:\\T", ""), "D:/T");
    }

    #[test]
    fn categories_have_one_name_each() {
        assert_eq!(kind_name("full_rig"), kind_name("Full-Rigs"));
        assert_eq!(kind_name("Cab IRs"), kind_name("cabinet"));
        assert_eq!(kind_name(" My stuff "), "My stuff");
    }
}

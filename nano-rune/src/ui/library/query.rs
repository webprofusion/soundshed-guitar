//! What the lists ask the engine for: pages of the index, and a folder's own files
//! (`tonesPanel/models/data.ts`).

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::model::{Group, ModelsFilter, Source, kind_options, same_category, uses_index};
use super::{ListState, Surface, active_root, current_folder, effective_filter, list, list_mut, query_text};
use crate::app_config;
use crate::app_state::{AppState, ResourcePickerTab, TonesTab};
use crate::model::Page;
use crate::model_ext::{FolderListing, category_matches_hint};

const PAGE: usize = 200;
/// The engine sends no more than this many at once.
const MOST: usize = 2000;
const TYPING: Duration = Duration::from_millis(140);

/// The list on screen, if one is: the dialog's before the page's under it.
pub fn shown(s: &AppState) -> Option<Surface> {
    if s.resource_picker.is_some() {
        return (s.resource_picker_tab == ResourcePickerTab::Library).then_some(Surface::Picker);
    }

    (s.page == Page::Tones && s.tones_tab == TonesTab::Library).then_some(Surface::Page)
}

/// The `queryLocalIndex` request for one page, whose filter, order and total are the engine's.
fn index_query(filter: &ModelsFilter, folder: &str, query: &str, from_all: bool, offset: usize, limit: usize) -> Value {
    let copies = filter.copies_of.as_ref();

    let library = match filter.status.as_str() {
        status if from_all && status != "offline" => "notIn",
        "in-library" if copies.is_none() => "in",
        "not-in-library" if copies.is_none() => "notIn",
        _ => "",
    };

    let sort = match filter.sort.as_str() {
        "recent" => "modified",
        "size" => "size",
        _ => "name",
    };

    let mut q = json!({
        "scope": if folder.is_empty() || copies.is_some() { "all" } else { "subfolders" },
        "folderPath": if copies.is_some() { "" } else { folder },
        "query": if copies.is_some() { "" } else { query },
        "resourceType": if copies.is_some() || filter.kind == "all" { "" } else { filter.kind.as_str() },
        "status": match filter.status.as_str() {
            "not-found" if copies.is_none() => "missing",
            "offline" if copies.is_none() => "offline",
            _ => "",
        },
        "duplicatesOnly": false,
        "tags": if copies.is_some() { Vec::new() } else { filter.tags.clone() },
        "library": library,
        "favorites": copies.is_none() && filter.favourites_only,
        "sort": sort,
        "sortDescending": sort != "name",
        "offset": offset,
        "limit": limit,
    });

    if let Some(c) = copies {
        q["contentHash"] = json!(c.content_hash);
    } else if filter.category != "all" {
        q["category"] = json!(filter.category);
    }

    q
}

/// What the list needs from the engine, as one text that changes with it.
fn wanted(s: &AppState, on: Surface) -> String {
    let filter = effective_filter(s, on);
    let source = &list(s, on).source;
    let query = query_text(s, on);
    let revision = s.client.ext.local_index.revision;

    if uses_index(source, &filter, query) {
        let library: usize = if *source == Source::All {
            s.client.resources.values().map(Vec::len).sum()
        } else {
            0
        };
        let q = index_query(&filter, &current_folder(s, on), query, *source == Source::All, 0, PAGE);
        format!("index|{on:?}|{revision}|{library}|{q}")
    } else if source.group() == Group::Folders {
        format!("folder|{revision}|{}", current_folder(s, on))
    } else {
        "library".to_string()
    }
}

/// Whether what the engine last sent is for the list as it is now.
pub fn is_answered(s: &AppState, on: Surface) -> bool {
    s.lib_ui.asked == wanted(s, on)
}

/// The place the page last showed, once, when the settings are there to say so.
fn load_source(s: &mut AppState) {
    if s.lib_ui.source_loaded || s.client.ext.app_settings.is_empty() {
        return;
    }

    s.lib_ui.source_loaded = true;
    let kept = s
        .client
        .ext
        .app_settings
        .get(app_config::RESOURCES_MODELS_IRS_SOURCE)
        .and_then(Value::as_str)
        .and_then(Source::parse)
        .unwrap_or_default();

    if kept != s.lib_ui.page.source {
        super::set_source(s, Surface::Page, kept);
    }
}

/// Sets the dialog's list up for a slot when it opens: the whole library, limited to the slot's
/// category, or to that of what it holds.
fn open_picker(s: &mut AppState) {
    let Some(rp) = s.resource_picker.clone() else {
        if s.lib_ui.picker_for.take().is_some() {
            super::picker_t3k::closed(s);
        }

        s.lib_ui.cab_pick = None;
        return;
    };
    let slot = (rp.node_id.clone(), rp.resource_type.clone(), rp.resource_index);

    if s.lib_ui.picker_for.as_ref() == Some(&slot) {
        return;
    }

    let options = kind_options(&super::kind_counts(s), Some(&rp.resource_type));
    let named = |hint: &str| {
        options
            .iter()
            .find(|o| {
                o.category != "all" && (same_category(&o.category, hint) || category_matches_hint(&o.category, hint))
            })
            .map(|o| o.category.clone())
    };
    let mut category = if rp.category.is_empty() || s.resource_picker_for_cab_match {
        None
    } else {
        named(&rp.category)
    };
    let held = s
        .client
        .find_library_resource(&rp.resource_type, &rp.original_resource_id)
        .map(|r| r.category.trim().to_string())
        .filter(|c| !c.is_empty());

    if let (Some(c), Some(h)) = (&category, held)
        && !same_category(c, &h)
    {
        category = named(&h);
    }

    s.lib_ui.picker = ListState {
        filter: ModelsFilter {
            kind: rp.resource_type.clone(),
            ..Default::default()
        },
        ..Default::default()
    };

    if let Some(c) = category {
        s.lib_ui.picker.filter.category = c;
        s.lib_ui.picker.slot_category = true;
    }

    super::picker_t3k::open(s, &rp);
    s.lib_ui.picker_for = Some(slot);
    s.lib_ui.cab_pick = None;
    s.lib_ui.asked.clear();
    s.proto.request_resource_library();
    s.proto.get_local_index_status();
}

/// Called on every poll: asks for what the list on screen has not got yet.
pub fn sync(s: &mut AppState) {
    load_source(s);
    open_picker(s);
    super::folders::watch(s);
    super::identify::step(s);
    crate::ui::tones_t3k::import::step(s);

    let Some(on) = shown(s) else {
        // Whatever comes on screen next asks afresh.
        s.lib_ui.asked.clear();
        return;
    };
    let text = query_text(s, on).to_string();

    if list(s, on).query != text {
        let l = list_mut(s, on);
        l.query = text;
        l.near_end = None;
        l.generation += 1;
        l.reveal = None;
    }

    let want = wanted(s, on);

    if want == s.lib_ui.asked {
        s.lib_ui.waiting = None;
        super::places::note_listed(s, on);
        next_page(s, on);
        return;
    }

    // While text is typed, one question for the pause and not one for each letter.
    if want.starts_with("index|") && s.lib_ui.asked.starts_with("index|") {
        let now = Instant::now();

        match &s.lib_ui.waiting {
            Some((text, since)) if *text == want => {
                if now.duration_since(*since) < TYPING {
                    return;
                }
            }
            _ => {
                s.lib_ui.waiting = Some((want, now));
                return;
            }
        }
    }

    s.lib_ui.waiting = None;

    if want.starts_with("index|") {
        // The same list asked for again keeps the pages it had.
        let again = without_revision(&want) == without_revision(&s.lib_ui.asked);
        let limit = if again {
            s.client.ext.local_index.items.len().div_ceil(PAGE).max(1) * PAGE
        } else {
            s.client.ext.local_index.items = Vec::new();
            s.client.ext.local_index.query_total = 0;
            s.client.ext.local_index.has_more = false;
            PAGE
        };
        request(s, on, 0, limit.min(MOST));
    } else if want.starts_with("folder|") {
        let path = current_folder(s, on);

        if path.is_empty() {
            super::set_source(s, on, Source::Folders);
            return;
        }

        let same = s.client.ext.local_index.listing.path == path;

        if !same {
            s.client.ext.local_index.listing = FolderListing {
                path: path.clone(),
                loading: true,
                ..Default::default()
            };
        }

        s.proto.list_resource_folder(&path);
    }

    s.lib_ui.asked = want;
}

fn without_revision(asked: &str) -> Option<&str> {
    asked.splitn(5, '|').nth(4)
}

fn request(s: &mut AppState, on: Surface, offset: usize, limit: usize) {
    let filter = effective_filter(s, on);
    let from_all = list(s, on).source == Source::All;
    let q = index_query(
        &filter,
        &current_folder(s, on),
        query_text(s, on),
        from_all,
        offset,
        limit,
    );
    s.proto.query_local_index(&mut s.client, q);
}

/// The next page of the index, once the list is scrolled near the end of the last.
fn next_page(s: &mut AppState, on: Surface) {
    let l = list(s, on);
    let idx = &s.client.ext.local_index;

    if s.lib_ui.asked.starts_with("folder|") {
        // A folder that has gone is left for the one the user added.
        let root = active_root(s, on).map(|r| r.path).unwrap_or_default();

        if idx.listing.error.is_some() && !l.folder.is_empty() && l.folder != root {
            list_mut(s, on).folder.clear();
            super::restart(s, on);
        }

        return;
    }

    let offset = idx.items.len();

    if !s.lib_ui.asked.starts_with("index|") || l.near_end != Some(offset) || !idx.has_more || idx.loading {
        return;
    }

    request(s, on, offset, PAGE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::library::model::CopiesOf;

    #[test]
    fn the_newest_and_the_largest_come_first() {
        let mut f = ModelsFilter::default();
        assert_eq!(index_query(&f, "", "", false, 0, 200)["sortDescending"], false);

        for (sort, name) in [("recent", "modified"), ("size", "size")] {
            f.sort = sort.into();
            let q = index_query(&f, "", "", false, 0, 200);
            assert_eq!(
                (q["sort"].as_str(), q["sortDescending"].as_bool()),
                (Some(name), Some(true))
            );
        }
    }

    #[test]
    fn all_leaves_out_what_the_library_has() {
        let mut f = ModelsFilter::default();
        assert_eq!(index_query(&f, "", "", true, 0, 200)["library"], "notIn");
        f.status = "offline".into();
        let q = index_query(&f, "", "", true, 0, 200);
        assert_eq!(
            (q["library"].as_str(), q["status"].as_str()),
            (Some(""), Some("offline"))
        );
        f.status = "in-library".into();
        assert_eq!(index_query(&f, "D:/t", "", false, 0, 200)["library"], "in");
    }

    #[test]
    fn copies_are_looked_for_everywhere() {
        let f = ModelsFilter {
            category: "amp".into(),
            tags: vec!["live".into()],
            copies_of: Some(CopiesOf {
                content_hash: "h1".into(),
                resource_type: "nam".into(),
                name: "x".into(),
            }),
            ..Default::default()
        };
        let q = index_query(&f, "D:/t", "plexi", false, 0, 200);
        assert_eq!(
            (q["scope"].as_str(), q["contentHash"].as_str()),
            (Some("all"), Some("h1"))
        );
        assert_eq!((q["query"].as_str(), q["category"].as_str()), (Some(""), None));
        assert!(q["tags"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_rescan_asks_for_the_same_list() {
        assert_eq!(
            without_revision("index|Page|1|40|{\"q\":\"a|b\"}"),
            without_revision("index|Page|2|41|{\"q\":\"a|b\"}")
        );
        assert_ne!(
            without_revision("index|Page|1|40|{a}"),
            without_revision("index|Page|1|40|{b}")
        );
    }
}

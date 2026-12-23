//! Where the player was in the folders, kept in the web UI's own settings (`folderRoots.ts`), so
//! that a place chosen in one UI is the place opened in the other.
//!
//! `resources.folderBrowser.activeRootId` is the folder last shown. The two location settings are
//! objects of `{ "<context>": { "rootId", "path" } }`: a context is the library page or a kind of
//! slot ("nam-amp", "ir-cab", "ir-cab#1").

use serde_json::{Map, Value, json};

use super::{Surface, active_root, list, open_folder, roots};
use crate::app_config;
use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::model::{GUID_IR_CAB, GUID_NAM_PEDAL};
use crate::model_ext::FolderRoot;

const PAGE_CONTEXT: &str = "models-page";

/// `normalizeFolderPath`: a path as folders are compared.
fn norm_path(path: &str) -> String {
    super::row::norm_path(path).trim_end_matches('/').to_string()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub root_id: String,
    pub path: String,
}

/// The kind of slot a context is of: "ir-cab#1" is an "ir-cab".
fn role(context: &str) -> &str {
    context.split('#').next().unwrap_or(context)
}

fn role_label(context: &str) -> &'static str {
    match role(context) {
        "nam-amp" => tr("common.amps"),
        "nam-fx" => tr("common.pedals"),
        "ir-cab" => tr("library.cabs"),
        "ir-reverb" => tr("library.reverbs"),
        "blend-models" => tr("library.blendModels"),
        _ => tr("library.modelsAndIrs2"),
    }
}

/// `resolveResourceContextKey` (signalPath/resourceContext.ts).
fn slot_context(node_type: &str, resource_type: &str, category: &str, index: i32) -> String {
    if !resource_type.eq_ignore_ascii_case("ir") {
        let pedal = node_type.eq_ignore_ascii_case(GUID_NAM_PEDAL);
        return if pedal { "nam-fx" } else { "nam-amp" }.into();
    }

    if category == "reverb" {
        "ir-reverb".into()
    } else if index > 0 && node_type.eq_ignore_ascii_case(GUID_IR_CAB) {
        format!("ir-cab#{index}")
    } else {
        "ir-cab".into()
    }
}

pub fn context(s: &AppState, on: Surface) -> String {
    if on == Surface::Page {
        return PAGE_CONTEXT.into();
    }

    if s.resource_picker_for_cab_match {
        return "ir-match".into();
    }

    let Some(rp) = &s.resource_picker else {
        return "default".into();
    };
    let kind = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&rp.node_id))
        .map_or("", |n| n.node_type.as_str());
    slot_context(kind, &rp.resource_type, &rp.category, rp.resource_index)
}

pub(super) fn within(path: &str, root: &str) -> bool {
    let (p, r) = (norm_path(path), norm_path(root));
    !p.is_empty() && !r.is_empty() && (p == r || p.strip_prefix(&r).is_some_and(|rest| rest.starts_with('/')))
}

fn place_of(setting: Option<&Value>, context: &str) -> Option<Place> {
    let entry = setting?.get(context)?;
    Some(Place {
        root_id: entry.get("rootId")?.as_str()?.to_string(),
        path: entry.get("path")?.as_str()?.to_string(),
    })
}

/// The setting with `context` at `place`, or without it. None when it says so already.
fn with_place(setting: Option<&Value>, context: &str, place: Option<&Place>) -> Option<Value> {
    if place_of(setting, context).as_ref() == place {
        return None;
    }

    let mut map = setting.and_then(Value::as_object).cloned().unwrap_or_default();

    match place {
        Some(p) => map.insert(context.into(), json!({ "rootId": p.root_id, "path": p.path })),
        None => map.remove(context),
    };

    Some(Value::Object(map))
}

/// The setting without the places inside a folder. None when it has none there.
fn without_root(setting: Option<&Value>, root_id: &str) -> Option<Value> {
    let map = setting?.as_object()?;
    let kept: Map<String, Value> = map
        .iter()
        .filter(|(_, v)| v.get("rootId").and_then(Value::as_str) != Some(root_id))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    (kept.len() != map.len()).then_some(Value::Object(kept))
}

/// A place in a folder there still is; the folder itself when the path is no longer below it.
fn resolved(place: Option<Place>, roots: &[FolderRoot]) -> Option<(FolderRoot, String)> {
    let place = place?;
    let root = roots.iter().find(|r| r.id == place.root_id)?.clone();
    let path = if within(&place.path, &root.path) {
        place.path
    } else {
        root.path.clone()
    };
    Some((root, path))
}

fn setting<'a>(s: &'a AppState, key: &str) -> Option<&'a Value> {
    s.client.ext.app_settings.get(key)
}

fn write(s: &mut AppState, key: &str, value: Option<Value>) {
    if let Some(value) = value {
        s.proto.set_app_setting(&mut s.client, key, value);
    }
}

/// The default folder of a kind of slot, if one is set and its folder is still there.
pub fn default_place(s: &AppState, on: Surface) -> Option<(FolderRoot, String)> {
    let defaults = setting(s, app_config::RESOURCES_FOLDER_BROWSER_DEFAULT_LOCATION_BY_CONTEXT);
    resolved(place_of(defaults, role(&context(s, on))), &roots(s))
}

/// Where a list opens in one of the folders; empty for the folder itself. A slot starts where it
/// was in this session, then at its default folder, then where it was in the last one.
pub fn start_in(s: &AppState, on: Surface, root: &FolderRoot) -> String {
    let context = context(s, on);
    let last = setting(s, app_config::RESOURCES_FOLDER_BROWSER_LAST_LOCATION_BY_CONTEXT);
    let start = if on == Surface::Page {
        place_of(last, &context).filter(|p| within(&p.path, &root.path))
    } else {
        let roots = roots(s);
        let seen = &s.lib_ui.places_seen;
        let seen = seen.get(&context).or_else(|| seen.get(role(&context))).cloned();
        resolved(seen, &roots)
            .or_else(|| default_place(s, on))
            .or_else(|| {
                let kept = place_of(last, &context).or_else(|| place_of(last, role(&context)));
                resolved(kept, &roots)
            })
            .map(|(r, path)| Place { root_id: r.id, path })
    };
    start
        .filter(|p| p.root_id == root.id && norm_path(&p.path) != norm_path(&root.path))
        .map(|p| p.path)
        .unwrap_or_default()
}

/// Notes which of the folders is shown.
pub fn set_active(s: &mut AppState, root_id: &str) {
    let key = app_config::RESOURCES_FOLDER_BROWSER_ACTIVE_ROOT_ID;

    if setting(s, key).and_then(Value::as_str) != Some(root_id) {
        write(s, key, Some(root_id.into()));
    }
}

/// Notes the folder a list shows, once the engine has listed it.
pub fn remember(s: &mut AppState, on: Surface, path: &str) {
    let Some(root) = active_root(s, on).filter(|_| !path.is_empty()) else {
        return;
    };
    let context = context(s, on);
    let place = Place {
        root_id: root.id,
        path: path.to_string(),
    };
    let key = app_config::RESOURCES_FOLDER_BROWSER_LAST_LOCATION_BY_CONTEXT;
    let changed = with_place(setting(s, key), &context, Some(&place));
    write(s, key, changed);
    s.lib_ui.places_seen.insert(context, place);
}

/// Forgets every place inside a folder taken off the list.
pub fn forget_root(s: &mut AppState, root_id: &str) {
    s.lib_ui.places_seen.retain(|_, p| p.root_id != root_id);

    for key in [
        app_config::RESOURCES_FOLDER_BROWSER_LAST_LOCATION_BY_CONTEXT,
        app_config::RESOURCES_FOLDER_BROWSER_DEFAULT_LOCATION_BY_CONTEXT,
    ] {
        let changed = without_root(setting(s, key), root_id);
        write(s, key, changed);
    }
}

pub fn is_default(s: &AppState, on: Surface, path: &str) -> bool {
    default_place(s, on).is_some_and(|(_, d)| norm_path(&d) == norm_path(path))
}

/// Makes a folder the default of this kind of slot, or clears it if it already is.
pub fn toggle_default(s: &mut AppState, on: Surface, path: &str) {
    let Some(root) = active_root(s, on) else { return };
    let context = context(s, on);
    let label = role_label(&context);
    let clear = is_default(s, on, path);
    let place = (!clear).then(|| Place {
        root_id: root.id,
        path: path.to_string(),
    });
    let key = app_config::RESOURCES_FOLDER_BROWSER_DEFAULT_LOCATION_BY_CONTEXT;
    let changed = with_place(setting(s, key), role(&context), place.as_ref());
    write(s, key, changed);
    let (title, body) = if clear {
        (
            tr("library.defaultFolderCleared"),
            tr_args("library.clearedDefaultFolderFor", &[("roleLabel", &label)]),
        )
    } else {
        (
            tr("library.defaultFolderSet"),
            tr_args("library.isNowTheDefaultFor", &[("path", &path), ("roleLabel", &label)]),
        )
    };
    s.client.set_toast(format!("{title}: {body}"));
}

pub fn go_to_default(s: &mut AppState, on: Surface) {
    if let Some((_, path)) = default_place(s, on) {
        open_folder(s, on, &path);
    }
}

/// The help of the two buttons: "go to" when there is a default elsewhere, and "set" or "clear".
pub fn default_help(s: &AppState, on: Surface, path: &str) -> (Option<String>, String) {
    let context = context(s, on);
    let label = role_label(&context);
    let here = is_default(s, on, path);
    let go = default_place(s, on)
        .filter(|_| !here)
        .map(|(_, d)| tr_args("library.goToDefaultFolderFor", &[("roleLabel", &label), ("path", &d)]));
    let set = if here {
        "library.defaultFolderForClickTo"
    } else {
        "library.setAsDefaultFolderFor"
    };
    (go, tr_args(set, &[("roleLabel", &label)]))
}

/// Whether the engine's listing is of the folder a list shows, and can be noted.
pub fn note_listed(s: &mut AppState, on: Surface) {
    let listing = &s.client.ext.local_index.listing;

    if listing.loading || listing.error.is_some() || !matches!(list(s, on).source, super::Source::Root(_)) {
        return;
    }

    let path = listing.path.clone();

    if norm_path(&path) == norm_path(&super::current_folder(s, on)) {
        remember(s, on, &path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(id: &str, path: &str) -> FolderRoot {
        FolderRoot {
            id: id.into(),
            label: String::new(),
            path: path.into(),
            exists: true,
        }
    }

    fn place(root_id: &str, path: &str) -> Place {
        Place {
            root_id: root_id.into(),
            path: path.into(),
        }
    }

    #[test]
    fn a_slot_is_named_as_the_web_ui_names_it() {
        assert_eq!(slot_context(GUID_NAM_PEDAL, "nam", "pedal", 0), "nam-fx");
        assert_eq!(slot_context("other", "nam", "full-rig", 0), "nam-amp");
        assert_eq!(slot_context(GUID_IR_CAB, "ir", "cab", 0), "ir-cab");
        assert_eq!(slot_context(GUID_IR_CAB, "ir", "cab", 1), "ir-cab#1");
        assert_eq!(slot_context("other", "ir", "cab", 1), "ir-cab");
        assert_eq!(slot_context("other", "ir", "reverb", 0), "ir-reverb");
        assert_eq!(role("ir-cab#1"), "ir-cab");
    }

    #[test]
    fn a_place_is_written_beside_the_others_and_only_when_it_changes() {
        let was =
            json!({ "ir-cab": { "rootId": "r1", "path": "D:/IR" }, "nam-amp": { "rootId": "r2", "path": "D:/NAM/A" } });
        let p = place("r2", "D:\\NAM\\B");
        let now = with_place(Some(&was), "nam-amp", Some(&p)).expect("changed");
        assert_eq!(
            now,
            json!({ "ir-cab": { "rootId": "r1", "path": "D:/IR" }, "nam-amp": { "rootId": "r2", "path": "D:\\NAM\\B" } })
        );
        assert_eq!(place_of(Some(&now), "nam-amp"), Some(p.clone()));
        assert_eq!(with_place(Some(&now), "nam-amp", Some(&p)), None);
        assert_eq!(with_place(None, "models-page", None), None);
        assert_eq!(
            with_place(Some(&now), "nam-amp", None),
            Some(json!({ "ir-cab": was["ir-cab"] }))
        );
        assert_eq!(
            without_root(Some(&was), "r1"),
            Some(json!({ "nam-amp": was["nam-amp"] }))
        );
        assert_eq!(without_root(Some(&was), "r9"), None);
    }

    #[test]
    fn a_place_that_is_not_one_is_passed_over() {
        for bad in [
            json!([]),
            json!("x"),
            json!({ "a": { "rootId": 1, "path": "D:/" } }),
            json!({ "a": { "path": "D:/" } }),
        ] {
            assert_eq!(place_of(Some(&bad), "a"), None);
        }

        let roots = [root("r1", "D:\\NAM\\")];
        let path = |p| resolved(Some(p), &roots).map(|(_, path)| path);
        assert_eq!(path(place("r1", "d:/nam/Amps")).as_deref(), Some("d:/nam/Amps"));
        assert_eq!(path(place("r1", "D:/NAMES")).as_deref(), Some("D:\\NAM\\"));
        assert_eq!(path(place("gone", "D:/NAM")), None);
    }
}

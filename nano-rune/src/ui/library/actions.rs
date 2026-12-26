//! What the rows, their menus and the bulk bar do to the library and the index
//! (`models/actions.ts`, `resourceBrowser/rowActions.ts`).

use serde_json::{Map, Value, json};

use super::chrome::Menu;
use super::model::{ModelsFilter, Source, describe_rows, grouped};
use super::row::{LibRow, RowStatus, is_favourite, norm_path};
use super::{Surface, edit, folders, identify, list, list_mut, restart, tag_manager};
use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, PendingPresetAction, TonesTab};
use crate::i18n::{tr, tr_args};
use crate::model::Page;
use crate::model_ext::{BlendDefinition, ResourceUse, Tone3000Tone};
use crate::saved_filters;
use crate::text_field::TextEdit;
use crate::ui::resource_rows::{copy_text_to_clipboard, format_size_bytes};

/// What the confirm dialog's OK does here (`ConfirmAction::Library`).
#[derive(Clone, Debug)]
pub enum LibraryAction {
    Delete(Vec<(String, String)>),
    RemoveFromIndex(String),
    RemoveNotFound,
    /// The name typed keeps this filter.
    SaveFilter(Box<saved_filters::LibraryFilter>),
    /// The name typed replaces this tag.
    RenameTag(String),
    MergeTags(Vec<String>, String),
    DeleteTag(String),
    LoadPreset {
        id: String,
        edit: bool,
    },
    /// Opens Your Presets on what this name finds.
    ShowPresets(String),
}

impl LibraryAction {
    pub fn is_destructive(&self) -> bool {
        !matches!(
            self,
            Self::SaveFilter(_)
                | Self::RenameTag(_)
                | Self::MergeTags(..)
                | Self::LoadPreset { .. }
                | Self::ShowPresets(_)
        )
    }

    pub fn run(self, s: &mut AppState, typed: &str) {
        match self {
            Self::Delete(items) => s.proto.cleanup_resource_library(&items),
            Self::RemoveFromIndex(id) => {
                s.proto.send("removeLocalIndexEntry", json!({ "entryId": id }));
                s.client.ext.local_index.revision += 1;
            }
            Self::ShowPresets(name) => show_presets(s, &name),
            Self::RemoveNotFound => s.proto.remove_missing_local_index_entries(),
            Self::SaveFilter(filter) => save_filter(s, typed, *filter),
            Self::RenameTag(old) => {
                let new = typed.trim();

                if !new.is_empty() && new != old {
                    tag_manager::rename(s, &old, new);
                    s.client
                        .set_toast(tr_args("library.isNow", &[("oldTag", &old), ("newTag", &new)]));
                }
            }
            Self::MergeTags(sources, target) => {
                for tag in &sources {
                    tag_manager::rename(s, tag, &target);
                }

                s.client.set_toast(tr_args(
                    "library.mergedTagsInto",
                    &[("count", &sources.len()), ("targetTag", &target)],
                ));
            }
            Self::DeleteTag(tag) => {
                tag_manager::delete(s, &tag);
                s.client
                    .set_toast(tr_args("library.removedFromAllEditableResources", &[("tag", &tag)]));
            }
            Self::LoadPreset { id, edit } => {
                s.client.let_edits_go();
                load_preset(s, &id, edit);
            }
        }
    }
}

pub fn confirm(s: &mut AppState, title: &str, message: String, ok: &str, action: LibraryAction) {
    s.ask_confirm(title, message.replace("//", "\n\n"), ok, ConfirmAction::Library(action));
}

/// Keeps the filter under a name, in place of one of the same name, and shows it.
fn save_filter(s: &mut AppState, name: &str, filter: saved_filters::LibraryFilter) {
    let name = name.trim();

    if name.is_empty() {
        return;
    }

    let saved = saved_filters::with_saved(s.saved_library_filters(), name, filter);
    s.proto.set_app_setting(
        &mut s.client,
        app_config::RESOURCES_SAVED_FILTERS,
        saved_filters::to_setting(&saved),
    );
    super::set_source(s, Surface::Page, Source::Saved(name.to_string()));
    s.client.set_toast(format!("{}: {name}", tr("library.filtersSaved")));
}

/// "Save these filters…": asks for the name.
pub fn ask_save_filter(s: &mut AppState) {
    let filter = super::effective_filter(s, Surface::Page).to_saved(super::query_text(s, Surface::Page));
    s.lib_ui.popover = None;
    s.ask_prompt(
        tr("library.saveTheseFilters"),
        tr("library.nameTheseFiltersTheyAppear"),
        "",
        "",
        tr("common.save"),
        ConfirmAction::Library(LibraryAction::SaveFilter(Box::new(filter))),
    );
}

pub fn reveal(s: &mut AppState, path: &str) {
    if !path.is_empty() {
        s.proto.reveal_file_in_folder(path);
    }
}

pub fn copy_path(s: &mut AppState, path: &str) {
    if path.is_empty() {
        return;
    }

    let said = if copy_text_to_clipboard(path) {
        tr("library.pathCopied")
    } else {
        tr("library.couldNotCopyThePath")
    };
    s.client.set_toast(format!("{said}: {path}"));
}

/// Says which presets an entry cannot be deleted for, and offers to show them. False when no preset
/// is known to use it.
fn explain_in_use(s: &mut AppState, row: &LibRow) -> bool {
    let presets: Vec<String> = s
        .client
        .find_library_resource(&row.resource_type, &row.library_id)
        .into_iter()
        .flat_map(|e| e.used_by.iter())
        .filter(|u| u.kind == "preset")
        .map(|u| u.name.clone())
        .collect();
    let Some(first) = presets.first() else {
        return false;
    };
    let named = presets[..presets.len().min(3)].join(", ");
    let message = tr_args(
        "library.inUseCannotDelete",
        &[("name", &row.name), ("count", &presets.len()), ("presets", &named)],
    );
    let action = LibraryAction::ShowPresets(first.clone());
    confirm(s, tr("common.inUse2"), message, tr("library.showPresets"), action);
    true
}

fn show_presets(s: &mut AppState, name: &str) {
    if s.resource_picker.is_some() {
        crate::ui::resource_picker::revert_picker(s);
    }

    s.preset_search = TextEdit::new(name);
    s.preset_chooser_folder.clear();
    s.preset_chooser_tags.clear();
    s.page = Page::Tones;
    s.tones_tab = TonesTab::YourPresets;
}

/// Asks, then deletes library entries; those in use are kept, as the question says.
pub fn ask_delete(s: &mut AppState, rows: &[LibRow]) {
    let entries: Vec<&LibRow> = rows.iter().filter(|r| r.origin_is_library && !r.built_in).collect();
    let gone: Vec<LibRow> = entries.iter().filter(|r| !r.in_use).map(|r| (*r).clone()).collect();
    let kept = entries.len() - gone.len();

    if gone.is_empty() {
        if let [only] = entries[..]
            && explain_in_use(s, only)
        {
            return;
        }

        if let Some(first) = entries.first() {
            let why = if kept == 1 {
                tr_args("library.isInUse", &[("name", &first.name)])
            } else {
                tr_args("library.allAreInUse", &[("kept", &kept)])
            };
            s.client.set_toast(format!("{}. {why}", tr("library.nothingDeleted")));
        }

        return;
    }

    let stored: u64 = gone
        .iter()
        .filter(|r| r.in_app_data == Some(true))
        .map(|r| r.size_bytes)
        .sum();
    let what = if gone.len() == 1 {
        format!("\"{}\"", gone[0].name)
    } else {
        describe_rows(&gone)
    };
    let mut lines = vec![tr_args("library.deleteFromYourLibrary", &[("what", &what)])];

    if kept > 0 {
        lines.push(tr_args("library.inUseWillBeKept", &[("count", &kept)]));
    }

    lines.push(if stored > 0 {
        tr_args("library.filesStoredByTheApp", &[("stored", &format_size_bytes(stored))])
    } else {
        tr("library.filesInYourOwnFolders").to_string()
    });
    let title = if gone.len() == 1 {
        tr("common.delete").to_string()
    } else {
        tr_args("common.delete2", &[("name", &gone.len())])
    };
    let items = gone.into_iter().map(|r| (r.resource_type, r.library_id)).collect();
    confirm(
        s,
        &title,
        lines.join("\n\n"),
        tr("common.delete"),
        LibraryAction::Delete(items),
    );
}

pub fn ask_remove_from_index(s: &mut AppState, row: &LibRow) {
    if row.index_entry_id.is_empty() || row.status == RowStatus::Offline {
        return;
    }

    confirm(
        s,
        tr("library.removeFromIndex2"),
        tr_args("library.removeFromTheIndexIts", &[("name", &row.name)]),
        tr("common.remove"),
        LibraryAction::RemoveFromIndex(row.index_entry_id.clone()),
    );
}

/// The category a file is added under: its own, or "cab" for an IR that has none.
pub fn add_category(row: &LibRow) -> &str {
    if row.category.is_empty() && row.resource_type == "ir" {
        "cab"
    } else {
        &row.category
    }
}

fn can_add(row: &LibRow) -> bool {
    !row.origin_is_library && !row.in_library && row.is_available()
}

/// `saveLocalLibraryResource` for a file, with what was looked up for it.
fn add_request(row: &LibRow, favourite: bool) -> Value {
    let mut metadata: Map<String, Value> = row
        .external
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();
    let file_name = row.file_path.rsplit(['/', '\\']).next().unwrap_or("");
    metadata.insert("sourceFileName".into(), file_name.into());
    metadata.insert("origin".into(), "folder-browser".into());
    json!({
        "requestId": format!("models-add-{}", row.key),
        "resourceType": row.resource_type,
        "name": row.name,
        "category": add_category(row),
        "tags": row.tags,
        "description": "",
        "filePath": row.file_path,
        "metadata": metadata,
        "favorite": favourite,
    })
}

/// Adds the files that are not in the library yet; answers how many there were.
pub fn add_to_library(s: &mut AppState, rows: &[LibRow], favourite: bool, quiet: bool) -> usize {
    let wanted: Vec<&LibRow> = rows.iter().filter(|r| can_add(r)).collect();

    for row in &wanted {
        s.proto.send("saveLocalLibraryResource", add_request(row, favourite));
        let path = norm_path(&row.file_path);
        let idx = &mut s.client.ext.local_index;

        for f in idx.items.iter_mut().chain(&mut idx.listing.files) {
            if norm_path(&f.path) == path {
                f.already_in_library = true;
            }
        }
    }

    if !wanted.is_empty() && !quiet {
        let what = if wanted.len() == 1 {
            wanted[0].name.clone()
        } else {
            tr_args("library.fileCount", &[("count", &wanted.len())])
        };
        s.client
            .set_toast(format!("{}: {what}", tr("library.addedToYourLibrary")));
    }

    wanted.len()
}

fn set_favourite(s: &mut AppState, id: &str, on: bool) {
    let changed = if on {
        s.client.ext.resource_favorites.insert(id.to_string())
    } else {
        s.client.ext.resource_favorites.remove(id)
    };

    if changed {
        s.proto
            .send("setResourceFavorite", json!({ "resourceId": id, "favorite": on }));
    }
}

/// The name a file in a folder is a favourite under: its index entry's, or its content's.
fn folder_favourite_key(row: &LibRow) -> Option<String> {
    if !row.index_entry_id.is_empty() {
        Some(row.index_entry_id.clone())
    } else {
        (!row.content_hash.is_empty()).then(|| format!("idx:{}", row.content_hash))
    }
}

/// The heart. A file the index does not know is added to the library, which can hold the favourite.
pub fn toggle_favourite(s: &mut AppState, row: &LibRow) {
    let folder_key = folder_favourite_key(row);

    if is_favourite(s, row) {
        for id in [Some(row.library_id.clone()), folder_key].into_iter().flatten() {
            set_favourite(s, &id, false);
        }
    } else if !row.library_id.is_empty() {
        set_favourite(s, &row.library_id, true);
    } else if let Some(id) = folder_key {
        set_favourite(s, &id, true);
    } else if add_to_library(s, std::slice::from_ref(row), true, true) > 0 {
        s.client
            .set_toast(format!("{}: {}", tr("library.addedToYourLibraryAnd"), row.name));
    }

    // A list of favourites is asked for again; the engine lists it.
    if [Surface::Page, Surface::Picker]
        .into_iter()
        .any(|on| super::effective_filter(s, on).favourites_only)
    {
        s.client.ext.local_index.revision += 1;
    }
}

pub fn favourite_rows(s: &mut AppState, rows: &[LibRow]) {
    let mut unknown = Vec::new();

    for row in rows {
        let id = Some(row.library_id.clone())
            .filter(|id| !id.is_empty())
            .or_else(|| folder_favourite_key(row));

        match id {
            Some(id) => set_favourite(s, &id, true),
            None => unknown.push(row.clone()),
        }
    }

    let added = add_to_library(s, &unknown, true, true);
    let said = if added > 0 {
        tr("library.addedToYourLibraryAnd")
    } else {
        tr("library.addedToFavourites")
    };
    let what = if rows.len() == 1 {
        rows[0].name.clone()
    } else {
        describe_rows(rows)
    };
    s.client.set_toast(format!("{said}: {what}"));
}

/// The ⋯ menu of a row, which is also its right-click menu.
pub fn row_menu(s: &AppState, on: Surface, row: &LibRow) -> Menu {
    let mut m = Menu::default();
    let open = list(s, on).expanded.as_deref() == Some(row.key.as_str());
    let key = row.key.clone();
    m.item(
        if open {
            tr("library.hideDetails")
        } else {
            tr("common.details")
        },
        move |s| toggle_details(s, on, &key, false),
    );
    let here = row.is_available();
    let own = row.origin_is_library;

    if !row.built_in && (own || here) {
        let r = row.clone();
        m.item(tr("library.edit2"), move |s| edit::open(s, on, &r));
    }

    if can_add(row) {
        let r = row.clone();
        m.item(tr("library.addToLibrary"), move |s| {
            add_to_library(s, std::slice::from_ref(&r), false, false);
        });
    }

    if !row.file_path.is_empty() {
        let (at, copy) = (row.file_path.clone(), row.file_path.clone());
        m.item_if(here, tr("library.showInFolder"), move |s| reveal(s, &at));
        m.item(tr("library.copyPath"), move |s| copy_path(s, &copy));
    }

    if own && !row.built_in {
        let r = row.clone();
        m.item(tr("common.delete3"), move |s| ask_delete(s, std::slice::from_ref(&r)));
    } else if !own && !row.index_entry_id.is_empty() && matches!(row.status, RowStatus::NotFound | RowStatus::Moved) {
        let r = row.clone();
        m.item(tr("library.removeFromIndex"), move |s| ask_remove_from_index(s, &r));
    }

    m
}

/// What a pack's ⋯ offers; empty when every member is in use or built in.
pub fn pack_menu(rows: &[LibRow]) -> Menu {
    let mut m = Menu::default();
    let unused: Vec<LibRow> = rows.iter().filter(|r| !r.in_use && !r.built_in).cloned().collect();

    if !unused.is_empty() {
        m.item(tr_args("library.deleteUnused", &[("count", &unused.len())]), move |s| {
            ask_delete(s, &unused)
        });
    }

    m
}

/// The library models among the rows, which a blend can be made of.
pub fn blendable<'a>(rows: impl IntoIterator<Item = &'a LibRow>) -> Vec<String> {
    rows.into_iter()
        .filter(|r| r.resource_type == "nam" && !r.library_id.is_empty())
        .map(|r| r.library_id.clone())
        .collect()
}

/// Whether blends are offered: not in the blend editor's own model browser, which adds to the blend
/// being edited.
pub fn blends_offered(s: &AppState) -> bool {
    s.client.ext.blend_picks.is_none()
}

/// Opens the blend editor on the models: on the pack's own blend if it has one of them all.
pub fn create_blend(s: &mut AppState, title: &str, pack_key: &str, models: Vec<String>) {
    if models.len() < 2 {
        return;
    }

    let made = s
        .client
        .ext
        .blends
        .iter()
        .find(|b| !pack_key.is_empty() && b.models.len() == models.len() && models.iter().all(|m| b.models.contains(m)))
        .cloned();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_micros());
    let draft = made.unwrap_or_else(|| BlendDefinition {
        id: format!("blend-{stamp}"),
        name: title.to_string(),
        category: "amp".to_string(),
        models,
        ..Default::default()
    });
    crate::ui::designers::open_blend_editor(s, draft);
}

/// Goes to what uses an entry: loads the preset, or opens the blend, combo effect or chain.
pub fn open_use(s: &mut AppState, used: &ResourceUse, edit: bool) {
    match used.kind.as_str() {
        "preset" => s.settle_edits_then(
            None,
            ConfirmAction::Library(LibraryAction::LoadPreset {
                id: used.id.clone(),
                edit,
            }),
        ),
        "composite" => s.request_preset_action(PendingPresetAction::EditComposite(used.id.clone(), false)),
        "blend" => {
            if let Some(b) = s.client.ext.blends.iter().find(|b| b.id == used.id).cloned() {
                crate::ui::designers::open_blend_editor(s, b);
            }
        }
        "globalChain" => s.page = Page::Chain,
        _ => {}
    }
}

fn load_preset(s: &mut AppState, id: &str, edit: bool) {
    s.proto.load_preset(id);

    if edit {
        s.resource_picker = None;
        s.page = Page::Chain;
    }
}

/// The TONE3000 tone an entry came from, as far as the entry says.
pub fn tone_of(row: &LibRow) -> Option<Tone3000Tone> {
    let id = row.meta("toneId");

    if id.is_empty() {
        return None;
    }

    let title = [row.meta("toneTitle"), row.meta("groupName")]
        .into_iter()
        .find(|t| !t.is_empty())
        .map_or_else(|| tr_args("library.tone2", &[("toneId", &id)]), String::from);
    Some(Tone3000Tone {
        id: id.to_string(),
        title,
        creator: row.creator.clone(),
        gear: row.meta("gear").to_string(),
        format: if row.resource_type == "ir" { "ir" } else { "nam" }.to_string(),
        thumbnail_url: row.image_url.clone(),
        description: row.description.clone(),
        license: row.meta("licence").to_string(),
        url: format!("{}{id}", app_config::LINK_TONE3000_TONES),
        ..Default::default()
    })
}

pub fn open_tone(s: &mut AppState, tone: Tone3000Tone) {
    s.page = Page::Tones;
    s.tones_tab = TonesTab::Tone3000;
    s.resource_picker = None;
    crate::ui::tones_t3k::open_tone(s, tone);
}

/// The ⋯ menu of the toolbar: the files, the scan and the app's own copies.
pub fn tools_menu(s: &AppState, on: Surface) -> Menu {
    let mut m = Menu::default();
    let idx = &s.client.ext.local_index;
    let page = on == Surface::Page;

    if page && !matches!(list(s, on).source, Source::Folders | Source::Root(_)) {
        m.item(tr("library.importFiles"), folders::import_files);
    }

    if idx.maintained_elsewhere {
        m.note(tr("library.foldersAreScannedByThe"));
    } else {
        let label = if idx.running {
            tr("common.scanning")
        } else {
            tr("library.rescanFolders")
        };
        m.item_if(!idx.running, label, |s| s.proto.reindex_local_folders());
        let gone = idx.missing_locations;

        if page && gone > 0 {
            m.item_if(
                !idx.running,
                tr_args("library.removeNotFoundEntries", &[("notFound", &grouped(gone))]),
                move |s| {
                    confirm(
                        s,
                        tr("library.removeNotFoundEntries2"),
                        tr_args(
                            "library.removeNotFoundEntriesFrom",
                            &[("notFound", &grouped(gone)), ("count", &gone)],
                        ),
                        tr("common.remove"),
                        LibraryAction::RemoveNotFound,
                    )
                },
            );
        }
    }

    let files = identify::wanted(s, on);

    if !files.is_empty() {
        let n = files.len();
        let label = if n > identify::BATCH {
            tr_args(
                "library.identifyOnTone3000NextOf",
                &[("batch", &identify::BATCH), ("count", &grouped(n))],
            )
        } else {
            tr_args("library.identifyOnTone30002", &[("count", &n)])
        };
        m.item_if(!s.lib_ui.identify.is_running(), label, move |s| {
            identify::start(s, files.clone(), true)
        });
    }

    let own = |s: &AppState| -> Vec<(String, String, bool, u64)> {
        ["nam", "ir"]
            .into_iter()
            .flat_map(|t| s.client.resources.get(t).into_iter().flatten())
            .filter(|r| r.in_app_data == Some(true))
            .map(|r| (r.resource_type.clone(), r.id.clone(), r.in_use, r.size_bytes))
            .collect()
    };
    let stored = own(s);

    if page && s.client.ext.feature_enabled("resourceCleanup") {
        let unused: Vec<_> = stored.iter().filter(|r| !r.2).cloned().collect();
        let bytes: u64 = unused.iter().map(|r| r.3).sum();

        if !unused.is_empty() {
            let count = unused.len();
            let size = |before: &str, after: &str| {
                if bytes > 0 {
                    format!("{before}{}{after}", format_size_bytes(bytes))
                } else {
                    String::new()
                }
            };
            let (in_label, in_text) = (size(", ", ""), size(" (", ")"));
            m.item(
                tr_args(
                    "library.removeUnused",
                    &[("unusedCount", &grouped(count)), ("size", &in_label)],
                ),
                move |s| {
                    let items = unused.iter().map(|r| (r.0.clone(), r.1.clone())).collect();
                    confirm(
                        s,
                        tr("library.removeUnused2"),
                        tr_args(
                            "library.removeUnusedModelsAndIrs",
                            &[("total", &grouped(count)), ("size", &in_text), ("count", &count)],
                        ),
                        tr("common.remove"),
                        LibraryAction::Delete(items),
                    )
                },
            );
        }
    }

    m.item(tr("common.manageTags"), move |s| tag_manager::open(s, on));
    let total: u64 = stored.iter().map(|r| r.3).sum();

    if page && total > 0 {
        m.note(tr_args(
            "library.storedByTheApp",
            &[("totalBytes", &format_size_bytes(total))],
        ));
    }

    m
}

/// Lists everything that holds the same bytes as a row.
pub fn show_copies(s: &mut AppState, on: Surface, row: &LibRow) {
    let copies = super::model::CopiesOf {
        content_hash: row.content_hash.clone(),
        resource_type: row.resource_type.clone(),
        name: row.name.clone(),
    };
    super::set_filter(s, on, |f| f.copies_of = Some(copies));
}

/// Shows what a creator made: the library filtered to them, or a search where it cannot be.
pub fn show_creator(s: &mut AppState, on: Surface, name: &str) {
    if list(s, on).source.group() == super::model::Group::Library {
        super::set_filter(s, on, |f| f.creator = name.to_string());
    } else {
        super::set_query(s, on, name);
        restart(s, on);
    }
}

/// Turns "not found" or "not connected" on or off, from the counts over the list.
pub fn toggle_status(s: &mut AppState, on: Surface, status: &str) {
    if !matches!(list(s, on).source, Source::All | Source::Folders) {
        super::set_source(s, on, Source::Folders);
    }

    super::set_filter(s, on, |f: &mut ModelsFilter| {
        f.status = if f.status == status { "all" } else { status }.to_string();
    });
}

pub fn toggle_details(s: &mut AppState, on: Surface, key: &str, used_by: bool) {
    let l = list_mut(s, on);
    let open = l.expanded.as_deref() == Some(key) && (!used_by || l.used_by_tab);
    l.expanded = (!open).then(|| key.to_string());
    l.used_by_tab = used_by && !open;
    l.all_metadata = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_added_with_what_was_found_for_it() {
        let row = LibRow {
            key: "file:D:/t/Hot One.wav".into(),
            name: "Hot One".into(),
            resource_type: "ir".into(),
            file_path: "D:/t/Hot One.wav".into(),
            tags: vec!["live".into()],
            external: vec![("toneId".to_string(), "7".to_string())].into(),
            ..Default::default()
        };
        let q = add_request(&row, true);
        assert_eq!(
            (q["category"].as_str(), q["favorite"].as_bool()),
            (Some("cab"), Some(true))
        );
        assert_eq!(q["metadata"]["toneId"], "7");
        assert_eq!(q["metadata"]["sourceFileName"], "Hot One.wav");
        assert_eq!(q["tags"][0], "live");
    }

    #[test]
    fn only_what_can_be_found_again_is_a_tone() {
        assert!(tone_of(&LibRow::default()).is_none());
        let row = LibRow {
            metadata: vec![("toneId".to_string(), "12".to_string())].into(),
            ..Default::default()
        };
        assert_eq!(tone_of(&row).unwrap().id, "12");
    }
}

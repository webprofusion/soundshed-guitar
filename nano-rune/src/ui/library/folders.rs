//! Folders the user adds to look for models and IRs in, and files brought into the library.

use serde_json::json;

use super::chrome::{Menu, anchor_of};
use super::model::Source;
use super::{Surface, restart, root_label, roots, set_source};
use crate::app_state::{AppState, ConfirmAction};
use crate::i18n::{tr, tr_args};
use crate::model_ext::FolderRoot;

/// The list that asked for a folder, and the folders there were then.
pub type FolderWait = Option<(Surface, Vec<String>)>;

/// "+ Add folder": the engine's folder dialog, whose folder is then shown.
pub fn add(s: &mut AppState, on: Surface) {
    s.lib_ui.folder_wait = Some((on, roots(s).into_iter().map(|r| r.path).collect()));
    s.proto.send("browseResourceFolder", json!({}));
}

/// Shows the folder just added, once the engine has said which it is.
pub fn watch(s: &mut AppState) {
    let Some((on, before)) = &s.lib_ui.folder_wait else {
        return;
    };
    let on = *on;
    let Some(added) = roots(s).into_iter().find(|r| !before.contains(&r.path)) else {
        return;
    };
    s.lib_ui.folder_wait = None;
    set_source(s, on, Source::Root(added.id));
    s.client.set_toast(format!(
        "{}. {}",
        tr("library.folderAdded"),
        tr("library.itsFilesAreListedWhere")
    ));
}

/// "Import files…": one model or IR into the library, without loading it.
pub fn import_files(s: &mut AppState) {
    s.proto.send("browseModel", json!({ "importOnly": true }));
}

/// Whether files dropped now join the library: a list of its entries is up, not one of a folder.
pub fn takes_files(s: &AppState) -> bool {
    super::query::shown(s) == Some(Surface::Page)
        && !matches!(super::list(s, Surface::Page).source, Source::Folders | Source::Root(_))
}

/// The ⋯ menu of a folder in the rail.
pub fn open_menu(s: &mut AppState, on: Surface, root: &FolderRoot, at: Option<[f32; 4]>) {
    let key = format!("{}/root-menu/{}", on.prefix(), root.id);
    let mut m = Menu::default();

    if s.client.ext.local_index.maintained_elsewhere {
        m.note(tr("library.foldersAreScannedByThe"));
    } else if s.client.ext.local_index.running {
        m.note(tr("common.scanning"));
    } else {
        m.item(tr("common.rescan"), |s| s.proto.reindex_local_folders());
    }

    let path = root.path.clone();
    m.item(tr("library.showInFileManager"), move |s| {
        super::actions::reveal(s, &path);
    });
    let (path, label) = (root.path.clone(), root_label(root));
    m.item(tr("library.removeFromList"), move |s| {
        s.ask_confirm(
            tr("library.removeFromList2"),
            tr_args("library.removeFromTheListIts", &[("label", &label)]).replace("//", "\n\n"),
            tr("common.remove"),
            ConfirmAction::RemoveLibraryFolder(path.clone()),
        );
    });
    let anchor = at.unwrap_or_else(|| anchor_of(s, &key));
    m.open(s, &key, anchor);
}

/// Forgets a folder with every place inside it; its files stay. A list of it goes to all the folders.
pub fn removed(s: &mut AppState, root_ids: &[String]) {
    for id in root_ids {
        super::places::forget_root(s, id);
    }

    for on in [Surface::Page, Surface::Picker] {
        if matches!(&super::list(s, on).source, Source::Root(id) if root_ids.contains(id)) {
            set_source(s, on, Source::Folders);
        } else {
            restart(s, on);
        }
    }
}

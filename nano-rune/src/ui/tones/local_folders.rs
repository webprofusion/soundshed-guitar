//! The player's preset folders: finding them, and what is in them.

use super::*;

pub(crate) fn find_folder_recursive<'a>(
    folders: &'a [crate::model_ext::PresetFolder],
    id: &str,
) -> Option<&'a crate::model_ext::PresetFolder> {
    for f in folders {
        if f.id == id {
            return Some(f);
        }

        if let Some(found) = find_folder_recursive(&f.children, id) {
            return Some(found);
        }
    }

    None
}

fn collect_folder_preset_ids<'a>(f: &'a crate::model_ext::PresetFolder, out: &mut std::collections::HashSet<&'a str>) {
    for pid in &f.preset_ids {
        out.insert(pid.as_str());
    }

    for ch in &f.children {
        collect_folder_preset_ids(ch, out);
    }
}

/// "Pack > Sub-folder" for the deepest folder holding `pid` (the WebView card subtitle).
pub fn folder_path_for(folders: &[crate::model_ext::PresetFolder], pid: &str) -> Option<String> {
    for f in folders {
        if let Some(child) = folder_path_for(&f.children, pid) {
            return Some(format!("{} > {child}", f.name));
        }

        if f.preset_ids.iter().any(|p| p == pid) {
            return Some(f.name.clone());
        }
    }

    None
}

/// The library's presets inside a folder and its sub-folders, by name.
fn presets_in_folder(s: &AppState, folder_id: &str) -> Vec<String> {
    let mut ids = std::collections::HashSet::new();

    if let Some(folder) = find_folder_recursive(&s.client.ext.preset_folders, folder_id) {
        collect_folder_preset_ids(folder, &mut ids);
    }

    let mut presets: Vec<_> = s
        .client
        .preset_list
        .iter()
        .filter(|p| ids.contains(p.id.as_str()))
        .collect();
    presets.sort_by(|a, b| compare_names(&a.name, &b.name));
    presets.into_iter().map(|p| p.id.clone()).collect()
}

impl AppState {
    /// "Create Pack…" on a preset folder: a pack of its presets, for Tone Sharing.
    pub fn create_pack_from_folder(&mut self, folder_id: &str) {
        let folder = find_folder_recursive(&self.client.ext.preset_folders, folder_id);
        let Some(name) = folder.map(|f| f.name.clone()) else {
            return;
        };
        let presets = presets_in_folder(self, folder_id);
        self.close_all_popovers();
        self.open_folder_pack(&name, &presets);
    }
}

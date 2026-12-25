//! The folders the save dialog offers, and the one it starts on (`presets/saveFolders.ts`). The
//! same in all three UIs (`core/ui/data/logic-cases.json`, saveFolders).

use crate::model_ext::PresetFolder;
use crate::name_order::compare_names;

/// A factory pack's own folder. An update of the pack rebuilds it, so the player's presets do not
/// belong there.
fn is_factory_folder(id: &str) -> bool {
    id.starts_with("factory-archive::") || id.starts_with("factory-archive-folder::")
}

#[derive(Debug, Default)]
pub struct SaveFolderChoices {
    /// (id, name, how far it steps in under another that is listed), top to bottom.
    pub folders: Vec<(String, String, usize)>,
    /// Empty for no folder.
    pub selected: String,
}

impl SaveFolderChoices {
    fn walk(&mut self, folders: &[PresetFolder], preset: Option<&str>, depth: usize) {
        let mut sorted: Vec<&PresetFolder> = folders.iter().collect();
        sorted.sort_by(|a, b| compare_names(&a.name, &b.name));

        for f in sorted {
            let holds = preset.is_some_and(|id| f.preset_ids.iter().any(|p| p == id));
            let listed = holds || !is_factory_folder(&f.id);

            if holds {
                self.selected.clone_from(&f.id);
            }

            if listed {
                self.folders.push((f.id.clone(), f.name.clone(), depth));
            }

            self.walk(&f.children, preset, depth + usize::from(listed));
        }
    }
}

/// The player's folders, never a factory pack's, unless the preset being changed is already in
/// one. It starts on that preset's folder. A new copy (`preset` is None), or a preset in no
/// folder, starts on the folder last saved to while that is still there, else on none.
pub fn save_folder_choices(tree: &[PresetFolder], preset: Option<&str>, last: &str) -> SaveFolderChoices {
    let mut choices = SaveFolderChoices::default();
    choices.walk(tree, preset, 0);

    if choices.selected.is_empty() && !is_factory_folder(last) && choices.folders.iter().any(|(id, ..)| id == last) {
        choices.selected = last.to_string();
    }

    choices
}

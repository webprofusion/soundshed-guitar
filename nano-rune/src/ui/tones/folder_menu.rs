//! The right-click menu of a preset folder.

use super::*;

/// The library's presets inside a folder and its sub-folders, by name.
fn presets_in_folder(s: &AppState, folder_id: &str) -> Vec<String> {
    let mut ids = std::collections::HashSet::new();

    if let Some(folder) = local_folders::find_folder_recursive(&s.client.ext.preset_folders, folder_id) {
        local_folders::collect_folder_preset_ids(folder, &mut ids);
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
    /// Opens a folder's menu at the pointer. All Presets, Favourites and Recents have none.
    pub fn open_folder_menu(&mut self, folder_id: &str, x: f32, y: f32) {
        let known = local_folders::find_folder_recursive(&self.client.ext.preset_folders, folder_id).is_some();
        self.sharing.folder_menu =
            (known && self.client.ext.feature_enabled("toneSharing")).then(|| (folder_id.to_string(), x, y));
    }

    /// "Create Pack…" on a preset folder: a pack of its presets, for Tone Sharing.
    pub fn create_pack_from_folder(&mut self, folder_id: &str) {
        let folder = local_folders::find_folder_recursive(&self.client.ext.preset_folders, folder_id);
        let Some(name) = folder.map(|f| f.name.clone()) else {
            return;
        };
        let presets = presets_in_folder(self, folder_id);
        self.close_all_popovers();
        self.open_folder_pack(&name, &presets);
    }
}

pub fn build_folder_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some((folder_id, x, y)) = &s.sharing.folder_menu else {
        return el();
    };
    let Some(folder) = local_folders::find_folder_recursive(&s.client.ext.preset_folders, folder_id) else {
        return el();
    };
    let count = presets_in_folder(s, folder_id).len();
    let id = folder_id.clone();
    let ink = if count == 0 {
        theme.modal_text_muted()
    } else {
        theme.modal_text()
    };
    let mut item = row()
        .key("folder-menu/pack")
        .role("menuitem")
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(12.0)
        .center_y()
        .radius(5.0)
        .child(
            text(tr("common.createPack3"))
                .font(theme.ui_font(12.0, 500.0))
                .color(ink),
        )
        .child(spacer())
        .child(
            text(tr_args("mixer.presets", &[("count", &count)]))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted()),
        );

    if count > 0 {
        item = item
            .focusable(true)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.create_pack_from_folder(&id));
    }

    let width = s.fit_w(240.0);
    let menu = col()
        .key("folder-menu")
        .role("menu")
        .label(tr_args("library.folder3", &[("name", &folder.name)]))
        .w(width)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(6.0, 18.0, argb(0x80000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(folder.name.as_str())
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.modal_text_muted())
                .px(10.0)
                .py(4.0)
                .truncate(),
        )
        .child(item);
    let left = x.clamp(8.0, (s.viewport[0] - width - 8.0).max(8.0));
    let top = y.clamp(8.0, (s.viewport[1] - 80.0).max(8.0));
    el().key("folder-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.sharing.folder_menu = None)
        .child(menu.absolute(left, top))
}

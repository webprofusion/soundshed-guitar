use super::*;
use crate::ui::scroll_bar::ScrollBar;

pub(super) const WIDTH: f32 = 240.0;

/// The open "⋯" or right-click menu, over whichever list it came from.
pub(crate) fn build_menu_overlay(s: &AppState, theme: &Theme) -> Option<El> {
    let (menu, x, y) = s.preset_chooser_menu.as_ref()?;
    let preset = |id: &str| s.client.find_preset_summary(id);

    let (title, rows) = match menu {
        ChooserMenuFor::Preset(id) => (preset(id)?.name.clone(), preset_items(s, theme, id, *x, *y)),
        ChooserMenuFor::MovePreset(id) => (
            tr_args("library.moveTo", &[("name", &preset(id)?.name)]),
            move_items(s, theme, id),
        ),
        ChooserMenuFor::Folder(id) => {
            let folder = crate::ui::tones::find_folder_recursive(&s.client.ext.preset_folders, id)?;
            (folder.name.clone(), folder_items(s, theme, folder))
        }
    };

    let w = s.fit_w(WIDTH);
    let h = (rows.len() as f32 * (item_height(s) + 1.0) + 40.0)
        .min(s.dialog_room())
        .min(360.0);
    let at_x = x.min(s.right_edge() - w - 8.0).max(8.0);
    let at_y = y.min(s.bottom_edge() - h - 8.0).max(8.0);
    let card = col()
        .key("preset-menu")
        .role("menu")
        .label(title.clone())
        .w(w)
        .max_h(h)
        .scroll_with_bar(theme)
        .padding(6.0)
        .gap(1.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(title)
                .font(theme.ui_font(11.0, 700.0))
                .color(theme.modal_text_muted())
                .truncate()
                .w_full()
                .px(8.0)
                .py(4.0),
        )
        .children(rows);
    Some(
        el().key("preset-menu/backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_press(|s: &mut AppState| s.preset_chooser_menu = None)
            .child(card.absolute(at_x, at_y)),
    )
}

fn item_height(s: &AppState) -> f32 {
    if s.client.ext.touch_controls() { 40.0 } else { 27.0 }
}

pub(crate) fn menu_row(theme: &Theme, key: String, label: &str, hint: String, depth: usize, off: bool) -> El {
    let ink = if off {
        theme.modal_text_muted()
    } else {
        theme.modal_text()
    };
    row()
        .key(key)
        .role("menuitem")
        .focusable(!off)
        .w_full()
        .h(27.0)
        .pl(8.0 + depth as f32 * 12.0)
        .pr(8.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .hover_fill(set_alpha(theme.modal_text(), if off { 0.0 } else { 0.08 }))
        .child(
            text(label)
                .font(theme.ui_font(11.5, 500.0))
                .color(ink)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            text(hint)
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.modal_text_muted()),
        )
}

/// One that does something and closes the menu.
fn item(s: &AppState, theme: &Theme, key: &str, label: &str, act: impl Fn(&mut AppState) + 'static) -> El {
    menu_row(theme, format!("preset-menu/{key}"), label, String::new(), 0, false)
        .h(item_height(s))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.preset_chooser_menu = None;
            act(s);
        })
}

fn preset_items(s: &AppState, theme: &Theme, preset_id: &str, x: f32, y: f32) -> Vec<El> {
    let id = || preset_id.to_string();
    let rigs = &s.client.ext.mixer.active_preset_ids;
    let playing = rigs.iter().any(|active| active == preset_id);
    // The only one playing has no other to be mixed with, nor anything to be taken out of.
    let alone = playing && rigs.len() == 1;
    let mut items = vec![
        item(s, theme, "details", tr("common.details"), {
            let id = id();
            move |s| {
                s.preset_chooser_open = false;
                s.open_preset_details(&id);
            }
        }),
        item(s, theme, "move", tr("presets.moveToFolder"), {
            let id = id();
            move |s| s.preset_chooser_menu = Some((ChooserMenuFor::MovePreset(id.clone()), x, y))
        }),
    ];

    if s.client.ext.feature_enabled("multiRig") && !alone {
        let label = if playing {
            tr("presets.removeFromMultiRig")
        } else {
            tr("presets.addToMultiRig")
        };
        let id = id();
        items.push(item(s, theme, "rig", label, move |s| {
            if playing {
                s.request_rig_removal(&id);
            } else {
                s.proto.add_active_preset_to_mixer(&id);
            }
        }));
    }

    items
}

/// "No folder" and every folder, the preset's own one off.
fn move_items(s: &AppState, theme: &Theme, preset_id: &str) -> Vec<El> {
    fn add(folders: &[PresetFolder], depth: usize, out: &mut Vec<(String, String, usize)>) {
        let mut sorted: Vec<&PresetFolder> = folders.iter().collect();
        sorted.sort_by(|a, b| compare_names(&a.name, &b.name));

        for f in sorted {
            out.push((f.id.clone(), f.name.clone(), depth));
            add(&f.children, depth + 1, out);
        }
    }

    let folders = &s.client.ext.preset_folders;
    let current = crate::ui::control_bar::find_folder_for_preset(folders, preset_id);
    let mut targets = vec![(String::new(), tr("common.noFolder").to_string(), 0)];
    add(folders, 0, &mut targets);
    let mut rows: Vec<El> = targets
        .into_iter()
        .map(|(id, name, depth)| {
            let here = id == current;
            let r =
                menu_row(theme, format!("preset-menu/to/{id}"), &name, String::new(), depth, here).h(item_height(s));

            if here {
                return r;
            }

            let preset_id = preset_id.to_string();
            r.cursor(Cursor::Pointer).on_press(move |s: &mut AppState| {
                s.preset_chooser_menu = None;
                s.file_preset_in_folder(&preset_id, &id);
            })
        })
        .collect();

    if folders.is_empty() {
        rows.push(
            text(tr("library.noFoldersYet"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .wrap()
                .w_full()
                .px(8.0)
                .py(4.0),
        );
    }

    rows
}

fn folder_items(s: &AppState, theme: &Theme, folder: &PresetFolder) -> Vec<El> {
    let id = || folder.id.clone();
    let name = || folder.name.clone();
    let mut items = vec![
        item(s, theme, "new-folder", tr("presets.newFolderInside"), {
            let id = id();
            move |s| s.ask_new_preset_folder(&id)
        }),
        item(s, theme, "rename-folder", tr("common.renameFolder"), {
            let (id, name) = (id(), name());
            move |s| s.ask_rename_preset_folder(&id, &name)
        }),
    ];

    if s.client.ext.feature_enabled("onlineTones") {
        items.push(pack_item(s, theme, folder));
    }

    let (id, name) = (id(), name());
    items.push(item(s, theme, "delete-folder", tr("common.deleteFolder"), move |s| {
        s.ask_delete_preset_folder(&id, &name);
    }));
    items
}

fn pack_item(s: &AppState, theme: &Theme, folder: &PresetFolder) -> El {
    let mut ids = std::collections::HashSet::new();
    folder.collect_all_preset_ids(&mut ids);
    let count = s.client.preset_list.iter().filter(|p| ids.contains(&p.id)).count();
    let hint = tr_args("mixer.presets", &[("count", &count)]);
    let r = menu_row(
        theme,
        "preset-menu/pack".into(),
        tr("common.createPack3"),
        hint,
        0,
        count == 0,
    )
    .h(item_height(s));

    if count == 0 {
        return r;
    }

    let id = folder.id.clone();
    r.cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| s.create_pack_from_folder(&id))
}

//! Moving presets and folders in the preset chooser: by dragging them, or from the right-click
//! menus (`folderContextMenu.ts`, `drag.ts`, `folderDrag.ts`).

use super::*;
use crate::app_state::{ChooserMenuFor, PresetDrag, PresetFolderDrag};
use crate::model::PresetSummary;
use crate::model_ext::PresetFolder;

/// A preset's row: dragged to a folder or a setlist pad, and right-clicked for "Move to".
pub(super) fn with_preset_moves(row_el: El, preset: &PresetSummary) -> El {
    let drag = PresetDrag {
        preset_id: preset.id.clone(),
        name: preset.name.clone(),
    };
    let menu = ChooserMenuFor::Preset(preset.id.clone());
    row_el
        .drag_payload(drag.clone())
        .drag_preview_label(drag.name.clone())
        .on_payload_drag_start(move |s: &mut AppState, _p, _tx| s.dragging_preset = Some(drag.clone()))
        .on_payload_drag_end(|s: &mut AppState, _o, _tx| s.dragging_preset = None)
        .on_secondary_press(move |s: &mut AppState, p, _tx| {
            s.preset_chooser_menu = Some((menu.clone(), p.x, p.y));
        })
}

/// A folder's row takes presets, and other folders to nest. Real folders are dragged themselves
/// and have a menu; Recents and Favourites hold what they hold.
pub(super) fn with_folder_moves(s: &AppState, theme: &Theme, row_el: El, id: &str, name: &str) -> El {
    let real = is_real_folder(id);

    if !real && !id.is_empty() {
        return row_el;
    }

    let hover_key = format!("pc/fld/{id}");
    let over = s.drag_hover_target.as_deref() == Some(hover_key.as_str());
    let to_id = id.to_string();
    let row_el = row_el
        .accepts_payload(|_s: &AppState, payload| payload.is::<PresetDrag>() || payload.is::<PresetFolderDrag>())
        .on_payload_hover(move |s: &mut AppState, inside, _tx| {
            if !inside.left() {
                s.drag_hover_target = Some(hover_key.clone());
            } else if s.drag_hover_target.as_ref() == Some(&hover_key) {
                s.drag_hover_target = None;
            }
        })
        .on_payload_drop_as::<AppState, PresetDrag>({
            let to_id = to_id.clone();
            move |s, drag, _pt, _tx| {
                s.drag_hover_target = None;
                s.dragging_preset = None;
                s.file_preset_in_folder(&drag.preset_id, &to_id);
            }
        })
        .on_payload_drop_as::<AppState, PresetFolderDrag>(move |s, drag, _pt, _tx| {
            s.drag_hover_target = None;
            s.nest_preset_folder(&drag.folder_id, &to_id);
        });
    let row_el = if over {
        row_el.border(1.0, theme.accent())
    } else {
        row_el
    };

    if !real {
        return row_el;
    }

    let menu = ChooserMenuFor::Folder(id.to_string());
    row_el
        .drag_payload(PresetFolderDrag {
            folder_id: id.to_string(),
        })
        .drag_preview_label(name.to_string())
        .on_secondary_press(move |s: &mut AppState, p, _tx| {
            s.preset_chooser_menu = Some((menu.clone(), p.x, p.y));
        })
}

/// The open right-click menu, over the chooser.
pub(super) fn build(s: &AppState, theme: &Theme) -> Option<El> {
    let (menu, x, y) = s.preset_chooser_menu.as_ref()?;

    let (title, rows) = match menu {
        ChooserMenuFor::Preset(id) => {
            let preset = s.client.find_preset_summary(id)?;
            (
                tr_args("library.moveTo", &[("name", &preset.name)]),
                move_rows(s, theme, id),
            )
        }
        ChooserMenuFor::Folder(id) => {
            let folder = crate::ui::tones::find_folder_recursive(&s.client.ext.preset_folders, id)?;
            (folder.name.clone(), vec![pack_row(s, theme, folder)])
        }
    };

    let count = rows.len() as f32;
    let w = s.fit_w(240.0);
    let h = (count * 28.0 + 40.0).min(s.dialog_room()).min(360.0);
    let at_x = x.min(s.viewport[0] - w - 8.0).max(8.0);
    let at_y = y.min(s.viewport[1] - h - 8.0).max(8.0);
    let card = col()
        .key("pc/menu")
        .role("menu")
        .w(w)
        .max_h(h)
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(1.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(title)
                .font(theme.ui_font(10.5, 700.0))
                .color(theme.modal_text_muted())
                .truncate()
                .w_full()
                .px(8.0)
                .py(4.0),
        )
        .children(rows);
    Some(
        el().key("pc/menu-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_press(|s: &mut AppState| s.preset_chooser_menu = None)
            .child(card.absolute(at_x, at_y)),
    )
}

pub(super) fn menu_row(theme: &Theme, key: String, label: &str, hint: String, depth: usize, off: bool) -> El {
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
                .font(theme.ui_font(10.0, 500.0))
                .color(theme.modal_text_muted()),
        )
}

/// "No folder" and every folder, the preset's own one off.
fn move_rows(s: &AppState, theme: &Theme, preset_id: &str) -> Vec<El> {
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
            let r = menu_row(theme, format!("pc/move/{id}"), &name, String::new(), depth, here);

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
            text(tr("library.noFoldersYetMakeOne"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted())
                .wrap()
                .w_full()
                .px(8.0)
                .py(4.0),
        );
    }

    rows
}

fn pack_row(s: &AppState, theme: &Theme, folder: &PresetFolder) -> El {
    let mut ids = std::collections::HashSet::new();
    folder.collect_all_preset_ids(&mut ids);
    let count = s.client.preset_list.iter().filter(|p| ids.contains(&p.id)).count();
    let hint = tr_args("mixer.presets", &[("count", &count)]);
    let r = menu_row(
        theme,
        "pc/create-pack".into(),
        tr("common.createPack3"),
        hint,
        0,
        count == 0,
    );

    if count == 0 {
        return r;
    }

    let id = folder.id.clone();
    r.cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| s.create_pack_from_folder(&id))
}

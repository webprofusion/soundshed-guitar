use super::*;
use std::collections::{HashMap, HashSet};

/// The folders beside the list: Recents, Favourites, All Presets and the player's own, each with a
/// count and, on a real one, a "⋯" for what can be done to it. New folder is at the foot.
/// `shown` holds the presets the source filter leaves. Also says how tall it all is.
pub(super) fn folder_tree(s: &AppState, theme: &Theme, on: Place, shown: &HashSet<&str>) -> (El, f32) {
    let height = row_height(s) - 4.0;
    let count = |ids: &mut dyn Iterator<Item = &String>| ids.filter(|id| shown.contains(id.as_str())).count();
    let recents = count(&mut s.client.ext.preset_recents.iter());
    let favourites = count(&mut s.client.favorite_preset_ids.iter());
    let folder = |id: &str, name: &str, count, depth| folder_row(s, theme, on, id, name, count, depth, height);
    let mut tree = col()
        .w_full()
        .gap(2.0)
        .child(folder("__recents__", tr("common.recents"), recents, 0))
        .child(folder("__favorites__", tr("common.favourites"), favourites, 0))
        .child(folder("", tr("common.allPresets"), shown.len(), 0));
    let mut rows = 4;
    let mut counts = HashMap::new();
    count_presets(&s.client.ext.preset_folders, shown, &mut counts);
    let mut open: Vec<(&PresetFolder, usize)> = sorted(&s.client.ext.preset_folders, 0);

    while let Some((f, depth)) = open.pop() {
        tree = tree.child(folder(
            &f.id,
            &f.name,
            counts.get(f.id.as_str()).copied().unwrap_or(0),
            depth,
        ));
        rows += 1;
        open.extend(sorted(&f.children, depth + 1));
    }

    let new_folder = row()
        .key(format!("{}/new-folder", on.key))
        .role("button")
        .focusable(true)
        .w_full()
        .h(height)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(5.0)
        .hover_fill(set_alpha(on.ink, 0.07))
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.lib_ui.popover = None;
            s.ask_new_preset_folder("");
        })
        .child(icon_el(&s.assets, "ui-plus", 10.0, on.soft))
        .child(
            text(tr("presets.newFolder"))
                .font(theme.ui_font(11.5, 500.0))
                .color(on.soft)
                .truncate(),
        );
    (tree.child(new_folder), rows as f32 * (height + 2.0))
}

/// What the folder on show is called.
pub(crate) fn folder_name(s: &AppState) -> String {
    match s.preset_chooser_folder.as_str() {
        "__recents__" => tr("common.recents").to_string(),
        "__favorites__" => tr("common.favourites").to_string(),
        id => crate::ui::tones::find_folder_recursive(&s.client.ext.preset_folders, id)
            .map_or_else(|| tr("common.allPresets").to_string(), |f| f.name.clone()),
    }
}

/// The folders by name, the last first, so that they come off the end in order.
fn sorted(folders: &[PresetFolder], depth: usize) -> Vec<(&PresetFolder, usize)> {
    let mut list: Vec<_> = folders.iter().map(|f| (f, depth)).collect();
    list.sort_by(|(a, _), (b, _)| compare_names(&b.name, &a.name).then_with(|| b.id.cmp(&a.id)));
    list
}

/// How many of the presets shown each folder holds, those of the folders in it included.
fn count_presets<'a>(
    folders: &'a [PresetFolder],
    shown: &HashSet<&str>,
    counts: &mut HashMap<&'a str, usize>,
) -> HashSet<&'a str> {
    let mut all = HashSet::new();

    for f in folders {
        let mut held = count_presets(&f.children, shown, counts);
        held.extend(f.preset_ids.iter().map(String::as_str).filter(|id| shown.contains(id)));
        counts.insert(f.id.as_str(), held.len());
        all.extend(held);
    }

    all
}

#[allow(clippy::too_many_arguments)]
fn folder_row(
    s: &AppState,
    theme: &Theme,
    on: Place,
    id: &str,
    name: &str,
    count: usize,
    depth: usize,
    height: f32,
) -> El {
    let active = s.preset_chooser_folder == id;
    let opened = id.to_string();
    let line = row()
        .key(format!("{}/fld/{id}", on.key))
        .role("button")
        .focusable(true)
        .w_full()
        .h(height)
        .pl(8.0 + depth as f32 * 12.0)
        .pr(if is_real_folder(id) { 2.0 } else { 8.0 })
        .gap(4.0)
        .center_y()
        .radius(5.0)
        .fill(if active {
            theme.accent_tint()
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if active {
                set_alpha(theme.accent(), 0.45)
            } else {
                Color::TRANSPARENT
            },
        )
        .hover_fill(set_alpha(on.ink, 0.07))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.lib_ui.popover = None;
            s.open_chooser_folder(&opened);
        })
        .child(
            text(name)
                .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                .color(if active { theme.accent() } else { on.ink })
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(text(count.to_string()).font(theme.ui_font(11.0, 500.0)).color(on.muted))
        .children(is_real_folder(id).then(|| {
            more_button(
                s,
                on,
                &format!("fld/{id}"),
                tr_args("library.actionsForTheFolder", &[("label", &name)]),
                ChooserMenuFor::Folder(id.to_string()),
                height - 4.0,
            )
        }));
    with_moves(s, theme, on, line, id, name)
}

/// A folder's row takes presets, and other folders to nest. Real folders are dragged themselves
/// and have a menu; Recents and Favourites hold what they hold.
fn with_moves(s: &AppState, theme: &Theme, on: Place, line: El, id: &str, name: &str) -> El {
    let real = is_real_folder(id);

    if !real && !id.is_empty() {
        return line;
    }

    let hover_key = format!("{}/fld/{id}", on.key);
    let over = s.drag_hover_target.as_deref() == Some(hover_key.as_str());
    let to_id = id.to_string();
    let line = line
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
    let line = if over { line.border(1.0, theme.accent()) } else { line };

    if !real {
        return line;
    }

    let menu = ChooserMenuFor::Folder(id.to_string());
    line.drag_payload(PresetFolderDrag {
        folder_id: id.to_string(),
    })
    .drag_preview_label(name.to_string())
    .on_secondary_press(move |s: &mut AppState, p, _tx| {
        // It is drawn under a phone's panel of folders.
        s.lib_ui.popover = None;
        s.preset_chooser_menu = Some((menu.clone(), p.x, p.y));
    })
}

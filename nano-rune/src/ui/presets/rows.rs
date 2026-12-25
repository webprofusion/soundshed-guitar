use super::*;
use std::rc::Rc;

/// Under this the row has no room for tags beside the name and folder.
const TAGS_FROM: f32 = 420.0;

/// The list, `width` wide: name, folder, tags, heart and "⋯" on one line each. Only the rows in
/// view are built.
pub(crate) fn preset_rows(s: &AppState, theme: &Theme, on: Place, presets: &[&PresetSummary], width: f32) -> El {
    let theme = *theme;
    let height = row_height(s);
    let folders = s.preset_folder_paths();
    let shown: Rc<[(usize, String)]> = presets
        .iter()
        .filter_map(|p| {
            let at = s.client.preset_list.iter().position(|q| std::ptr::eq(q, *p))?;
            Some((at, folders.get(p.id.as_str()).cloned().unwrap_or_default()))
        })
        .collect();
    let keys = shown.clone();
    col()
        .key(format!("{}/rows", on.key))
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            shown.len(),
            height,
            // The list names its rows itself, so this is the row's own key.
            move |s: &AppState, i| {
                let preset = keys.get(i).and_then(|(at, _)| s.client.preset_list.get(*at));
                format!("{}/row/{}", on.key, preset.map_or("", |p| p.id.as_str())).into()
            },
            move |s: &AppState, i| match shown
                .get(i)
                .and_then(|(at, folder)| Some((s.client.preset_list.get(*at)?, folder)))
            {
                Some((preset, folder)) => preset_row(s, &theme, on, preset, folder, height, width >= TAGS_FROM),
                None => el(),
            },
        )
}

/// How far down the list the row at `at` starts, less a few rows to see what is round it.
pub(crate) fn reveal(s: &AppState, at: usize) -> f32 {
    at.saturating_sub(3) as f32 * row_height(s)
}

fn preset_row(s: &AppState, theme: &Theme, on: Place, p: &PresetSummary, folder: &str, height: f32, tags: bool) -> El {
    let active = p.id == s.client.active_preset_id;
    let loading = !active && p.id == s.client.loading_preset_id;
    let marked = active || loading;
    let id = p.id.clone();
    let name = p.name.trim();
    let name = if name.is_empty() {
        tr("common.untitledPreset2")
    } else {
        name
    };
    // Its own folder, as a path is mostly cut short here.
    let own_folder = folder.rsplit(" > ").next().unwrap_or_default();
    let button = height - 6.0;

    let line = row()
        .key(format!("{}/row/{}", on.key, p.id))
        .role("button")
        .label(name.to_string())
        .focusable(true)
        .w_full()
        .h(height)
        .pl(10.0)
        .pr(4.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(if marked {
            theme.accent_tint()
        } else {
            Color::TRANSPARENT
        })
        .border(1.0, if marked { theme.accent() } else { Color::TRANSPARENT })
        .hover_fill(set_alpha(on.ink, 0.07))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.request_preset_action(PendingPresetAction::LoadPreset(id.clone()));
        })
        .child(
            text(name)
                .font(theme.ui_font(12.5, 600.0))
                .color(if active { theme.accent() } else { on.ink })
                .truncate()
                .w(0.0)
                .grow(3.0)
                .min_w(0.0),
        )
        .child(
            text(if loading { tr("common.loading") } else { own_folder })
                .font(theme.ui_font(11.0, 400.0))
                .color(if loading { theme.accent() } else { on.muted })
                .truncate()
                .w(0.0)
                .grow(2.0)
                .min_w(0.0),
        )
        .children(tags.then(|| tag_line(theme, on, p)))
        .child(
            row()
                .center_y()
                .child(heart(s, theme, on, p, button))
                .child(more_button(
                    s,
                    on,
                    &p.id,
                    tr_args("library.moreActionsFor", &[("name", &name)]),
                    ChooserMenuFor::Preset(p.id.clone()),
                    button,
                )),
        );
    let line = if p.description.trim().is_empty() {
        line
    } else {
        line.help(p.description.trim().to_string())
    };
    with_moves(line, p)
}

fn tag_line(theme: &Theme, on: Place, p: &PresetSummary) -> El {
    let chips = p.tags.iter().filter(|t| !t.trim().is_empty()).take(3).map(|tag| {
        text(tag.as_str())
            .font(theme.ui_font(11.0, 500.0))
            .color(on.soft)
            .truncate()
            .px(6.0)
            .py(1.5)
            .radius(4.0)
            .fill(set_alpha(on.ink, 0.08))
    });
    row()
        .w(0.0)
        .grow(2.0)
        .min_w(0.0)
        .gap(4.0)
        .center_y()
        .clip_rounded(0.0)
        .children(chips)
}

fn heart(s: &AppState, theme: &Theme, on: Place, p: &PresetSummary, size: f32) -> El {
    let favourite = s.client.favorite_preset_ids.contains(&p.id);
    let id = p.id.clone();
    let label = if favourite {
        tr("common.removeFromFavourites")
    } else {
        tr("common.addToFavourites")
    };
    el().key(format!("{}/heart/{}", on.key, p.id))
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(size, size)
        .center()
        .radius(5.0)
        .hover_fill(set_alpha(on.ink, 0.12))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.proto.set_preset_favorite(&mut s.client, &id, !favourite);
        })
        .child(icon_el(
            &s.assets,
            if favourite { "ui-heart-filled" } else { "ui-heart" },
            13.0,
            if favourite { theme.preset_favorite() } else { on.soft },
        ))
}

/// Dragged to a folder or a setlist pad, and right-clicked for its menu.
fn with_moves(line: El, preset: &PresetSummary) -> El {
    let drag = PresetDrag {
        preset_id: preset.id.clone(),
        name: preset.name.clone(),
    };
    let menu = ChooserMenuFor::Preset(preset.id.clone());
    line.drag_payload(drag.clone())
        .drag_preview_label(drag.name.clone())
        .on_payload_drag_start(move |s: &mut AppState, _p, _tx| s.dragging_preset = Some(drag.clone()))
        .on_payload_drag_end(|s: &mut AppState, _o, _tx| s.dragging_preset = None)
        .on_secondary_press(move |s: &mut AppState, p, _tx| {
            s.preset_chooser_menu = Some((menu.clone(), p.x, p.y));
        })
}

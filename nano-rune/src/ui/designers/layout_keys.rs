//! The layout designer's keyboard commands (`layoutDesigner.ts` `handleKeyDown`).

use super::layout_serialization::*;
use super::*;
use crate::app_state::LayoutPick;
use rune::{Key, KeyEvent};

/// Runs a key's command and says whether the key was the designer's.
pub fn layout_designer_key(s: &mut AppState, ev: &KeyEvent, chord: Option<char>, typing: bool) -> bool {
    if s.confirm_modal.is_some() {
        return false;
    }

    if ev.key == Key::Escape {
        return escape(s, typing);
    }

    if typing || s.layout_designer.saving || s.layout_designer.image_pick.is_some() {
        return false;
    }

    if s.layout_designer.size_preview.is_some() {
        return true;
    }

    if let Some(c) = chord {
        match c {
            'z' => step_ld_undo(s, ev.mods.shift),
            'y' => step_ld_undo(s, true),
            'c' => copy_label(s),
            'v' => paste_label(s),
            _ => return false,
        }

        return true;
    }

    let by = if ev.mods.shift {
        grid_size(&s.layout_designer.doc)
    } else {
        1.0
    };

    match &ev.key {
        Key::Delete | Key::Backspace => remove_selected(s),
        Key::Left => nudge_selected(s, -by, 0.0),
        Key::Right => nudge_selected(s, by, 0.0),
        Key::Up => nudge_selected(s, 0.0, -by),
        Key::Down => nudge_selected(s, 0.0, by),
        Key::Text(t) => match t.to_lowercase().as_str() {
            "g" => s.layout_designer.show_grid = !s.layout_designer.show_grid,
            "p" => toggle_preview(s),
            "+" | "=" => layout_stage::step_zoom(s, true),
            "-" | "_" => layout_stage::step_zoom(s, false),
            "0" => layout_stage::set_zoom(s, 1.0),
            _ => return false,
        },
        _ => return false,
    }

    true
}

/// Closes the topmost thing: a picker, the preview, what is typed on the canvas, the selection,
/// then the designer.
fn escape(s: &mut AppState, typing: bool) -> bool {
    let ld = &mut s.layout_designer;

    if ld.image_pick.take().is_some() || ld.size_preview.take().is_some() || ld.label_edit.take().is_some() {
        return true;
    }

    if typing && !ld.fields.is_empty() {
        // Out of the field, as it was before.
        ld.fields.clear();
        return false;
    }

    if ld.selected != LayoutPick::Layout {
        select(s, LayoutPick::Layout);
    } else {
        request_close_layout_designer(s);
    }

    true
}

pub(super) fn toggle_preview(s: &mut AppState) {
    select(s, LayoutPick::Layout);
    s.layout_designer.preview = !s.layout_designer.preview;
}

fn copy_label(s: &mut AppState) {
    let ld = &mut s.layout_designer;

    if let LayoutPick::Label(i) = ld.selected {
        ld.copied_label = ld.doc["textLabels"].get(i).cloned();
    }
}

/// Pastes the copied label two grid steps from the label that is picked, or from where it was.
fn paste_label(s: &mut AppState) {
    let ld = &s.layout_designer;
    let Some(mut label) = ld.copied_label.clone() else {
        return;
    };
    let doc = &ld.doc;

    let (x, y) = match ld.selected {
        pick @ LayoutPick::Label(_) => position(doc, pick),
        _ => (
            num_at(&label, "/position/x").unwrap_or(0.0),
            num_at(&label, "/position/y").unwrap_or(0.0),
        ),
    };

    let [w, h] = canvas_size(doc);
    let by = grid_size(doc) * 2.0;
    let place = |v: f64, max: f64| snap(doc, v + by).min(max).max(0.0);
    let at = point(place(x, w - 20.0), place(y, h - 20.0));
    put(&mut label, "/position", Some(at));
    put(&mut label, "/id", Some(json!(crate::layout_rules::new_id("label"))));
    add_element(s, "textLabels", label);
}

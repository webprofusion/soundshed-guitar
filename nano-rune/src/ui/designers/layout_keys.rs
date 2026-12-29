//! The layout designer's keyboard commands.

use super::layout_image_library::image_picker_key;
use super::layout_save::save_layout;
use super::layout_viewport::{fit_view, set_zoom, step_zoom};
use super::*;
use crate::app_state::LayoutPick;
use rune::{Key, KeyEvent};

/// Runs a key's command and says whether the key was the designer's.
pub fn layout_designer_key(s: &mut AppState, ev: &KeyEvent, chord: Option<char>, typing: bool) -> bool {
    // In a text field too, and never the preset's while the designer is over it.
    if chord == Some('s') {
        if s.confirm_modal.is_none() {
            save_layout(s);
        }

        return true;
    }

    // They would open under the designer.
    if matches!(chord, Some('o' | ',')) {
        return true;
    }

    if s.confirm_modal.is_some() || s.panel_overlay_open() || typing {
        return false;
    }

    if s.layout_designer.image_pick.is_some() {
        return image_picker_key(s, &ev.key);
    }

    if s.layout_designer.size_preview.is_some() {
        return true;
    }

    // What a preview shows cannot be changed.
    let editing = !s.layout_designer.preview;

    if let Some(c) = chord {
        match c {
            'z' if editing => step_ld_undo(s, ev.mods.shift),
            'y' if editing => step_ld_undo(s, true),
            'x' if editing => cut_selected(s),
            'c' if editing => copy_selected(s),
            'v' if editing => paste(s),
            'd' if editing => duplicate_selected(s),
            'x' | 'c' | 'v' | 'd' | 'y' | 'z' => {}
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
        Key::Delete | Key::Backspace if editing => remove_selected(s),
        Key::Left if editing => nudge_selected(s, -by, 0.0),
        Key::Right if editing => nudge_selected(s, by, 0.0),
        Key::Up if editing => nudge_selected(s, 0.0, -by),
        Key::Down if editing => nudge_selected(s, 0.0, by),
        Key::Text(t) => match t.to_lowercase().as_str() {
            "]" if editing => restack_selected(s, true),
            "[" if editing => restack_selected(s, false),
            "g" => s.layout_designer.show_grid = !s.layout_designer.show_grid,
            "p" => toggle_preview(s),
            "+" | "=" => step_zoom(s, true),
            "-" | "_" => step_zoom(s, false),
            "f" => fit_view(s),
            "0" => set_zoom(s, 1.0),
            _ => return false,
        },
        _ => return false,
    }

    true
}

/// Goes back one step: an open picker, the preview at panel size, a drag or what is being typed, the
/// preview, the selection, then the designer.
pub fn layout_designer_escape(s: &mut AppState, typing: bool) -> bool {
    let ld = &mut *s.layout_designer;

    if ld.image_pick.take().is_some() || ld.add_at.take().is_some() || ld.size_preview.take().is_some() {
        return true;
    }

    if ld.drag_from.is_some() {
        end_drag(ld, true);
        return true;
    }

    if ld.label_edit.take().is_some() {
        return true;
    }

    if typing && !ld.fields.is_empty() {
        // Out of the field, as it was before.
        ld.fields.clear();
        return false;
    }

    if !ld.colour_open.is_empty() {
        ld.colour_open.clear();
        end_run(ld);
    } else if ld.preview {
        toggle_preview(s);
    } else if ld.selected != LayoutPick::Layout {
        select(s, LayoutPick::Layout);
    } else {
        request_close_layout_designer(s);
    }

    true
}

/// Turns the preview on or off. What was picked is again when it goes off.
pub(super) fn toggle_preview(s: &mut AppState) {
    commit_fields(s);
    let ld = &mut *s.layout_designer;
    ld.preview = !ld.preview;
    ld.add_at = None;
    ld.colour_open.clear();
    ld.reveal = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    fn designer() -> AppState {
        let mut s = AppState::for_tests();
        let doc = json!({
            "effectType": "fx", "layoutId": "a", "name": "A", "dimensions": { "width": 400, "height": 300 },
            "overlays": [{ "id": "o", "position": { "x": 9, "y": 9 }, "size": { "width": 30, "height": 30 } }]
        });
        open_draft(&mut s, doc, "", false);
        select(&mut s, LayoutPick::Overlay(0));
        s
    }

    fn press(s: &mut AppState, key: Key, shift: bool) -> bool {
        let mods = Mods {
            shift,
            ..Mods::default()
        };
        layout_designer_key(s, &KeyEvent { key, mods }, None, false)
    }

    #[test]
    fn arrows_move_by_one_or_by_a_grid_step_and_nothing_moves_in_a_preview() {
        let mut s = designer();
        assert!(press(&mut s, Key::Right, false) && press(&mut s, Key::Down, true));
        let at = |s: &AppState| position(&s.layout_designer.doc, LayoutPick::Overlay(0));
        assert_eq!(at(&s), [10.0, 17.0]);
        press(&mut s, Key::Text("p".into()), false);
        press(&mut s, Key::Right, false);
        press(&mut s, Key::Delete, false);
        assert_eq!(at(&s), [10.0, 17.0]);
        press(&mut s, Key::Text("p".into()), false);
        assert_eq!(s.layout_designer.selected, LayoutPick::Overlay(0));
    }

    #[test]
    fn save_works_while_typing_and_the_designer_stays_open() {
        let mut s = designer();
        let ev = KeyEvent {
            key: Key::Text("s".into()),
            mods: Mods::default(),
        };
        assert!(layout_designer_key(&mut s, &ev, Some('s'), true));
        assert!(s.layout_designer.saving && s.layout_designer.open);
        assert!(!layout_designer_key(&mut s, &ev, Some('z'), true));
    }

    #[test]
    fn escape_goes_back_one_step_at_a_time() {
        let mut s = designer();
        s.layout_designer.preview = true;
        s.layout_designer.size_preview = Some(1);
        let back = |s: &mut AppState| layout_designer_escape(s, false);
        back(&mut s);
        assert!(s.layout_designer.size_preview.is_none() && s.layout_designer.preview);
        back(&mut s);
        assert!(!s.layout_designer.preview);
        assert_eq!(s.layout_designer.selected, LayoutPick::Overlay(0));
        back(&mut s);
        assert_eq!(s.layout_designer.selected, LayoutPick::Layout);
        assert!(s.layout_designer.open);
        back(&mut s);
        assert!(!s.layout_designer.open);
    }

    #[test]
    fn what_the_preview_opens_keeps_the_designer_and_closes_first() {
        let mut s = designer();
        s.layout_designer.preview = true;
        s.composite_editor.open = true;
        // As a model selector does.
        s.close_all_popovers();
        s.resource_picker = Some(crate::model::ResourcePickerState::default());
        assert!(s.layout_designer.open && s.composite_editor.open);
        assert!(!press(&mut s, Key::Text("p".into()), false));
        s.escape(false);
        assert!(s.resource_picker.is_none() && s.layout_designer.preview);
        s.escape(false);
        assert!(s.layout_designer.open && !s.layout_designer.preview);
    }

    #[test]
    fn nothing_closes_the_designer_unasked_while_it_has_changes() {
        let mut s = designer();
        nudge_selected(&mut s, 1.0, 0.0);
        s.close_all_popovers();
        assert!(s.layout_designer.open);
        step_ld_undo(&mut s, false);
        s.close_all_popovers();
        assert!(!s.layout_designer.open);
    }
}

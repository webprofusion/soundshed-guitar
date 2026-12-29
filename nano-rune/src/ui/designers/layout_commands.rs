//! Cutting, copying and pasting in the layout designer, and the menu of what can be done with an
//! element.

use super::layout_geometry::held;
use super::*;
use crate::app_state::{DropdownItem, DropdownMenu, LayoutClip, LayoutPick, LayoutTab};
use serde_json::Value;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Cut,
    Copy,
    Paste,
    Duplicate,
    Forward,
    Backward,
    Delete,
    Add,
}

impl Command {
    /// Its words, and the key that does the same.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Cut => (tr("layouts.cut"), "Ctrl+X"),
            Self::Copy => (tr("common.copy2"), "Ctrl+C"),
            Self::Paste => (tr("layouts.paste"), "Ctrl+V"),
            Self::Duplicate => (tr("common.duplicate"), "Ctrl+D"),
            Self::Forward => (tr("layouts.bringForward"), "]"),
            Self::Backward => (tr("layouts.sendBackward"), "["),
            Self::Delete => (tr("common.delete"), "Del"),
            Self::Add => (tr("layouts.add"), ""),
        }
    }
}

/// Whether an element can be copied: a background has its layer, and the standard controls are one.
fn is_copied(pick: LayoutPick) -> bool {
    matches!(
        pick,
        LayoutPick::Control(_) | LayoutPick::Label(_) | LayoutPick::Overlay(_)
    )
}

/// What can be done with `pick`, in the order the menu has it.
fn commands(s: &AppState, pick: LayoutPick) -> Vec<Command> {
    let doc = &s.layout_designer.doc;
    let place = matches!(pick, LayoutPick::Layout | LayoutPick::Background(_));
    let all = [
        (Command::Cut, is_copied(pick)),
        (Command::Copy, is_copied(pick)),
        (Command::Paste, s.layout_designer.clip.is_some()),
        // A parameter is placed once.
        (
            Command::Duplicate,
            is_copied(pick) && !matches!(pick, LayoutPick::Control(_)),
        ),
        (Command::Add, place),
        (Command::Forward, can_restack(doc, pick, true)),
        (Command::Backward, can_restack(doc, pick, false)),
        (Command::Delete, in_list(pick).is_some()),
    ];
    all.into_iter().filter_map(|(c, fits)| fits.then_some(c)).collect()
}

/// Picks an element and opens its menu at `at`, in window points.
pub(super) fn open_element_menu(s: &mut AppState, pick: LayoutPick, at: [f32; 2]) {
    select(s, pick);
    let commands = commands(s, pick);

    if commands.is_empty() {
        return;
    }

    let items = commands
        .iter()
        .map(|c| {
            let (words, key) = c.words();
            let mut item = DropdownItem::new(words, false);
            item.subtitle = (!key.is_empty()).then(|| key.to_string());
            item
        })
        .collect();
    s.dropdown = Some(DropdownMenu {
        key: "ld/menu".to_string(),
        anchor: [at[0], at[1], 1.0, 1.0],
        items,
        highlighted: None,
        on_pick: Rc::new(move |s: &mut AppState, i: usize| match commands.get(i) {
            Some(Command::Cut) => cut_selected(s),
            Some(Command::Copy) => copy_selected(s),
            Some(Command::Paste) => paste(s),
            Some(Command::Duplicate) => duplicate_selected(s),
            Some(Command::Forward) => restack_selected(s, true),
            Some(Command::Backward) => restack_selected(s, false),
            Some(Command::Delete) => remove_selected(s),
            Some(Command::Add) => open_add_list(s, at),
            None => {}
        }),
    });
}

/// Shows the Add list: at `at` over the designer, or as the smallest window's tab.
pub(super) fn open_add_list(s: &mut AppState, at: [f32; 2]) {
    if layout_designer::is_small(s) {
        s.layout_designer.tab = LayoutTab::Add;
    } else {
        s.layout_designer.add_at = Some(at);
    }
}

pub(super) fn copy_selected(s: &mut AppState) {
    commit_fields(s);
    let ld = &mut *s.layout_designer;
    let pick = ld.selected;

    if is_copied(pick)
        && on_layout(&ld.doc, pick)
        && let Some((list, i)) = in_list(pick)
    {
        ld.clip = Some(LayoutClip {
            list,
            element: ld.doc[list][i].clone(),
            size: drawn_size(ld, &ld.doc, pick),
            in_place: false,
            effect_type: str_at(&ld.doc, "/effectType").to_string(),
        });
    }
}

pub(super) fn cut_selected(s: &mut AppState) {
    if !is_copied(s.layout_designer.selected) {
        return;
    }

    copy_selected(s);

    if let Some(clip) = &mut s.layout_designer.clip {
        clip.in_place = true;
    }

    remove_selected(s);
}

/// Pastes what was cut where it was, and what was copied two grid steps from the last one.
pub(super) fn paste(s: &mut AppState) {
    commit_fields(s);
    let Some(mut clip) = s.layout_designer.clip.clone() else {
        return;
    };
    let doc = &s.layout_designer.doc;

    if clip.list == "controls" {
        if bool_at(doc, "/useDefaultControls") == Some(true) {
            s.client.set_toast(tr("layouts.theStandardControlsStayOn").to_string());
            return;
        }

        if is_placed(doc, str_at(&clip.element, "/paramKey")) {
            s.client.set_toast(format!(
                "{}. {}",
                tr("layouts.thatControlIsAlreadyOn"),
                tr("layouts.aParameterIsPlacedOnce")
            ));
            return;
        }
    }

    put_beside(doc, &mut clip.element, clip.size, clip.in_place);

    if !clip.in_place {
        rename(clip.list, &mut clip.element);
    }

    clip.in_place = false;
    let (list, element) = (clip.list, clip.element.clone());
    s.layout_designer.clip = Some(clip);
    add_element(s, list, element);
}

/// Adds a copy beside what is picked, and leaves what was copied before to be pasted.
pub(super) fn duplicate_selected(s: &mut AppState) {
    let pick = s.layout_designer.selected;

    if matches!(pick, LayoutPick::Control(_)) {
        return;
    }

    let kept = s.layout_designer.clip.take();
    copy_selected(s);

    if s.layout_designer.clip.is_some() {
        paste(s);
    }

    s.layout_designer.clip = kept;
}

/// Moves an element two grid steps on, or only onto the canvas when it goes back `in_place`.
fn put_beside(doc: &Value, element: &mut Value, size: [f64; 2], in_place: bool) {
    let whole = canvas_size(doc);
    let by = if in_place { 0.0 } else { grid_size(doc) * 2.0 };
    let was = ["x", "y"].map(|axis| num_at(element, &format!("/position/{axis}")).unwrap_or(0.0));
    let to = [0, 1].map(|i| held(was[i] + by, 0.0, size[i], whole[i]));
    put(element, "/position", Some(point(to[0], to[1])));
}

fn rename(list: &str, element: &mut Value) {
    let kind = match list {
        "textLabels" => "label",
        "overlays" => "overlay",
        _ => return,
    };

    put(element, "/id", Some(json!(crate::layout_rules::new_id(kind))));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn designer() -> AppState {
        let mut s = AppState::for_tests();
        let doc = json!({
            "effectType": "fx", "dimensions": { "width": 400, "height": 300 },
            "controls": [{ "paramKey": "gain", "position": { "x": 40, "y": 40 }, "style": { "future": 1 } }],
            "textLabels": [{ "id": "t", "text": "Hi", "position": { "x": 100, "y": 60 } }],
            "backgrounds": [{ "layerIndex": 0 }, { "layerIndex": 1 }]
        });
        open_draft(&mut s, doc, "", false);
        s
    }

    fn place(s: &AppState, pick: LayoutPick) -> [f64; 2] {
        position(&s.layout_designer.doc, pick)
    }

    #[test]
    fn copies_land_two_steps_from_the_last_and_are_picked() {
        let mut s = designer();
        select(&mut s, LayoutPick::Label(0));
        copy_selected(&mut s);
        paste(&mut s);
        paste(&mut s);
        assert_eq!(s.layout_designer.selected, LayoutPick::Label(2));
        assert_eq!(place(&s, LayoutPick::Label(1)), [116.0, 76.0]);
        assert_eq!(place(&s, LayoutPick::Label(2)), [132.0, 92.0]);
        let ids: Vec<&str> = (0..3)
            .map(|i| str_at(&s.layout_designer.doc["textLabels"][i], "/id"))
            .collect();
        assert!(ids[0] != ids[1] && ids[1] != ids[2]);
    }

    #[test]
    fn a_control_is_placed_once_and_a_cut_goes_back_whole() {
        let mut s = designer();
        let was = s.layout_designer.doc.clone();
        select(&mut s, LayoutPick::Control(0));
        copy_selected(&mut s);
        paste(&mut s);
        duplicate_selected(&mut s);
        assert_eq!(s.layout_designer.doc, was);
        cut_selected(&mut s);
        assert_eq!(list_len(&s.layout_designer.doc, "controls"), 0);
        paste(&mut s);
        assert_eq!(s.layout_designer.doc, was);
        assert_eq!(s.layout_designer.selected, LayoutPick::Control(0));
    }

    #[test]
    fn duplicating_leaves_what_was_copied() {
        let mut s = designer();
        select(&mut s, LayoutPick::Control(0));
        copy_selected(&mut s);
        select(&mut s, LayoutPick::Label(0));
        duplicate_selected(&mut s);
        assert_eq!(place(&s, LayoutPick::Label(1)), [116.0, 76.0]);
        assert_eq!(s.layout_designer.clip.as_ref().unwrap().list, "controls");
    }

    #[test]
    fn the_menu_has_only_what_fits() {
        use Command::*;
        let mut s = designer();
        assert_eq!(commands(&s, LayoutPick::Control(0)), [Cut, Copy, Delete]);
        assert_eq!(commands(&s, LayoutPick::Label(0)), [Cut, Copy, Duplicate, Delete]);
        assert_eq!(commands(&s, LayoutPick::Background(0)), [Add, Forward, Delete]);
        assert_eq!(commands(&s, LayoutPick::Layout), [Add]);
        assert_eq!(commands(&s, LayoutPick::StandardControls), []);
        select(&mut s, LayoutPick::Label(0));
        copy_selected(&mut s);
        assert_eq!(commands(&s, LayoutPick::Layout), [Paste, Add]);
    }
}

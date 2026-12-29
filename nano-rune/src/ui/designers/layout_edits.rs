//! Changing the layout designer's draft: its undo steps, what is picked, and moving, stacking and
//! removing what is on it.

use super::layout_geometry::{Area, held};
use super::*;
use crate::app_state::{LayoutDesignerState, LayoutPick, LayoutTab, LayoutTextCommit};
use serde_json::Value;
use std::time::{Duration, Instant};

const MAX_UNDO: usize = 50;
/// Edits of one property closer together than this are one undo step.
const SAME_EDIT: Duration = Duration::from_secs(1);
/// What an element is taken to measure until it has been drawn.
const UNMEASURED: [f64; 2] = [48.0, 48.0];

// ── Undo ────────────────────────────────────────────────────────────────────────

/// Changes the document. Edits with the same non-empty `run` in quick succession are one undo step,
/// and an edit that changes nothing is none.
pub(super) fn edit(s: &mut AppState, run: &str, change: impl FnOnce(&mut Value)) {
    edit_run(&mut s.layout_designer, run, false, change);
}

/// `edit` for what goes on for as long as something is held or open: every change with the same `run`
/// is one step until `end_run`.
pub(super) fn edit_held(s: &mut AppState, run: &str, change: impl FnOnce(&mut Value)) {
    edit_run(&mut s.layout_designer, run, true, change);
}

pub(super) fn end_run(ld: &mut LayoutDesignerState) {
    ld.last_edit = None;
}

fn edit_run(ld: &mut LayoutDesignerState, run: &str, held: bool, change: impl FnOnce(&mut Value)) {
    let before = ld.doc.clone();
    change(&mut ld.doc);

    if ld.doc != before {
        remember(ld, run, held, before);
    }
}

fn remember(ld: &mut LayoutDesignerState, run: &str, held: bool, before: Value) {
    let now = Instant::now();
    let goes_on = !run.is_empty()
        && !ld.undo.is_empty()
        && ld
            .last_edit
            .as_ref()
            .is_some_and(|(r, at)| r == run && (held || now.duration_since(*at) < SAME_EDIT));

    if !goes_on {
        ld.undo.push(before);

        if ld.undo.len() > MAX_UNDO {
            ld.undo.remove(0);
        }
    }

    ld.redo.clear();
    ld.last_edit = Some((run.to_string(), now));
}

/// Starts a drag, which becomes one undo step if it moves anything.
pub(super) fn begin_drag(s: &mut AppState, pick: LayoutPick) {
    select(s, pick);
    hold(&mut s.layout_designer, pick);
}

/// Keeps the layout, and the size of what is dragged, as the drag finds them.
pub(super) fn hold(ld: &mut LayoutDesignerState, pick: LayoutPick) {
    ld.drag_from = Some(ld.doc.clone());
    ld.drag_size = drawn_size(ld, &ld.doc, pick);
}

pub(super) fn end_drag(ld: &mut LayoutDesignerState, cancelled: bool) {
    end_drag_in(ld, "", cancelled);
}

/// `end_drag` for one of several drags that are a single step while `run` goes on.
pub(super) fn end_drag_in(ld: &mut LayoutDesignerState, run: &str, cancelled: bool) {
    ld.guides = [None; 2];
    let Some(from) = ld.drag_from.take() else { return };

    if cancelled {
        ld.doc = from;
    } else if ld.doc != from {
        remember(ld, run, true, from);
    }
}

/// Steps back, or forward again. What is picked stays so while it is still there.
pub(super) fn step_ld_undo(s: &mut AppState, forward: bool) {
    commit_fields(s);
    let ld = &mut *s.layout_designer;
    let step = if forward { ld.redo.pop() } else { ld.undo.pop() };
    let Some(step) = step else { return };
    let picked = still_picked(&ld.doc, &step, ld.selected);
    let now = std::mem::replace(&mut ld.doc, step);

    if forward {
        ld.undo.push(now);
    } else {
        ld.redo.push(now);
    }

    ld.selected = picked;
    ld.reveal = true;
    ld.last_edit = None;
}

/// Where in `after` the element picked in `before` is; the layout when it has gone.
fn still_picked(before: &Value, after: &Value, pick: LayoutPick) -> LayoutPick {
    let Some((list, i)) = in_list(pick) else {
        return if on_layout(after, pick) {
            pick
        } else {
            LayoutPick::Layout
        };
    };

    let name = match pick {
        LayoutPick::Control(_) => "paramKey",
        LayoutPick::Background(_) => "layerIndex",
        _ => "id",
    };

    let id = |doc: &Value, i: usize| doc[list][i].get(name).cloned();
    let known = id(before, i).filter(|v| !v.is_null() && v.as_str() != Some(""));

    let found = match known {
        Some(known) => (0..list_len(after, list)).find(|n| id(after, *n).as_ref() == Some(&known)),
        None => (i < list_len(after, list)).then_some(i),
    };

    found.map_or(LayoutPick::Layout, |i| picked_in(list, i))
}

/// Whether two drafts are the same design. The picture made of one as it is saved is no part of it.
fn same_design(a: &Value, b: &Value) -> bool {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
        return a == b;
    };
    let design = |(key, _): &(&String, &Value)| *key != "thumbnailDataUrl";
    a.iter().filter(design).count() == b.iter().filter(design).count()
        && a.iter().filter(design).all(|(key, value)| b.get(key) == Some(value))
}

/// True when the draft differs from the layout as it was opened or last saved, counting what is
/// still being typed.
pub(super) fn draft_changed(ld: &LayoutDesignerState) -> bool {
    !same_design(&ld.doc, &ld.saved_doc) || is_typing(ld)
}

/// Whether closing the designer unasked would lose something, or its preview is being played.
pub fn layout_designer_in_use(ld: &LayoutDesignerState) -> bool {
    ld.open && (ld.preview || ld.saving || draft_changed(ld))
}

/// Whether the draft is just as it went to the engine in the save under way.
pub(super) fn is_as_sent(ld: &LayoutDesignerState) -> bool {
    !is_typing(ld) && ld.sent_doc.as_ref().is_some_and(|sent| same_design(sent, &ld.doc))
}

fn is_typing(ld: &LayoutDesignerState) -> bool {
    ld.fields.values().any(|f| f.edit.text != f.was)
        || ld
            .label_edit
            .as_ref()
            .is_some_and(|(i, t)| t.text.trim() != str_at(&ld.doc, &format!("/textLabels/{i}/text")))
}

// ── What is picked ──────────────────────────────────────────────────────────────

pub(super) fn select(s: &mut AppState, pick: LayoutPick) {
    commit_fields(s);
    let ld = &mut *s.layout_designer;

    if ld.selected != pick {
        end_run(ld);
        ld.reveal = true;
    }

    if pick != LayoutPick::Layout {
        ld.tab = LayoutTab::Properties;
    }

    ld.selected = pick;
    ld.colour_open.clear();
}

/// Takes what is typed in every open field.
pub(super) fn commit_fields(s: &mut AppState) {
    let open: Vec<String> = s.layout_designer.fields.keys().cloned().collect();

    for key in open {
        commit_field(s, &key);
    }

    commit_label_edit(s);
}

pub(super) fn commit_field(s: &mut AppState, key: &str) {
    if let Some(f) = s.layout_designer.fields.remove(key)
        && *f.edit.text != *f.was
    {
        let commit: LayoutTextCommit = f.commit.clone();
        commit(s, &f.edit.text);
    }
}

/// Takes the text typed on the canvas; an empty one leaves the label as it was.
pub(super) fn commit_label_edit(s: &mut AppState) {
    if let Some((i, typed)) = s.layout_designer.label_edit.take() {
        let text = typed.text.trim().to_string();

        if !text.is_empty() {
            edit(s, "", |doc| {
                put(doc, &format!("/textLabels/{i}/text"), Some(json!(text)));
            });
        }
    }
}

/// The list an element is in, and its place there.
pub(super) fn in_list(pick: LayoutPick) -> Option<(&'static str, usize)> {
    match pick {
        LayoutPick::Layout | LayoutPick::StandardControls => None,
        LayoutPick::Control(i) => Some(("controls", i)),
        LayoutPick::Label(i) => Some(("textLabels", i)),
        LayoutPick::Overlay(i) => Some(("overlays", i)),
        LayoutPick::Background(i) => Some(("backgrounds", i)),
    }
}

pub(super) fn picked_in(list: &str, i: usize) -> LayoutPick {
    match list {
        "controls" => LayoutPick::Control(i),
        "textLabels" => LayoutPick::Label(i),
        "overlays" => LayoutPick::Overlay(i),
        _ => LayoutPick::Background(i),
    }
}

/// Whether `doc` has what `pick` names, and shows it: with the standard controls, none is placed.
pub(super) fn on_layout(doc: &Value, pick: LayoutPick) -> bool {
    let standard = bool_at(doc, "/useDefaultControls") == Some(true);

    match pick {
        LayoutPick::Layout => true,
        LayoutPick::StandardControls => standard,
        LayoutPick::Control(i) => !standard && i < list_len(doc, "controls"),
        _ => in_list(pick).is_some_and(|(list, i)| i < list_len(doc, list)),
    }
}

// ── Places and sizes ────────────────────────────────────────────────────────────

/// Where the position of what is picked is in the document.
fn place_ptr(pick: LayoutPick) -> String {
    match pick {
        LayoutPick::StandardControls => "/defaultControlsOffset".to_string(),
        _ => format!("{}/position", pick_ptr(pick)),
    }
}

pub(super) fn position(doc: &Value, pick: LayoutPick) -> [f64; 2] {
    let at = place_ptr(pick);
    ["x", "y"].map(|axis| num_at(doc, &format!("{at}/{axis}")).unwrap_or(0.0))
}

pub(super) fn set_position(doc: &mut Value, pick: LayoutPick, at: [f64; 2]) {
    if position(doc, pick) != at {
        put(doc, &place_ptr(pick), Some(point(at[0], at[1])));
    }
}

/// How large an element is drawn, in the layout's pixels. The standard controls are as large as the
/// box they have, and without one no larger than the canvas shows of them.
pub(super) fn drawn_size(ld: &LayoutDesignerState, doc: &Value, pick: LayoutPick) -> [f64; 2] {
    if let LayoutPick::Overlay(i) = pick {
        return ["width", "height"].map(|a| num_at(doc, &format!("/overlays/{i}/size/{a}")).unwrap_or(16.0));
    }

    let size = ld.sizes.get(&pick).map_or(UNMEASURED, |size| size.map(f64::from));

    if pick != LayoutPick::StandardControls {
        return size;
    }

    let (at, whole) = (position(doc, pick), canvas_size(doc));
    let reach = [ld.groups_w.map_or(size[0], f64::from), size[1]];
    layout_backdrop_props::controls_area(doc)
        .unwrap_or_else(|| [0, 1].map(|i| reach[i].min(whole[i] - at[i]).max(layout_drag::MIN_OVERLAY)))
}

/// Whether it can be moved: a background and the layout fill the canvas.
pub(super) fn is_movable(pick: LayoutPick) -> bool {
    !matches!(pick, LayoutPick::Layout | LayoutPick::Background(_))
}

/// Everything that can be moved, but for `except`, where it is in `doc`.
pub(super) fn areas(ld: &LayoutDesignerState, doc: &Value, except: Option<LayoutPick>) -> Vec<Area> {
    let of = |list: &'static str| (0..list_len(doc, list)).map(move |i| picked_in(list, i));
    of("controls")
        .chain(of("textLabels"))
        .chain(of("overlays"))
        .chain([LayoutPick::StandardControls])
        .filter(|pick| Some(*pick) != except && on_layout(doc, *pick))
        .map(|pick| Area::new(position(doc, pick), drawn_size(ld, doc, pick)))
        .collect()
}

/// Moves what is picked an arrow key's step, inside the canvas.
pub(super) fn nudge_selected(s: &mut AppState, dx: f64, dy: f64) {
    let pick = s.layout_designer.selected;

    if !is_movable(pick) {
        return;
    }

    commit_fields(s);
    let ld = &*s.layout_designer;
    let (was, size, whole) = (
        position(&ld.doc, pick),
        drawn_size(ld, &ld.doc, pick),
        canvas_size(&ld.doc),
    );
    let to = [0, 1].map(|i| match [dx, dy][i] {
        0.0 => was[i],
        by => held(was[i] + by, was[i], size[i], whole[i]),
    });
    edit(s, &format!("nudge{pick:?}"), |doc| set_position(doc, pick, to));
}

/// Moves what is picked to an edge or the middle of the canvas, by its drawn size.
pub(super) fn align_selected(s: &mut AppState, edge: &str) {
    let ld = &*s.layout_designer;
    let pick = ld.selected;

    if is_movable(pick) {
        let to = layout_geometry::aligned(
            edge,
            position(&ld.doc, pick),
            drawn_size(ld, &ld.doc, pick),
            canvas_size(&ld.doc),
        );
        edit(s, "", |doc| set_position(doc, pick, to));
    }
}

// ── Adding, stacking and removing ───────────────────────────────────────────────

/// Adds an element to the end of its list, in front of the others, and picks it.
pub(super) fn add_element(s: &mut AppState, list: &'static str, element: Value) {
    commit_fields(s);
    edit(s, "", |doc| {
        if let Some(items) = list_mut(doc, list) {
            items.push(element);
        }
    });
    let last = list_len(&s.layout_designer.doc, list).saturating_sub(1);
    let ld = &mut *s.layout_designer;
    ld.sizes.remove(&picked_in(list, last));
    ld.add_at = None;
    // The Add list stays where it is, for adding more.
    let tab = ld.tab;
    select(s, picked_in(list, last));

    if tab == LayoutTab::Add {
        s.layout_designer.tab = tab;
    }
}

pub(super) fn remove_selected(s: &mut AppState) {
    let pick = s.layout_designer.selected;

    if pick == LayoutPick::StandardControls {
        s.client.set_toast(format!(
            "{} {}",
            tr("layouts.theStandardControlsStayOn"),
            tr("layouts.turnTheBackdropOffIn")
        ));
        return;
    }

    let Some((list, i)) = in_list(pick) else { return };
    // What is typed in the element's fields goes with it.
    s.layout_designer.fields.clear();
    s.layout_designer.label_edit = None;
    edit(s, "", |doc| {
        if let Some(items) = list_mut(doc, list)
            && i < items.len()
        {
            items.remove(i);
        }
    });
    select(s, LayoutPick::Layout);
}

/// Whether there is one of its kind in front of what is picked, or behind it, to change places with.
pub(super) fn can_restack(doc: &Value, pick: LayoutPick, forward: bool) -> bool {
    on_layout(doc, pick) && in_list(pick).is_some_and(|(list, i)| neighbour(doc, list, i, forward).is_some())
}

/// The element next in front of the one at `i`, or next behind it. Backgrounds go by their layer.
fn neighbour(doc: &Value, list: &str, i: usize, forward: bool) -> Option<usize> {
    if list != "backgrounds" {
        let to = if forward { i + 1 } else { i.checked_sub(1)? };
        return (to < list_len(doc, list)).then_some(to);
    }

    let layer = |n: usize| num_at(doc, &format!("/backgrounds/{n}/layerIndex")).unwrap_or(0.0);
    (0..list_len(doc, list)).find(|n| {
        if forward {
            layer(*n) > layer(i)
        } else {
            layer(*n) < layer(i)
        }
    })
}

/// Brings what is picked one place forward among its own kind, or sends it one back.
pub(super) fn restack_selected(s: &mut AppState, forward: bool) {
    commit_fields(s);
    let pick = s.layout_designer.selected;
    let doc = &s.layout_designer.doc;

    let Some((list, i)) = in_list(pick).filter(|_| on_layout(doc, pick)) else {
        return;
    };
    let Some(to) = neighbour(doc, list, i, forward) else {
        return;
    };

    if list == "backgrounds" {
        edit(s, "", |doc| {
            let layers = [i, to].map(|n| doc[list][n]["layerIndex"].clone());
            doc[list][i]["layerIndex"] = layers[1].clone();
            doc[list][to]["layerIndex"] = layers[0].clone();
        });
        return;
    }

    edit(s, "", |doc| {
        if let Some(items) = list_mut(doc, list) {
            items.swap(i, to);
        }
    });
    let ld = &mut *s.layout_designer;
    let (a, b) = (picked_in(list, i), picked_in(list, to));
    let sizes = [ld.sizes.remove(&a), ld.sizes.remove(&b)];
    ld.sizes.extend(sizes[0].map(|v| (b, v)));
    ld.sizes.extend(sizes[1].map(|v| (a, v)));
    select(s, b);
}

#[cfg(test)]
mod tests;

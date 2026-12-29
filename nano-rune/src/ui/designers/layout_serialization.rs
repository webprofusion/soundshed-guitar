//! The layout designer's draft: the layout's own JSON, edited in place, with undo.
//!
//! An edit writes just the field it is for, so everything the designer does not show, known or
//! not, is saved as it came.

use super::*;
use crate::app_state::{LayoutDesignerState, LayoutPick, LayoutTextCommit};
use crate::layout_parse::parse_layout;
use crate::layouts::{EffectLayout, LAYOUT_HEIGHT_RANGE, LAYOUT_WIDTH_RANGE, LayoutResourceSlot, RESOURCE_KEY};
use serde_json::{Map, Value};
use std::time::{Duration, Instant};

/// `MAX_UNDO` and `MAX_BACKGROUND_LAYERS` of the WebView's designer.
const MAX_UNDO: usize = 50;
pub(super) const MAX_BACKGROUNDS: usize = 2;
/// Edits of one field closer together than this are one undo step.
const SAME_EDIT: Duration = Duration::from_millis(800);
const DEFAULT_SIZE: (f64, f64) = (400.0, 280.0);
pub(super) const DEFAULT_COLOUR: &str = "#1a1a2e";
pub(super) const DEFAULT_GRADIENT: &str = "linear-gradient(180deg, #2a2a3a 0%, #1a1a2e 100%)";

/// Loads an imported archive's layout. In the open designer it replaces the draft, which keeps its
/// own id, name and effect; otherwise the designer opens on it. Either way it waits to be saved.
pub fn load_imported_layout_into_designer(s: &mut AppState, effect_type: &str, layout_id: &str, lv: Value) {
    if s.layout_designer.open {
        commit_fields(s);
        let imported = imported_over(&s.layout_designer.doc, lv);
        edit(s, "", |doc| *doc = imported);
        s.layout_designer.selected = LayoutPick::Layout;
        return;
    }

    let et = if effect_type.is_empty() {
        str_at(&lv, "/effectType").to_string()
    } else {
        effect_type.to_string()
    };

    if et.is_empty() || !lv.is_object() {
        return;
    }

    let blend = str_at(&lv, "/blendId").to_string();
    let mut id = if layout_id.is_empty() {
        str_at(&lv, "/layoutId").to_string()
    } else {
        layout_id.to_string()
    };
    let taken = s
        .client
        .ext
        .layout_library
        .by_effect_type
        .values()
        .flatten()
        .any(|e| e.layout_id == id);

    // Never over a layout the user already has.
    if id.is_empty() || taken {
        id = crate::layout_rules::new_id("layout");
    }

    let mut doc = lv;
    put(&mut doc, "/effectType", Some(json!(et)));
    put(&mut doc, "/layoutId", Some(json!(id)));
    // Imported from the effect's layout picker, it is that effect's, as a new one from there is.
    let node = s
        .client
        .active_preset
        .as_ref()
        .filter(|_| s.layout_picker_open)
        .and_then(|p| p.graph.find_node(&s.selected_node_id))
        .filter(|n| n.node_type.eq_ignore_ascii_case(&et))
        .filter(|n| blend.is_empty() || crate::layouts::node_blend_id(n).eq_ignore_ascii_case(&blend))
        .cloned();
    s.layout_picker_open = false;
    open_draft(s, doc, &blend, true);
    s.layout_designer.shown_on = node.map(|n| (n, s.client.active_preset_id.clone()));
}

/// An imported layout as the next state of the draft `now`, which stays the layout it is.
fn imported_over(now: &Value, mut imported: Value) -> Value {
    normalise(&mut imported);

    for key in ["layoutId", "effectType", "blendId", "name", "createdAt"] {
        put(&mut imported, &format!("/{key}"), now.get(key).cloned());
    }

    put(&mut imported, "/thumbnailDataUrl", None);

    imported
}

// ── Reading and writing the document ────────────────────────────────────────────

pub(super) fn num_at(doc: &Value, ptr: &str) -> Option<f64> {
    doc.pointer(ptr).and_then(Value::as_f64).filter(|n| n.is_finite())
}

pub(super) fn str_at<'a>(doc: &'a Value, ptr: &str) -> &'a str {
    doc.pointer(ptr).and_then(Value::as_str).unwrap_or("")
}

pub(super) fn bool_at(doc: &Value, ptr: &str) -> Option<bool> {
    doc.pointer(ptr).and_then(Value::as_bool)
}

/// A number as the WebView writes it: whole where it is whole, and no longer than it need be.
pub(super) fn num(v: f64) -> Value {
    let v = (v * 10_000.0).round() / 10_000.0;

    if v.fract() == 0.0 { json!(v as i64) } else { json!(v) }
}

/// Writes `value` at a JSON pointer, making the objects on the way, or removes what is there.
pub(super) fn put(doc: &mut Value, ptr: &str, value: Option<Value>) {
    let Some((parent, key)) = ptr.rsplit_once('/') else {
        return;
    };
    let mut at = doc;

    for step in parent.split('/').filter(|p| !p.is_empty()) {
        at = match at {
            Value::Array(items) => match step.parse::<usize>().ok().and_then(|i| items.get_mut(i)) {
                Some(item) => item,
                None => return,
            },
            other => {
                if !other.is_object() {
                    if value.is_none() {
                        return;
                    }

                    *other = Value::Object(Map::new());
                }

                let Some(map) = other.as_object_mut() else { return };

                if !map.contains_key(step) && value.is_none() {
                    return;
                }

                map.entry(step).or_insert_with(|| Value::Object(Map::new()))
            }
        };
    }

    if !at.is_object() && value.is_some() {
        *at = Value::Object(Map::new());
    }

    if let Some(map) = at.as_object_mut() {
        match value {
            Some(v) => {
                map.insert(key.to_string(), v);
            }
            None => {
                map.remove(key);
            }
        }
    }
}

/// `put` for an object kept only while it holds something: an empty one goes.
pub(super) fn put_in_part(doc: &mut Value, part: &str, key: &str, value: Option<Value>) {
    put(doc, &format!("{part}/{key}"), value);

    if doc
        .pointer(part)
        .and_then(Value::as_object)
        .is_some_and(|o| o.values().all(Value::is_null))
    {
        put(doc, part, None);
    }
}

pub(super) fn list_mut<'a>(doc: &'a mut Value, key: &str) -> Option<&'a mut Vec<Value>> {
    if !doc.get(key).is_some_and(Value::is_array) {
        put(doc, &format!("/{key}"), Some(json!([])));
    }

    doc.get_mut(key).and_then(Value::as_array_mut)
}

pub(super) fn list_len(doc: &Value, key: &str) -> usize {
    doc.get(key).and_then(Value::as_array).map_or(0, Vec::len)
}

/// Where an element is in the document.
pub(super) fn pick_ptr(pick: LayoutPick) -> String {
    match pick {
        LayoutPick::Layout => String::new(),
        LayoutPick::Control(i) => format!("/controls/{i}"),
        LayoutPick::Label(i) => format!("/textLabels/{i}"),
        LayoutPick::Overlay(i) => format!("/overlays/{i}"),
        LayoutPick::Background(i) => format!("/backgrounds/{i}"),
    }
}

pub(super) fn canvas_size(doc: &Value) -> [f64; 2] {
    [
        num_at(doc, "/dimensions/width").filter(|w| *w >= 1.0).unwrap_or(600.0),
        num_at(doc, "/dimensions/height").filter(|h| *h >= 1.0).unwrap_or(360.0),
    ]
}

/// The layout's snap step (`layoutGridSize`): its own, else 8 px.
pub(super) fn grid_size(doc: &Value) -> f64 {
    num_at(doc, "/gridSize")
        .map(f64::round)
        .filter(|g| (1.0..=64.0).contains(g))
        .unwrap_or(8.0)
}

pub(super) fn snap(doc: &Value, v: f64) -> f64 {
    let g = grid_size(doc);
    (v / g).round() * g
}

pub(super) fn is_resource_control(control: &Value) -> bool {
    str_at(control, "/bindingType") == "resource" || str_at(control, "/paramKey").starts_with(RESOURCE_KEY)
}

pub(super) fn parsed(ld: &LayoutDesignerState) -> EffectLayout {
    parse_layout(&ld.doc, str_at(&ld.doc, "/layoutId"))
}

// ── Edits and undo ──────────────────────────────────────────────────────────────

/// Changes the document. Edits with the same non-empty `run` in quick succession are one undo step,
/// and an edit that changes nothing is none.
pub(super) fn edit(s: &mut AppState, run: &str, change: impl FnOnce(&mut Value)) {
    let ld = &mut *s.layout_designer;
    let before = ld.doc.clone();
    change(&mut ld.doc);

    if ld.doc != before {
        remember(ld, run, before);
    }
}

fn remember(ld: &mut LayoutDesignerState, run: &str, before: Value) {
    let now = Instant::now();
    let goes_on = !run.is_empty()
        && ld
            .last_edit
            .as_ref()
            .is_some_and(|(r, at)| r == run && now.duration_since(*at) < SAME_EDIT);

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
    s.layout_designer.drag_from = Some(s.layout_designer.doc.clone());
}

pub(super) fn end_drag(ld: &mut LayoutDesignerState, cancelled: bool) {
    let Some(from) = ld.drag_from.take() else { return };

    if cancelled {
        ld.doc = from;
    } else if ld.doc != from {
        remember(ld, "", from);
    }
}

/// Steps back, or forward again.
pub(super) fn step_ld_undo(s: &mut AppState, forward: bool) {
    commit_fields(s);
    let ld = &mut *s.layout_designer;
    let step = if forward { ld.redo.pop() } else { ld.undo.pop() };
    let Some(step) = step else { return };
    let now = std::mem::replace(&mut ld.doc, step);

    if forward {
        ld.undo.push(now);
    } else {
        ld.redo.push(now);
    }

    ld.selected = LayoutPick::Layout;
    ld.last_edit = None;
    ld.label_edit = None;
}

pub(super) fn select(s: &mut AppState, pick: LayoutPick) {
    commit_fields(s);
    s.layout_designer.selected = pick;
    s.layout_designer.colour_open.clear();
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

/// True when the draft differs from the layout as it was opened or last saved, counting what is
/// still being typed.
pub(super) fn draft_changed(ld: &LayoutDesignerState) -> bool {
    ld.doc != ld.saved_doc
        || ld.fields.values().any(|f| f.edit.text != f.was)
        || ld
            .label_edit
            .as_ref()
            .is_some_and(|(i, t)| t.text.trim() != str_at(&ld.doc, &format!("/textLabels/{i}/text")))
}

pub(super) fn remove_selected(s: &mut AppState) {
    let pick = s.layout_designer.selected;

    let (key, i) = match pick {
        LayoutPick::Layout => return,
        LayoutPick::Control(i) => ("controls", i),
        LayoutPick::Label(i) => ("textLabels", i),
        LayoutPick::Overlay(i) => ("overlays", i),
        LayoutPick::Background(i) => ("backgrounds", i),
    };

    // What is typed in the element's fields goes with it.
    s.layout_designer.fields.clear();
    s.layout_designer.label_edit = None;
    edit(s, "", |doc| {
        if let Some(items) = list_mut(doc, key)
            && i < items.len()
        {
            items.remove(i);
        }
    });
    select(s, LayoutPick::Layout);
}

/// Moves the element an arrow key's step, inside the canvas.
pub(super) fn nudge_selected(s: &mut AppState, dx: f64, dy: f64) {
    let pick = s.layout_designer.selected;

    if matches!(pick, LayoutPick::Layout | LayoutPick::Background(_)) {
        return;
    }

    commit_fields(s);
    let at = format!("{}/position", pick_ptr(pick));
    edit(s, &format!("nudge{at}"), |doc| {
        let [w, h] = canvas_size(doc);
        let (x, y) = position(doc, pick);
        let moved = |v: f64, by: f64, size: f64| {
            if by < 0.0 {
                (v + by).max(0.0)
            } else {
                (v + by).min(size - 20.0).max(v.min(size - 20.0))
            }
        };

        if dx != 0.0 {
            put(doc, &format!("{at}/x"), Some(num(moved(x, dx, w))));
        }

        if dy != 0.0 {
            put(doc, &format!("{at}/y"), Some(num(moved(y, dy, h))));
        }
    });
}

pub(super) fn position(doc: &Value, pick: LayoutPick) -> (f64, f64) {
    let at = pick_ptr(pick);
    (
        num_at(doc, &format!("{at}/position/x")).unwrap_or(0.0),
        num_at(doc, &format!("{at}/position/y")).unwrap_or(0.0),
    )
}

pub(super) fn point(x: f64, y: f64) -> Value {
    json!({ "x": num(x), "y": num(y) })
}

// ── Opening, and new elements ───────────────────────────────────────────────────

/// Puts right what the designer cannot edit: lists that hold something other than elements, and
/// background layers other than the two there are (`normalizeBackgroundLayers`).
pub(super) fn normalise(doc: &mut Value) {
    for key in ["controls", "textLabels", "overlays", "backgrounds"] {
        if let Some(items) = doc.get_mut(key).and_then(Value::as_array_mut)
            && !items.iter().all(Value::is_object)
        {
            items.retain(Value::is_object);
        }
    }

    let layer = |b: &Value| b.get("layerIndex").and_then(Value::as_i64);
    let Some(layers) = doc.get_mut("backgrounds").and_then(Value::as_array_mut) else {
        return;
    };
    let mut seen: Vec<i64> = Vec::new();
    let fine = layers.len() <= MAX_BACKGROUNDS
        && layers.iter().all(|b| match layer(b) {
            Some(i) if (0..MAX_BACKGROUNDS as i64).contains(&i) && !seen.contains(&i) => {
                seen.push(i);
                true
            }
            _ => false,
        });

    if !fine {
        layers.sort_by_key(|b| layer(b).unwrap_or(0));

        for (i, b) in layers.iter_mut().enumerate() {
            b["layerIndex"] = json!(i);
        }
    }
}

/// Opens the designer on `doc`. `unsaved` marks one the user would miss if it were not saved, as an
/// imported one.
pub(super) fn open_draft(s: &mut AppState, mut doc: Value, blend_id: &str, unsaved: bool) {
    normalise(&mut doc);

    if !blend_id.is_empty() {
        put(&mut doc, "/blendId", Some(json!(blend_id)));
    }

    let effect_type = str_at(&doc, "/effectType").to_string();
    let blend_name = s
        .client
        .ext
        .blends
        .iter()
        .find(|b| !blend_id.is_empty() && b.id == blend_id)
        .map(|b| b.name.clone());
    let base = s
        .client
        .find_effect_type(&effect_type)
        .map(|e| e.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| effect_type.clone());
    let suffix = blend_name.map(|n| format!(" — {n}")).unwrap_or_default();

    let copied_label = s.layout_designer.copied_label.take();
    *s.layout_designer = LayoutDesignerState {
        open: true,
        title: tr_args(
            "layouts.layoutDesigner2",
            &[("baseName", &base), ("blendSuffix", &suffix)],
        ),
        fallback_name: format!("{base}{suffix}"),
        saved_doc: if unsaved { Value::Null } else { doc.clone() },
        copied_label,
        resource_slots: s
            .client
            .find_effect_type(&effect_type)
            .map(crate::layouts::layout_resource_slots)
            .unwrap_or_default(),
        doc,
        ..Default::default()
    };

    s.layout_designer.zoom = layout_stage::zoom_to_fit(s);
    s.proto.request_layout_images();
}

/// A new layout for the effect (`createDefaultLayout`): every parameter, four in a row.
pub(super) fn default_layout(params: &[LayoutParam], effect_type: &str) -> Value {
    let rows = params.len().div_ceil(4);
    let on_grid = |v: f64| (v / 8.0).round() * 8.0;
    let controls: Vec<Value> = params
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (col, row) = ((i % 4) as f64, (i / 4) as f64);
            new_control(p, on_grid(40.0 + col * 80.0), on_grid(60.0 + row * 80.0))
        })
        .collect();
    let now = crate::layout_rules::iso_now();
    let height = DEFAULT_SIZE.1.max(on_grid(60.0 + rows as f64 * 80.0 + 40.0));
    json!({
        "version": 1,
        "effectType": effect_type,
        "dimensions": { "width": num(DEFAULT_SIZE.0), "height": num(height) },
        "backgrounds": [],
        "controls": controls,
        "textLabels": [],
        "overlays": [],
        "createdAt": now,
        "modifiedAt": now,
    })
}

/// A parameter a layout can place.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LayoutParam {
    pub key: String,
    pub name: String,
    pub unit: String,
}

/// The parameters of an effect: a blend's own knobs come before the amp's (`blendParamDefs`).
pub(super) fn layout_params(s: &AppState, effect_type: &str, blend_id: &str) -> Vec<LayoutParam> {
    let node = layout_stage::stand_in_node(effect_type, blend_id);
    let knobs = crate::ui::custom_effects::blend_knobs(s, &node);
    let mut out: Vec<LayoutParam> = knobs
        .iter()
        .map(|k| LayoutParam {
            key: k.key.to_string(),
            name: k.label.to_string(),
            unit: String::new(),
        })
        .collect();

    if let Some(info) = s.client.find_effect_type(effect_type) {
        for p in &info.parameters {
            // A blend with knobs of its own is not played by its sweep.
            if (knobs.is_empty() || p.key != "blend") && !out.iter().any(|o| o.key == p.key) {
                out.push(LayoutParam {
                    key: p.key.clone(),
                    name: if p.name.is_empty() {
                        p.key.clone()
                    } else {
                        p.name.clone()
                    },
                    unit: p.unit.clone(),
                });
            }
        }
    }

    out
}

pub(super) fn draft_params(s: &AppState) -> Vec<LayoutParam> {
    let doc = &s.layout_designer.doc;
    layout_params(s, str_at(doc, "/effectType"), str_at(doc, "/blendId"))
}

pub(super) fn new_control(p: &LayoutParam, x: f64, y: f64) -> Value {
    json!({
        "paramKey": p.key,
        "bindingType": "parameter",
        "type": if p.unit == "toggle" { "toggle" } else { "knob" },
        "position": point(x, y),
        "style": { "labelPosition": "top", "showValue": true, "valuePosition": "bottom", "knobStyle": "default" },
    })
}

pub(super) fn new_resource_control(slot: &LayoutResourceSlot, x: f64, y: f64) -> Value {
    let mut c = json!({
        "paramKey": slot.key,
        "bindingType": "resource",
        "type": "dropdown",
        "resourceType": slot.resource_type,
        "resourceIndex": slot.index,
        "allowBrowseFile": true,
        "position": point(x, y),
        "size": { "width": 180, "height": 36 },
        "style": { "labelPosition": "top", "showValue": false, "valuePosition": "bottom" },
        "labelOverride": slot.name,
    });

    if !slot.exposed_id.is_empty() {
        c["exposedResourceId"] = json!(slot.exposed_id);
    }

    c
}

/// Adds an element to the end of its list, in front of the others, and picks it.
pub(super) fn add_element(s: &mut AppState, key: &str, element: Value) {
    commit_fields(s);
    edit(s, "", |doc| {
        if let Some(items) = list_mut(doc, key) {
            items.push(element);
        }
    });
    let last = list_len(&s.layout_designer.doc, key).saturating_sub(1);

    let pick = match key {
        "controls" => LayoutPick::Control(last),
        "textLabels" => LayoutPick::Label(last),
        "overlays" => LayoutPick::Overlay(last),
        _ => LayoutPick::Background(last),
    };

    select(s, pick);
}

/// The lowest background layer not in use, or none when both are.
pub(super) fn free_background_layer(doc: &Value) -> Option<usize> {
    let used = |i: usize| {
        doc.get("backgrounds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .any(|b| b.get("layerIndex").and_then(Value::as_u64).unwrap_or(0) == i as u64)
    };
    (0..MAX_BACKGROUNDS).find(|i| !used(*i))
}

/// The canvas's width or height set to what was typed.
pub(super) fn set_dimension(doc: &mut Value, axis: &str, typed: Option<f64>) {
    let (range, plain) = if axis == "width" {
        (LAYOUT_WIDTH_RANGE, DEFAULT_SIZE.0)
    } else {
        (LAYOUT_HEIGHT_RANGE, DEFAULT_SIZE.1)
    };
    let v = typed.unwrap_or(plain).clamp(f64::from(range.0), f64::from(range.1));
    let v = snap(doc, v);
    let [w, h] = canvas_size(doc);
    put(
        doc,
        "/dimensions",
        Some(if axis == "width" {
            json!({ "width": num(v), "height": num(h) })
        } else {
            json!({ "width": num(w), "height": num(v) })
        }),
    );
}

/// The draft emptied and laid out afresh, still the same layout.
pub(super) fn reset_draft(doc: &Value, params: &[LayoutParam]) -> Value {
    let mut out = default_layout(params, str_at(doc, "/effectType"));

    for key in ["layoutId", "name", "blendId", "author", "createdAt"] {
        if let Some(kept) = doc.get(key) {
            out[key] = kept.clone();
        }
    }

    out
}

/// What the designer calls a control: its own label, else its parameter's or slot's name.
pub(super) fn control_title(s: &AppState, params: &[LayoutParam], control: &Value) -> String {
    let own = str_at(control, "/labelOverride");
    let key = str_at(control, "/paramKey");

    if !own.is_empty() {
        return own.to_string();
    }

    binding_name(s, params, key)
}

pub(super) fn binding_name(s: &AppState, params: &[LayoutParam], key: &str) -> String {
    s.layout_designer
        .resource_slots
        .iter()
        .find(|r| r.key == key)
        .map(|r| r.name.clone())
        .or_else(|| params.iter().find(|p| p.key == key).map(|p| p.name.clone()))
        .unwrap_or_else(|| key.trim_start_matches(RESOURCE_KEY).to_string())
}

#[cfg(test)]
mod tests;

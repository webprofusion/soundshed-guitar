//! The layout designer's draft: loading a layout into it, writing it back as JSON, undo.
//!
//! The designer shows only part of what a layout holds, so a save starts from the layout's own
//! JSON and writes just the fields that were edited here. Everything else, known or not, goes back
//! as it came.

use super::*;
use crate::app_state::{LayoutDesignerState, LayoutDraft};
use crate::layout_parse::{parse_control, parse_layout, parse_overlay, parse_text_label};
use crate::layouts::{EffectLayout, LayoutBackground, LayoutResourceSlot, RESOURCE_KEY};
use serde_json::{Map, Value};

/// Loads an imported archive's layout. In the open designer it replaces the draft, which keeps its
/// own id, name and effect, and waits to be saved (as in the WebView); otherwise it goes straight
/// into the library.
pub fn load_imported_layout_into_designer(s: &mut AppState, effect_type: &str, layout_id: &str, mut lv: Value) {
    if s.layout_designer.open {
        push_ld_undo(s);
        let ld = &mut s.layout_designer;
        let (id, et, blend, name) = (
            ld.id.clone(),
            ld.effect_type.clone(),
            ld.blend_id.clone(),
            ld.name.text.clone(),
        );
        load_layout_into(ld, &parse_layout(&lv, &id));
        ld.effect_type = et;
        ld.blend_id = blend;
        ld.name = TextEdit::new(&name);
        return;
    }

    let text = |key: &str| lv.get(key).and_then(Value::as_str).unwrap_or("").to_string();
    let et = if effect_type.is_empty() {
        text("effectType")
    } else {
        effect_type.to_string()
    };

    if et.is_empty() {
        return;
    }

    let blend = text("blendId");
    let mut id = if layout_id.is_empty() {
        text("layoutId")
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

    if let Some(obj) = lv.as_object_mut() {
        obj.insert("effectType".into(), json!(et));
        obj.insert("layoutId".into(), json!(id));
    }

    s.proto.save_effect_layout(&et, &blend, &id, lv);
}

/// Puts `layout` in the designer, leaving its undo steps and view alone.
pub(super) fn load_layout_into(ld: &mut LayoutDesignerState, layout: &EffectLayout) {
    let first = |kind: &str| {
        layout
            .backgrounds
            .iter()
            .find(|b| b.bg_type == kind && !b.value.is_empty())
            .map(|b| b.value.as_str())
            .unwrap_or("")
    };
    ld.effect_type = layout.effect_type.clone();
    ld.blend_id = layout.blend_id.clone();
    ld.id = layout.layout_id.clone();
    ld.name = TextEdit::new(&layout.name);
    ld.w = layout.width;
    ld.h = layout.height;
    ld.bg_hex = TextEdit::new(first("color"));
    ld.bg_grad = TextEdit::new(first("gradient"));
    ld.bg_image_id = first("image").to_string();
    ld.use_default = layout.use_default_controls;
    ld.shadow_enabled = layout.control_shadow.is_some();
    ld.scaling_mode = layout.scaling.mode.clone();
    ld.controls = layout
        .controls
        .iter()
        .map(|c| (c.param_key.clone(), c.x, c.y, c.control_type.clone()))
        .collect();
    ld.overlays = layout.overlays.clone();
    ld.text_labels = layout.text_labels.clone();
    ld.selected_kind = "control".to_string();
    ld.selected_idx = None;
    ld.base_json = Some(layout.raw_json.clone()).filter(Value::is_object);
}

/// A number as the WebView writes it: whole where it is whole, without the tail of digits an `f32`
/// has as a double.
fn num(v: f32) -> Value {
    let v = (f64::from(v) * 10_000.0).round() / 10_000.0;

    if v.fract() == 0.0 { json!(v as i64) } else { json!(v) }
}

fn point(x: f32, y: f32) -> Value {
    json!({ "x": num(x), "y": num(y) })
}

/// Writes `value` at `key` of `obj`, unless `same`, when what is there already says it.
fn set(obj: &mut Value, key: &str, same: bool, value: Value) {
    if !same && let Some(o) = obj.as_object_mut() {
        o.insert(key.to_string(), value);
    }
}

/// `obj[key]`, made an object if it is not one.
fn part<'a>(obj: &'a mut Value, key: &str) -> &'a mut Value {
    if !obj[key].is_object() {
        obj[key] = Value::Object(Map::new());
    }

    &mut obj[key]
}

/// A gradient typed as bare colours ("#111, #333") as CSS; anything else as it is.
fn gradient_css(typed: &str) -> String {
    if typed.contains("gradient(") {
        typed.to_string()
    } else {
        format!("linear-gradient(180deg, {typed})")
    }
}

/// The draft as a layout's JSON.
pub(super) fn designer_layout_json(ld: &LayoutDesignerState) -> Value {
    let mut root = ld
        .base_json
        .clone()
        .unwrap_or_else(|| json!({ "version": 1, "createdAt": crate::layout_rules::iso_now() }));
    let old = parse_layout(&root, "");

    set(
        &mut root,
        "effectType",
        old.effect_type == ld.effect_type,
        json!(ld.effect_type),
    );
    set(&mut root, "blendId", old.blend_id == ld.blend_id, json!(ld.blend_id));
    set(&mut root, "layoutId", old.layout_id == ld.id, json!(ld.id));
    let name = ld.name.text.trim();
    let named = root.get("name").is_some();
    set(&mut root, "name", named && old.name.trim() == name, json!(name));
    let sized = root.get("dimensions").is_some_and(Value::is_object);
    set(
        &mut root,
        "dimensions",
        sized && old.width == ld.w && old.height == ld.h,
        json!({ "width": num(ld.w), "height": num(ld.h) }),
    );
    set(
        &mut root,
        "useDefaultControls",
        old.use_default_controls == ld.use_default,
        json!(ld.use_default),
    );

    if ld.scaling_mode != old.scaling.mode {
        part(&mut root, "scaling")["mode"] = json!(ld.scaling_mode);
    }

    if ld.shadow_enabled != old.control_shadow.is_some()
        && let Some(obj) = root.as_object_mut()
    {
        // There is no "off" to write: a layout that has the object has the shadows.
        if ld.shadow_enabled {
            obj.insert(
                "controlShadow".into(),
                json!({ "angle": 315, "elevation": 45, "softness": 0.4, "opacity": 0.5 }),
            );
        } else {
            obj.remove("controlShadow");
        }
    }

    root["backgrounds"] = Value::Array(backgrounds_json(ld, &old, &root));
    root["controls"] = Value::Array(controls_json(ld, &root));
    root["overlays"] = Value::Array(patched(&root, "overlays", &ld.overlays, |o| &o.id, patch_overlay));
    root["textLabels"] = Value::Array(patched(&root, "textLabels", &ld.text_labels, |l| &l.id, patch_label));
    root
}

fn array(root: &Value, key: &str) -> Vec<Value> {
    root.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

/// The layers, with the first of each kind set to what the designer shows. Their order numbers
/// change only when a layer comes or goes.
fn backgrounds_json(ld: &LayoutDesignerState, old: &EffectLayout, root: &Value) -> Vec<Value> {
    let mut layers = array(root, "backgrounds");
    let old_value = |kind: &str| {
        old.backgrounds
            .iter()
            .find(|b: &&LayoutBackground| b.bg_type == kind && !b.value.is_empty())
            .map(|b| b.value.trim())
            .unwrap_or("")
    };
    let is = |b: &Value, kind: &str, value: &str| {
        b.get("type").and_then(Value::as_str) == Some(kind)
            && b.get("value").and_then(Value::as_str).map(str::trim) == Some(value)
    };
    let renumber = |layers: &mut Vec<Value>| {
        for (i, b) in layers.iter_mut().enumerate() {
            b["layerIndex"] = json!(i);
        }
    };

    for (kind, now) in [
        ("color", ld.bg_hex.text.trim().to_string()),
        ("gradient", ld.bg_grad.text.trim().to_string()),
        ("image", ld.bg_image_id.clone()),
    ] {
        let was = old_value(kind);

        if now == was {
            continue;
        }

        let written = if kind == "gradient" && !now.is_empty() {
            gradient_css(&now)
        } else {
            now
        };
        let at = layers.iter().position(|b| !was.is_empty() && is(b, kind, was));

        match (at, written.is_empty()) {
            (Some(i), true) => {
                layers.remove(i);
                layers.sort_by_key(layer_index);
                renumber(&mut layers);
            }
            (Some(i), false) => layers[i]["value"] = json!(written),
            (None, true) => {}
            (None, false) => {
                layers.sort_by_key(layer_index);
                let mut layer = json!({ "layerIndex": 0, "type": kind, "value": written, "opacity": 1 });

                // A colour goes under everything, a gradient over it, an image on top.
                let place = match kind {
                    "color" => 0,
                    "gradient" => layers
                        .iter()
                        .position(|b| b.get("type").and_then(Value::as_str) != Some("color"))
                        .unwrap_or(layers.len()),
                    _ => {
                        layer["size"] = json!("cover");
                        layers.len()
                    }
                };

                layers.insert(place, layer);
                renumber(&mut layers);
            }
        }
    }

    layers
}

fn layer_index(b: &Value) -> i64 {
    b.get("layerIndex").and_then(Value::as_i64).unwrap_or(0)
}

fn controls_json(ld: &LayoutDesignerState, root: &Value) -> Vec<Value> {
    let mut stored: Vec<Option<Value>> = array(root, "controls").into_iter().map(Some).collect();
    ld.controls
        .iter()
        .map(|(key, x, y, kind)| {
            let own = stored
                .iter_mut()
                .find(|c| {
                    c.as_ref()
                        .is_some_and(|c| c.get("paramKey").and_then(Value::as_str).unwrap_or("") == key)
                })
                .and_then(Option::take);
            let Some(mut c) = own else {
                return new_control(key, *x, *y, kind, &ld.resource_slots);
            };
            let old = parse_control(&c);
            set(&mut c, "type", old.control_type == *kind, json!(kind));
            set(&mut c, "position", old.x == *x && old.y == *y, point(*x, *y));
            c
        })
        .collect()
}

/// A control added here, as the WebView's designer adds one. Its position was chosen by the caller.
fn new_control(key: &str, x: f32, y: f32, kind: &str, slots: &[LayoutResourceSlot]) -> Value {
    if key.starts_with(RESOURCE_KEY) {
        let slot = slots.iter().find(|r| r.key == key).cloned().unwrap_or_default();
        let mut c = json!({
            "paramKey": key,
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

        return c;
    }

    json!({
        "paramKey": key,
        "bindingType": "parameter",
        "type": kind,
        "position": point(x, y),
        "style": { "labelPosition": "top", "showValue": true, "valuePosition": "bottom", "knobStyle": "default" },
    })
}

/// `items` written over the stored elements with their ids; an id seen twice takes them in order.
fn patched<T>(
    root: &Value,
    key: &str,
    items: &[T],
    id: impl Fn(&T) -> &String,
    patch: impl Fn(Option<Value>, &T) -> Value,
) -> Vec<Value> {
    let mut stored: Vec<Option<Value>> = array(root, key).into_iter().map(Some).collect();
    items
        .iter()
        .map(|item| {
            let own = stored
                .iter_mut()
                .find(|v| {
                    v.as_ref()
                        .is_some_and(|v| v.get("id").and_then(Value::as_str).unwrap_or("") == id(item))
                })
                .and_then(Option::take);
            patch(own, item)
        })
        .collect()
}

fn patch_overlay(stored: Option<Value>, ov: &LayoutOverlay) -> Value {
    let fresh = stored.is_none();
    let mut o = stored.unwrap_or_else(|| json!({ "id": ov.id, "style": {} }));
    let old = parse_overlay(&o);
    let same = |a: bool| !fresh && a;
    set(
        &mut o,
        "position",
        same(old.x == ov.x && old.y == ov.y),
        point(ov.x, ov.y),
    );
    set(
        &mut o,
        "size",
        same(old.width == ov.width && old.height == ov.height),
        json!({ "width": num(ov.width), "height": num(ov.height) }),
    );
    let edits = [
        (
            "visibilityMode",
            old.visibility_mode == ov.visibility_mode,
            json!(ov.visibility_mode),
        ),
        (
            "toggleBypassOnClick",
            old.toggle_bypass_on_click == ov.toggle_bypass_on_click,
            json!(ov.toggle_bypass_on_click),
        ),
        (
            "backgroundColor",
            old.background_color == ov.background_color,
            json!(ov.background_color),
        ),
        (
            "backgroundOpacity",
            old.background_opacity == ov.background_opacity,
            num(ov.background_opacity),
        ),
        (
            "borderColor",
            old.border_color == ov.border_color,
            json!(ov.border_color),
        ),
        ("borderWidth", old.border_width == ov.border_width, num(ov.border_width)),
        (
            "borderRadius",
            old.border_radius == ov.border_radius,
            num(ov.border_radius),
        ),
    ];

    for (key, unchanged, value) in edits {
        if !same(unchanged) {
            part(&mut o, "style")[key] = value;
        }
    }

    if old.image_id != ov.image_id {
        part(&mut o, "style")["imageId"] = json!(ov.image_id);
    }

    o
}

fn patch_label(stored: Option<Value>, tl: &LayoutTextLabel) -> Value {
    let fresh = stored.is_none();
    let mut l = stored.unwrap_or_else(|| json!({ "id": tl.id }));
    let old = parse_text_label(&l);
    let same = |a: bool| !fresh && a;
    set(&mut l, "text", same(old.text == tl.text), json!(tl.text));
    set(
        &mut l,
        "position",
        same(old.x == tl.x && old.y == tl.y),
        point(tl.x, tl.y),
    );
    set(
        &mut l,
        "fontSize",
        same(old.font_size == tl.font_size),
        num(tl.font_size),
    );
    set(
        &mut l,
        "fontWeight",
        same(old.bold == tl.bold),
        json!(if tl.bold { "bold" } else { "normal" }),
    );
    set(&mut l, "color", same(old.color == tl.color), json!(tl.color));
    set(&mut l, "textAlign", same(old.align == tl.align), json!(tl.align));
    l
}

/// True when the draft differs from the layout as it was opened or last saved.
pub(super) fn draft_changed(ld: &LayoutDesignerState) -> bool {
    ld.saved_json.as_ref() != Some(&designer_layout_json(ld))
}

fn draft(ld: &LayoutDesignerState) -> LayoutDraft {
    LayoutDraft {
        w: ld.w,
        h: ld.h,
        bg_hex: ld.bg_hex.text.clone(),
        bg_grad: ld.bg_grad.text.clone(),
        bg_image_id: ld.bg_image_id.clone(),
        use_default: ld.use_default,
        shadow_enabled: ld.shadow_enabled,
        scaling_mode: ld.scaling_mode.clone(),
        controls: ld.controls.clone(),
        overlays: ld.overlays.clone(),
        text_labels: ld.text_labels.clone(),
        base_json: ld.base_json.clone(),
    }
}

fn restore(ld: &mut LayoutDesignerState, d: LayoutDraft) {
    ld.w = d.w;
    ld.h = d.h;
    ld.bg_hex = TextEdit::new(&d.bg_hex);
    ld.bg_grad = TextEdit::new(&d.bg_grad);
    ld.bg_image_id = d.bg_image_id;
    ld.use_default = d.use_default;
    ld.shadow_enabled = d.shadow_enabled;
    ld.scaling_mode = d.scaling_mode;
    ld.controls = d.controls;
    ld.overlays = d.overlays;
    ld.text_labels = d.text_labels;
    ld.base_json = d.base_json;
    ld.selected_idx = None;
}

/// What the designer calls the control with this key.
pub(super) fn control_title(s: &AppState, key: &str) -> String {
    let ld = &s.layout_designer;

    if let Some(slot) = ld.resource_slots.iter().find(|r| r.key == key) {
        return slot.name.clone();
    }

    s.client
        .find_effect_type(&ld.effect_type)
        .and_then(|e| e.find_param(key))
        .map(|p| p.name.clone())
        .unwrap_or_else(|| key.trim_start_matches(RESOURCE_KEY).to_string())
}

/// Call before an edit: remembers the draft as it is, unless the last step holds it already.
pub(super) fn push_ld_undo(s: &mut AppState) {
    let ld = &mut s.layout_designer;
    let now = draft(ld);

    if ld.undo.last() != Some(&now) {
        ld.undo.push(now);
    }

    if ld.undo.len() > 40 {
        ld.undo.remove(0);
    }

    ld.redo.clear();
}

/// Steps back (or forward again), over steps that changed nothing.
pub(super) fn step_ld_undo(ld: &mut LayoutDesignerState, forward: bool) {
    let now = draft(ld);

    loop {
        let step = if forward { ld.redo.pop() } else { ld.undo.pop() };
        let Some(step) = step else { return };

        if step != now {
            if forward {
                ld.undo.push(now);
            } else {
                ld.redo.push(now);
            }

            restore(ld, step);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout as the WebView saves one, with fields the designer here does not show.
    fn stored() -> Value {
        json!({
            "effectType": "fx", "layoutId": "layout-1", "name": "Pedal", "version": 1, "author": "Someone",
            "dimensions": { "width": 1064, "height": 768 },
            "backgrounds": [
                { "layerIndex": 1, "type": "image", "value": "art", "size": "custom", "scale": 0.8, "offsetX": 4, "opacity": 0.9 },
                { "layerIndex": 0, "type": "gradient", "value": "linear-gradient(90deg, #111 0%, #333 100%)", "opacity": 1 }
            ],
            "controls": [
                { "paramKey": "gain", "bindingType": "parameter", "type": "knob", "position": { "x": 900.5, "y": 700 },
                  "style": { "knobDiameter": 96, "knobImage": { "mode": "rotate", "imageId": "k", "future": true } } },
                { "paramKey": "__resource__:primary:0", "bindingType": "resource", "type": "dropdown",
                  "position": { "x": 10, "y": 20 } }
            ],
            "overlays": [{ "id": "o", "position": { "x": 1, "y": 2 }, "size": { "width": 30, "height": 40 },
                           "style": { "toggleBypassOnClick": true } }],
            "textLabels": [{ "id": "t", "text": "Hi", "position": { "x": 5, "y": 6 }, "fontFamily": "Oswald" }],
            "thumbnailDataUrl": "data:image/png;base64,AA==",
            "defaultControlsPanels": false,
            "somethingNew": { "keep": [1, 2, 3] }
        })
    }

    fn opened(v: &Value) -> LayoutDesignerState {
        let mut ld = LayoutDesignerState::default();
        load_layout_into(&mut ld, &parse_layout(v, ""));
        ld
    }

    #[test]
    fn opening_and_saving_changes_nothing() {
        let v = stored();
        assert_eq!(designer_layout_json(&opened(&v)), v);
        let bare = json!({
            "effectType": "fx", "layoutId": "a", "name": "A", "dimensions": { "width": 2000, "height": 150 },
            "backgrounds": [], "controls": [], "overlays": [], "textLabels": [],
            "scaling": { "maxScale": 3 }, "controlShadow": { "angle": 20 }, "useDefaultControls": true
        });
        assert_eq!(designer_layout_json(&opened(&bare)), bare);
    }

    #[test]
    fn an_edit_writes_only_itself() {
        let v = stored();
        let mut ld = opened(&v);
        ld.controls[0].1 = 640.0;
        ld.overlays[0].width = 48.0;
        ld.text_labels[0].bold = true;
        let mut want = v;
        want["controls"][0]["position"] = json!({ "x": 640, "y": 700 });
        want["overlays"][0]["size"] = json!({ "width": 48, "height": 40 });
        want["textLabels"][0]["fontWeight"] = json!("bold");
        assert_eq!(designer_layout_json(&ld), want);
    }

    #[test]
    fn removed_elements_stay_removed() {
        let mut ld = opened(&stored());
        ld.controls.remove(1);
        ld.overlays.clear();
        let out = designer_layout_json(&ld);
        assert_eq!(out["controls"].as_array().unwrap().len(), 1);
        assert!(out["overlays"].as_array().unwrap().is_empty());
    }

    #[test]
    fn the_shadow_object_comes_and_goes_with_its_button() {
        let mut ld = opened(&stored());
        ld.shadow_enabled = true;
        let on = designer_layout_json(&ld);
        assert_eq!(
            on["controlShadow"],
            json!({ "angle": 315, "elevation": 45, "softness": 0.4, "opacity": 0.5 })
        );
        let mut ld = opened(&on);
        assert!(ld.shadow_enabled);
        ld.shadow_enabled = false;
        assert!(designer_layout_json(&ld).get("controlShadow").is_none());
    }

    #[test]
    fn background_layers_are_added_changed_and_removed_one_at_a_time() {
        let mut ld = opened(&stored());
        ld.bg_hex = TextEdit::new("#102030");
        let out = designer_layout_json(&ld);
        let kinds: Vec<_> = out["backgrounds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["type"].clone())
            .collect();
        assert_eq!(kinds, ["color", "gradient", "image"]);
        assert_eq!(out["backgrounds"][2]["layerIndex"], 2);
        assert_eq!(out["backgrounds"][2]["scale"], 0.8);

        let mut ld = opened(&stored());
        ld.bg_image_id = "other".into();
        ld.bg_grad = TextEdit::new("");
        let out = designer_layout_json(&ld);
        assert_eq!(out["backgrounds"].as_array().unwrap().len(), 1);
        assert_eq!(out["backgrounds"][0]["value"], "other");
        assert_eq!(out["backgrounds"][0]["size"], "custom");

        let mut ld = LayoutDesignerState::default();
        ld.bg_hex = TextEdit::new("");
        ld.bg_grad = TextEdit::new("#111, #333");
        assert_eq!(
            designer_layout_json(&ld)["backgrounds"][0]["value"],
            "linear-gradient(180deg, #111, #333)"
        );
    }

    #[test]
    fn a_new_layout_is_written_as_the_web_view_writes_one() {
        let mut ld = LayoutDesignerState {
            effect_type: "fx".into(),
            id: "layout-2".into(),
            ..Default::default()
        };
        let info = crate::model::EffectTypeInfo {
            exposed_resources: vec![crate::model::ExposedResourceInfo {
                resource_id: "cab b".into(),
                display_name: "Cab B".into(),
                resource_type: "ir".into(),
                resource_index: 1,
            }],
            ..Default::default()
        };
        ld.resource_slots = crate::layouts::layout_resource_slots(&info);
        let amp = crate::model::EffectTypeInfo {
            requires_resource: true,
            resource_type: "nam".into(),
            ..Default::default()
        };
        ld.resource_slots.extend(crate::layouts::layout_resource_slots(&amp));
        ld.controls = vec![
            ("gain".into(), 8.0, 16.0, "knob".into()),
            ("__resource__:primary:0".into(), 0.0, 0.0, "dropdown".into()),
            ("__resource__:cab b:1".into(), 0.0, 0.0, "dropdown".into()),
        ];
        let out = designer_layout_json(&ld);
        assert!(out.get("scaling").is_none() && out.get("controlShadow").is_none() && out.get("blendId").is_none());
        assert_eq!(out["controls"][0]["style"]["labelPosition"], "top");
        assert_eq!(out["controls"][1]["bindingType"], "resource");
        assert_eq!(out["controls"][1]["resourceType"], "nam");
        assert!(out["controls"][1].get("exposedResourceId").is_none());
        assert_eq!(out["controls"][2]["exposedResourceId"], "cab b");
        assert_eq!(out["controls"][2]["resourceIndex"], 1);
        assert_eq!(out["controls"][2]["labelOverride"], "Cab B");
    }

    #[test]
    fn undo_brings_back_every_part_of_the_draft() {
        let mut ld = opened(&stored());
        ld.saved_json = Some(designer_layout_json(&ld));
        assert!(!draft_changed(&ld));
        let before = draft(&ld);
        ld.undo.push(before);
        ld.overlays.clear();
        ld.w = 300.0;
        assert!(draft_changed(&ld));
        step_ld_undo(&mut ld, false);
        assert!(!draft_changed(&ld));
        step_ld_undo(&mut ld, true);
        assert_eq!(ld.w, 300.0);
        assert!(ld.overlays.is_empty());
    }
}

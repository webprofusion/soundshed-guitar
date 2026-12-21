use super::*;

pub fn load_imported_layout_into_designer(s: &mut AppState, effect_type: &str, layout_id: &str, lv: serde_json::Value) {
    let et = if !effect_type.is_empty() {
        effect_type.to_string()
    } else {
        lv.get("effectType").and_then(|x| x.as_str()).unwrap_or("").to_string()
    };
    let bid = lv.get("blendId").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let lid = if !layout_id.is_empty() {
        layout_id.to_string()
    } else {
        lv.get("layoutId")
            .and_then(|x| x.as_str())
            .filter(|x| !x.is_empty())
            .map(String::from)
            .unwrap_or_else(|| {
                format!(
                    "layout-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(1)
                )
            })
    };
    let name = lv
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or(tr("common.importedLayout"))
        .to_string();
    let w = lv
        .get("dimensions")
        .and_then(|d| d.get("width"))
        .and_then(|x| x.as_f64())
        .unwrap_or(560.0) as f32;
    let h = lv
        .get("dimensions")
        .and_then(|d| d.get("height"))
        .and_then(|x| x.as_f64())
        .unwrap_or(300.0) as f32;
    let use_def = lv.get("useDefaultControls").and_then(|x| x.as_bool()).unwrap_or(false);
    let mut bg_hex = "#181B22".to_string();
    let mut bg_img = String::new();

    if let Some(bgs) = lv.get("backgrounds").and_then(|x| x.as_array()) {
        for b in bgs {
            match b.get("type").and_then(|x| x.as_str()).unwrap_or("") {
                "color" => {
                    if let Some(v) = b.get("value").and_then(|x| x.as_str())
                        && !v.is_empty()
                    {
                        bg_hex = v.to_string();
                    }
                }
                "image" => {
                    if let Some(v) = b.get("value").and_then(|x| x.as_str())
                        && !v.is_empty()
                        && bg_img.is_empty()
                    {
                        bg_img = v.to_string();
                    }
                }
                _ => {}
            }
        }
    }

    let mut controls = Vec::new();

    if let Some(arr) = lv.get("controls").and_then(|x| x.as_array()) {
        for c in arr {
            let pk = c.get("paramKey").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let kind = c.get("type").and_then(|x| x.as_str()).unwrap_or("knob").to_string();
            let x = c
                .get("position")
                .and_then(|p| p.get("x"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32;
            let y = c
                .get("position")
                .and_then(|p| p.get("y"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0) as f32;

            if !pk.is_empty() {
                controls.push((pk, x, y, kind));
            }
        }
    }

    // Persist immediately so imported layouts appear in library right away, and load into designer if open.
    if !et.is_empty() {
        let mut to_save = lv.clone();

        if let Some(obj) = to_save.as_object_mut() {
            obj.insert("effectType".into(), json!(et));
            obj.insert("layoutId".into(), json!(lid));
        }

        s.proto.save_effect_layout(&et, &bid, &lid, to_save);
    }

    if s.layout_designer.open {
        let parsed_layout = crate::layouts::parse_layout_library(&json!({
            "byEffectType": { "_": [{ "layoutId": lid, "layout": lv }] }
        }))
        .by_effect_type
        .remove("_")
        .and_then(|mut v| v.pop())
        .map(|e| e.layout);
        s.layout_designer.effect_type = et;
        s.layout_designer.blend_id = bid;
        s.layout_designer.id = lid;
        s.layout_designer.name = TextEdit::new(&name);
        s.layout_designer.w = w.clamp(200.0, 4096.0);
        s.layout_designer.h = h.clamp(150.0, 4096.0);
        s.layout_designer.use_default = use_def;
        s.layout_designer.bg_hex = TextEdit::new(&bg_hex);
        s.layout_designer.bg_grad = TextEdit::new(
            parsed_layout
                .as_ref()
                .and_then(|l| {
                    l.backgrounds
                        .iter()
                        .find(|b| b.bg_type == "gradient")
                        .map(|b| b.value.as_str())
                })
                .unwrap_or(""),
        );
        s.layout_designer.bg_image_id = bg_img;
        s.layout_designer.controls = controls;
        s.layout_designer.overlays = parsed_layout.as_ref().map(|l| l.overlays.clone()).unwrap_or_default();
        s.layout_designer.text_labels = parsed_layout
            .as_ref()
            .map(|l| l.text_labels.clone())
            .unwrap_or_default();
        s.layout_designer.undo.clear();
        s.layout_designer.redo.clear();
        s.layout_designer.base_json = Some(lv);
        s.layout_designer.selected_idx = None;
    }
}

pub(super) fn build_designer_layout_json(s: &AppState) -> serde_json::Value {
    // Patch onto original layout JSON when editing so overlays, textLabels, per-control styles,
    // knob/switch/slider images, shadows, scaling, and containerTheme are preserved losslessly.
    let mut root = s
        .layout_designer
        .base_json
        .clone()
        .filter(|v| v.is_object())
        .unwrap_or_else(|| {
            json!({
                "version": 1,
                "gridSize": 8,
                "overlays": [],
                "textLabels": [],
                "scaling": { "mode": "fit-width", "minScale": 0.5, "maxScale": 1.5 },
            })
        });

    let mut bgs: Vec<serde_json::Value> = root
        .get("backgrounds")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let hex_val = s.layout_designer.bg_hex.text.trim();

    if let Some(bg_c) = bgs
        .iter_mut()
        .find(|b| b.get("type").and_then(|x| x.as_str()) == Some("color"))
    {
        bg_c["value"] = json!(hex_val);
    } else if !hex_val.is_empty() {
        bgs.insert(
            0,
            json!({ "layerIndex": 0, "type": "color", "value": hex_val, "opacity": 1.0 }),
        );
    }

    let grad_val = s.layout_designer.bg_grad.text.trim();

    if !grad_val.is_empty() {
        if let Some(bg_g) = bgs
            .iter_mut()
            .find(|b| b.get("type").and_then(|x| x.as_str()) == Some("gradient"))
        {
            bg_g["value"] = json!(grad_val);
        } else {
            bgs.push(json!({ "layerIndex": bgs.len(), "type": "gradient", "value": grad_val, "opacity": 0.85 }));
        }
    } else {
        bgs.retain(|b| b.get("type").and_then(|x| x.as_str()) != Some("gradient"));
    }

    if !s.layout_designer.bg_image_id.is_empty() {
        if let Some(bg_i) = bgs
            .iter_mut()
            .find(|b| b.get("type").and_then(|x| x.as_str()) == Some("image"))
        {
            bg_i["value"] = json!(s.layout_designer.bg_image_id);
        } else {
            bgs.push(json!({
                "layerIndex": bgs.len(),
                "type": "image",
                "value": s.layout_designer.bg_image_id,
                "size": "cover",
                "opacity": 1.0,
            }));
        }
    } else {
        bgs.retain(|b| b.get("type").and_then(|x| x.as_str()) != Some("image"));
    }

    let existing_controls: Vec<serde_json::Value> = root
        .get("controls")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut used_existing = vec![false; existing_controls.len()];
    let mut controls: Vec<serde_json::Value> =
        s.layout_designer
            .controls
            .iter()
            .map(|(pk, x, y, kind)| {
                if let Some((idx, orig)) = existing_controls.iter().enumerate().find(|(i, c)| {
                    !used_existing[*i] && c.get("paramKey").and_then(|v| v.as_str()) == Some(pk.as_str())
                }) {
                    used_existing[idx] = true;
                    let mut patched = orig.clone();
                    patched["type"] = json!(kind);
                    patched["position"] = json!({ "x": *x, "y": *y });
                    patched
                } else if pk.starts_with("__resource__:") {
                    let rtype = pk.trim_start_matches("__resource__:");
                    json!({
                        "paramKey": pk,
                        "bindingType": "resource",
                        "type": "resource",
                        "resourceType": if rtype.is_empty() { "nam" } else { rtype },
                        "resourceIndex": 0,
                        "position": { "x": *x, "y": *y },
                        "size": { "width": 200, "height": 28 },
                        "style": { "labelPosition": "none", "showValue": false }
                    })
                } else {
                    json!({
                        "paramKey": pk,
                        "bindingType": "parameter",
                        "type": kind,
                        "position": { "x": *x, "y": *y },
                        "size": { "width": 52, "height": 52 },
                        "style": { "labelPosition": "bottom", "showValue": true }
                    })
                }
            })
            .collect();

    for (idx, orig) in existing_controls.into_iter().enumerate() {
        if !used_existing[idx] && orig.get("bindingType").and_then(|v| v.as_str()) == Some("resource") {
            controls.push(orig);
        }
    }

    let overlays_json: Vec<serde_json::Value> = s
        .layout_designer
        .overlays
        .iter()
        .map(|ov| {
            json!({
                "id": ov.id,
                "position": { "x": ov.x, "y": ov.y },
                "size": { "width": ov.width, "height": ov.height },
                "style": {
                    "visibilityMode": ov.visibility_mode,
                    "toggleBypassOnClick": ov.toggle_bypass_on_click,
                    "backgroundColor": ov.background_color,
                    "backgroundOpacity": ov.background_opacity,
                    "borderColor": ov.border_color,
                    "borderWidth": ov.border_width,
                    "borderRadius": ov.border_radius,
                    "imageId": ov.image_id,
                    "imageFit": ov.image_fit,
                }
            })
        })
        .collect();

    let labels_json: Vec<serde_json::Value> = s
        .layout_designer
        .text_labels
        .iter()
        .map(|tl| {
            json!({
                "id": tl.id,
                "text": tl.text,
                "position": { "x": tl.x, "y": tl.y },
                "fontSize": tl.font_size,
                "fontWeight": if tl.bold { "bold" } else { "normal" },
                "color": tl.color,
                "textAlign": tl.align,
            })
        })
        .collect();

    if let Some(obj) = root.as_object_mut() {
        obj.insert("effectType".into(), json!(s.layout_designer.effect_type));
        obj.insert("blendId".into(), json!(s.layout_designer.blend_id));
        obj.insert("layoutId".into(), json!(s.layout_designer.id));
        obj.insert("name".into(), json!(s.layout_designer.name.text.trim()));
        obj.insert(
            "dimensions".into(),
            json!({ "width": s.layout_designer.w, "height": s.layout_designer.h }),
        );
        obj.insert("useDefaultControls".into(), json!(s.layout_designer.use_default));
        obj.insert("backgrounds".into(), json!(bgs));
        obj.insert("controls".into(), json!(controls));
        obj.insert("overlays".into(), json!(overlays_json));
        obj.insert("textLabels".into(), json!(labels_json));
        let mut shadow_obj = obj
            .get("controlShadow")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_else(|| {
                let mut m = serde_json::Map::new();
                m.insert("offsetY".into(), json!(4));
                m.insert("blur".into(), json!(8));
                m.insert("color".into(), json!("#000000"));
                m.insert("opacity".into(), json!(0.45));
                m
            });
        shadow_obj.insert("enabled".into(), json!(s.layout_designer.shadow_enabled));
        obj.insert("controlShadow".into(), serde_json::Value::Object(shadow_obj));

        let mut scaling_obj = obj
            .get("scaling")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_else(|| {
                let mut m = serde_json::Map::new();
                m.insert("minScale".into(), json!(0.5));
                m.insert("maxScale".into(), json!(1.5));
                m.insert("align".into(), json!("center"));
                m
            });
        scaling_obj.insert("mode".into(), json!(s.layout_designer.scaling_mode));
        obj.insert("scaling".into(), serde_json::Value::Object(scaling_obj));
    }

    root
}

pub(super) fn push_ld_undo(s: &mut AppState) {
    s.layout_designer.undo.push(s.layout_designer.controls.clone());

    if s.layout_designer.undo.len() > 40 {
        s.layout_designer.undo.remove(0);
    }

    s.layout_designer.redo.clear();
}

use super::*;

/// Opens the NAM Blend Editor with clean columns, try-blend state, and cleared validation/level banners.
pub fn open_blend_editor(s: &mut AppState, draft: BlendDefinition) {
    let mut cols: Vec<String> = Vec::new();

    for m in &draft.model_mappings {
        for k in m.parameters.keys() {
            if !cols.contains(k) {
                cols.push(k.clone());
            }
        }
    }

    if cols.is_empty() {
        cols.push("gain".to_string());
    }

    s.blend_editor.name = TextEdit::new(&draft.name);
    s.blend_editor.draft = draft;
    s.blend_editor.columns = cols;
    s.blend_editor.try_active = false;
    s.blend_editor.try_values.clear();
    s.blend_editor.search = TextEdit::new("");
    s.client.ext.blend_tool_result = None;
    s.blend_editor.open = true;
}

pub fn request_close_blend_editor(s: &mut AppState) {
    let dirty = !s.blend_editor.draft.model_mappings.is_empty()
        || s.blend_editor.name.text.trim() != s.blend_editor.draft.name.trim();

    if dirty {
        s.ask_confirm(
            tr("common.unsavedChanges"),
            tr("common.discardUnsavedChanges"),
            tr("common.discard"),
            crate::app_state::ConfirmAction::DiscardBlendEditor,
        );
    } else {
        s.blend_editor.open = false;
    }
}

pub fn request_close_composite_editor(s: &mut AppState) {
    let dirty = !s.composite_editor.name.text.trim().is_empty()
        || !s.composite_editor.params.is_empty()
        || !s.composite_editor.resources.is_empty();

    if dirty {
        s.ask_confirm(
            tr("common.unsavedChanges"),
            tr("common.discardUnsavedChanges"),
            tr("common.discard"),
            crate::app_state::ConfirmAction::DiscardCompositeEditor,
        );
    } else {
        s.composite_editor.open = false;
    }
}

pub fn request_close_layout_designer(s: &mut AppState) {
    if s.layout_designer.saving {
        return;
    }

    if !s.layout_designer.undo.is_empty() {
        s.ask_confirm(
            tr("common.unsavedChanges"),
            tr("layouts.closeTheLayoutDesignerAnd"),
            tr("common.discard"),
            crate::app_state::ConfirmAction::DiscardLayoutDesigner,
        );
    } else {
        s.layout_designer.open = false;
    }
}

/// Resets Layout Designer controls back to default grid while preserving layout ID, `base_json`,
/// and pushing the previous arrangement onto the undo stack.
pub fn reset_layout_designer_in_place(s: &mut AppState) {
    push_ld_undo(s);
    s.layout_designer.controls.clear();
    s.layout_designer.selected_idx = None;
    let et = s.layout_designer.effect_type.clone();

    if let Some(info) = s.client.find_effect_type(&et) {
        let mut next = Vec::new();

        for (i, p) in info.parameters.iter().filter(|p| !p.advanced).take(10).enumerate() {
            let col_i = (i % 5) as f32;
            let row_i = (i / 5) as f32;
            let kind = if crate::model::is_switch_param(p) {
                "toggle"
            } else if crate::model::is_enum_param(p) {
                "dropdown"
            } else {
                "knob"
            };
            next.push((
                p.key.clone(),
                40.0 + col_i * 96.0,
                56.0 + row_i * 108.0,
                kind.to_string(),
            ));
        }

        s.layout_designer.controls = next;
    }
}

/// Opens the Custom Layout Designer pre-populated for an effect type (optionally loading an existing layout).
pub fn open_layout_designer_for(
    s: &mut AppState,
    effect_type: &str,
    blend_id: &str,
    layout_id: &str,
    default_name: &str,
) {
    s.layout_designer.effect_type = effect_type.to_string();
    s.layout_designer.blend_id = blend_id.to_string();
    s.layout_designer.selected_idx = None;

    let lk = if blend_id.is_empty() {
        effect_type.to_lowercase()
    } else {
        format!("{}::{}", effect_type.to_lowercase(), blend_id.to_lowercase())
    };
    s.layout_designer.undo.clear();
    s.layout_designer.redo.clear();

    if !layout_id.is_empty()
        && let Some(entry) = s
            .client
            .ext
            .layout_library
            .by_effect_type
            .get(&lk)
            .or_else(|| {
                s.client
                    .ext
                    .layout_library
                    .by_effect_type
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&lk))
                    .map(|(_, v)| v)
            })
            .and_then(|v| v.iter().find(|e| e.layout.layout_id == layout_id))
    {
        let l = &entry.layout;
        s.layout_designer.id = if entry.is_factory {
            format!("{}-copy", l.layout_id)
        } else {
            l.layout_id.clone()
        };
        s.layout_designer.name = TextEdit::new(&if entry.is_factory {
            tr_args("common.copy", &[("forkedFrom", &l.name)])
        } else {
            l.name.clone()
        });
        s.layout_designer.w = l.width.clamp(280.0, 900.0);
        s.layout_designer.h = l.height.clamp(180.0, 520.0);
        s.layout_designer.use_default = l.use_default_controls;
        s.layout_designer.bg_image_id = l
            .backgrounds
            .iter()
            .find_map(|b| {
                if b.bg_type == "image" && !b.value.is_empty() {
                    Some(b.value.clone())
                } else {
                    None
                }
            })
            .unwrap_or_default();
        s.layout_designer.bg_hex = TextEdit::new(
            l.backgrounds
                .iter()
                .find_map(|b| {
                    if b.bg_type == "color" && !b.value.is_empty() {
                        Some(b.value.as_str())
                    } else {
                        None
                    }
                })
                .unwrap_or("#181B22"),
        );
        s.layout_designer.bg_grad = TextEdit::new(
            l.backgrounds
                .iter()
                .find_map(|b| {
                    if b.bg_type == "gradient" && !b.value.is_empty() {
                        Some(b.value.as_str())
                    } else {
                        None
                    }
                })
                .unwrap_or(""),
        );
        s.layout_designer.controls = l
            .controls
            .iter()
            .map(|c| (c.param_key.clone(), c.x, c.y, c.control_type.clone()))
            .collect();
        s.layout_designer.overlays = l.overlays.clone();
        s.layout_designer.text_labels = l.text_labels.clone();
        s.layout_designer.shadow_enabled = l.control_shadow.as_ref().is_some_and(|sh| sh.enabled);
        s.layout_designer.scaling_mode = l.scaling.mode.clone();
        s.layout_designer.preview = false;
        s.layout_designer.zoom = 1.0;
        s.layout_designer.selected_kind = "control".to_string();
        s.layout_designer.img_picker_open = false;
        s.layout_designer.saving = false;
        s.layout_designer.save_error.clear();
        s.layout_designer.base_json = if l.raw_json.is_object() {
            Some(l.raw_json.clone())
        } else {
            None
        };
        s.layout_designer.open = true;
        s.proto.request_layout_images();
        return;
    }

    s.layout_designer.base_json = None;

    s.layout_designer.id = format!(
        "layout-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1)
    );
    s.layout_designer.name = TextEdit::new(default_name);
    s.layout_designer.w = 560.0;
    s.layout_designer.h = 300.0;
    s.layout_designer.bg_hex = TextEdit::new("#181B22");
    s.layout_designer.bg_grad = TextEdit::new("");
    s.layout_designer.bg_image_id.clear();
    s.layout_designer.use_default = false;
    s.layout_designer.preview = false;
    s.layout_designer.zoom = 1.0;
    s.layout_designer.shadow_enabled = false;
    s.layout_designer.scaling_mode = "fit-width".to_string();
    s.layout_designer.controls.clear();
    s.layout_designer.overlays.clear();
    s.layout_designer.text_labels.clear();
    s.layout_designer.selected_kind = "control".to_string();
    s.layout_designer.img_picker_open = false;
    s.layout_designer.saving = false;
    s.layout_designer.save_error.clear();

    if let Some(info) = s.client.find_effect_type(effect_type) {
        for (i, p) in info.parameters.iter().filter(|p| !p.advanced).take(10).enumerate() {
            let col_i = (i % 5) as f32;
            let row_i = (i / 5) as f32;
            let kind = if crate::model::is_switch_param(p) {
                "toggle"
            } else if crate::model::is_enum_param(p) {
                "dropdown"
            } else {
                "knob"
            };
            s.layout_designer.controls.push((
                p.key.clone(),
                48.0 + col_i * 102.0,
                54.0 + row_i * 114.0,
                kind.to_string(),
            ));
        }
    }

    s.layout_designer.open = true;
    s.proto.request_layout_images();
}

/// Opens the Composite Effect Editor modal seeded from the active preset's nodes & parameters.
pub fn open_composite_editor_for_active(s: &mut AppState, existing_id: &str) {
    s.composite_editor.id = existing_id.to_string();

    if let Some(comp) = s.client.ext.composites.iter().find(|c| c.id == existing_id).cloned() {
        s.composite_editor.name = TextEdit::new(&comp.name);
        s.composite_editor.category = comp.category;
        s.composite_editor.desc = TextEdit::new(&comp.description);
        s.composite_editor.author = TextEdit::new(&comp.author);
        s.composite_editor.tags = TextEdit::new(comp.tags.join(", "));
        s.composite_editor.params = comp.exposed_params;
        s.composite_editor.resources = comp.exposed_resources;
    } else if let Some(p) = s.client.active_preset.as_ref().filter(|p| {
        p.raw
            .as_ref()
            .and_then(|r| r.get("composite"))
            .is_some_and(|c| c.is_object())
    }) {
        let comp_obj = p.raw.as_ref().and_then(|r| r.get("composite"));
        let cat = comp_obj
            .and_then(|c| c.get("effectCategory"))
            .and_then(|v| v.as_str())
            .filter(|v| !v.is_empty())
            .unwrap_or(if p.category.is_empty() { "channel" } else { &p.category });
        let author = p
            .raw
            .as_ref()
            .and_then(|r| r.get("author"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        s.composite_editor.name = TextEdit::new(&p.name);
        s.composite_editor.category = cat.to_string();
        s.composite_editor.desc = TextEdit::new(&p.description);
        s.composite_editor.author = TextEdit::new(author);
        s.composite_editor.tags = TextEdit::new(p.tags.join(", "));
        s.composite_editor.params = comp_obj
            .and_then(|c| c.get("exposedParams"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| {
                        let o = v.as_object()?;
                        Some(crate::model_ext::CompositeExposedParam {
                            param_id: o.get("paramId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            display_name: o.get("displayName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            node_id: o.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            node_param_key: o.get("nodeParamKey").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            min_value: o.get("minValue").and_then(|x| x.as_f64()),
                            max_value: o.get("maxValue").and_then(|x| x.as_f64()),
                            default_value: o.get("defaultValue").and_then(|x| x.as_f64()),
                            unit: o.get("unit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            curve: o
                                .get("curve")
                                .or_else(|| o.get("taper"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("linear")
                                .to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        s.composite_editor.resources = comp_obj
            .and_then(|c| c.get("exposedResources"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| {
                        let o = v.as_object()?;
                        Some(crate::model_ext::CompositeExposedResource {
                            resource_id: o.get("resourceId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            display_name: o.get("displayName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            node_id: o.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            resource_type: o
                                .get("resourceType")
                                .and_then(|x| x.as_str())
                                .unwrap_or("nam")
                                .to_string(),
                            resource_index: o
                                .get("resourceIndex")
                                .or_else(|| o.get("slotIndex"))
                                .and_then(|x| x.as_i64())
                                .unwrap_or(0) as i32,
                            allow_browse_file: o.get("allowBrowseFile").and_then(|x| x.as_bool()).unwrap_or(false),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
    } else {
        let title = s.client.preset_title();
        s.composite_editor.name = TextEdit::new(tr_args("common.composite", &[("name", &title)]));
        s.composite_editor.category = "channel".to_string();
        s.composite_editor.desc = TextEdit::new("");
        s.composite_editor.author = TextEdit::new("");
        s.composite_editor.tags = TextEdit::new("");
        s.composite_editor.params.clear();
        s.composite_editor.resources.clear();
    }

    s.composite_editor.selected_param = None;
    s.composite_editor.selected_res = None;
    s.composite_editor.open = true;
}

// ── 1. NAM Blend Editor Modal ──────────────────────────────────────────────────

pub(super) fn auto_parse_param_tokens(name: &str) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    let tokens = [
        ("gain", &["gain", "g"][..]),
        ("drive", &["drive", "drv", "d"][..]),
        ("bass", &["bass", "b"][..]),
        ("middle", &["middle", "mid", "m"][..]),
        ("treble", &["treble", "treb", "t"][..]),
        ("presence", &["presence", "pres", "p"][..]),
        ("level", &["level", "lvl", "vol", "v"][..]),
    ];
    let lower = name.to_lowercase();

    for word in lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '.') {
        for (pk, prefixes) in &tokens {
            for pref in *prefixes {
                if let Some(rest) = word.strip_prefix(pref)
                    && !rest.is_empty()
                    && rest.chars().all(|c| c.is_ascii_digit() || c == '.')
                    && let Ok(num) = rest.parse::<f64>()
                    && (0.0..=10.0).contains(&num)
                {
                    out.push(((*pk).to_string(), (num / 10.0).clamp(0.0, 1.0)));
                }
            }
        }
    }

    out
}

pub(super) fn detect_voicing_groups(
    mappings: &[BlendModelMapping],
) -> std::collections::BTreeMap<String, Vec<BlendModelMapping>> {
    let keywords = [
        "clean", "crunch", "lead", "high", "low", "bright", "dark", "rhythm", "od", "boost",
    ];
    let mut groups: std::collections::BTreeMap<String, Vec<BlendModelMapping>> = std::collections::BTreeMap::new();

    for m in mappings {
        let lower = m.name.to_lowercase();
        let found = keywords
            .iter()
            .find(|&&kw| lower.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == kw))
            .copied()
            .unwrap_or("default");
        groups.entry(found.to_string()).or_default().push(m.clone());
    }

    groups
}

pub(super) fn export_blend_as_namz(s: &mut AppState) {
    let mut b = s.blend_editor.draft.clone();
    b.name = s.blend_editor.name.text.trim().to_string();

    if b.name.is_empty() {
        b.name = "blend".to_string();
    }

    let mut res_meta = Vec::new();
    let mut res_files: Vec<(String, Vec<u8>)> = Vec::new();

    for m in &b.model_mappings {
        if let Some(lr) = s.client.find_library_resource("nam", &m.resource_id) {
            let fname = std::path::Path::new(&lr.file_path)
                .file_name()
                .and_then(|x| x.to_str())
                .unwrap_or("model.nam")
                .to_string();
            res_meta.push(json!({
                "id": lr.id,
                "name": lr.name,
                "fileName": fname,
                "hash": lr.content_hash,
                "category": lr.category,
            }));

            if !lr.file_path.is_empty()
                && let Ok(bytes) = std::fs::read(&lr.file_path)
            {
                res_files.push((format!("resources/{fname}"), bytes));
            }
        }
    }

    let mappings_json: Vec<serde_json::Value> = b
        .model_mappings
        .iter()
        .map(|m| {
            json!({
                "resourceId": m.resource_id,
                "name": m.name,
                "parameterId": m.parameter_id,
                "parameterValue": m.parameter_value,
                "parameters": m.parameters,
                "levelTrimDb": m.level_trim_db,
            })
        })
        .collect();
    let doc = json!({
        "formatVersion": 1,
        "blend": {
            "id": b.id,
            "name": b.name,
            "mode": b.mode,
            "axis": b.axis,
            "modelMappings": mappings_json,
        },
        "resources": res_meta,
    });
    let doc_bytes = serde_json::to_vec_pretty(&doc).unwrap_or_default();
    let mut entries: Vec<(&str, &[u8])> = Vec::with_capacity(1 + res_files.len());
    entries.push(("blend.json", &doc_bytes));

    for (p, data) in &res_files {
        entries.push((p.as_str(), data.as_slice()));
    }

    let zip_bytes = crate::protocol_ext::write_namz_archive(&entries);
    let safe_name: String = b
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    s.proto.save_blend_archive(&format!("{safe_name}.namz"), &zip_bytes);
}

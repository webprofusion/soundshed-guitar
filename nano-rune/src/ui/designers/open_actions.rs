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

    if draft_changed(&s.layout_designer) {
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
    s.layout_designer.selected_idx = None;
    s.layout_designer.controls = default_control_grid(s, [40.0, 56.0], [96.0, 108.0]);
}

/// The effect's first ten main parameters in rows of five.
fn default_control_grid(s: &AppState, from: [f32; 2], step: [f32; 2]) -> Vec<(String, f32, f32, String)> {
    let Some(info) = s.client.find_effect_type(&s.layout_designer.effect_type) else {
        return Vec::new();
    };
    info.parameters
        .iter()
        .filter(|p| !p.advanced)
        .take(10)
        .enumerate()
        .map(|(i, p)| {
            let kind = if crate::model::is_switch_param(p) {
                "toggle"
            } else {
                "knob"
            };
            (
                p.key.clone(),
                from[0] + (i % 5) as f32 * step[0],
                from[1] + (i / 5) as f32 * step[1],
                kind.to_string(),
            )
        })
        .collect()
}

/// `name` as a copy's name, apart from every name in `taken` (`duplicateLayout`): "X (copy)",
/// "X (copy 2)".
fn copy_name(name: &str, taken: &[String]) -> String {
    let trimmed = name.trim();
    let base = trimmed
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once("(copy"))
        .filter(|(_, n)| n.is_empty() || (n.starts_with(' ') && n[1..].bytes().all(|b| b.is_ascii_digit())))
        .map(|(b, _)| b.trim())
        .unwrap_or(trimmed);
    let base = if base.is_empty() { tr("common.layout") } else { base };
    let mut out = tr_args("common.copy", &[("forkedFrom", &base)]);
    let mut n = 2;

    while taken.iter().any(|t| t.trim() == out) {
        out = tr_args("layouts.copy", &[("base", &base), ("value", &n)]);
        n += 1;
    }

    out
}

/// A copy's name for the draft in the designer, apart from the effect's other layouts.
pub(super) fn draft_copy_name(s: &AppState) -> String {
    let et = s.layout_designer.effect_type.to_lowercase();
    let taken: Vec<String> = s
        .client
        .ext
        .layout_library
        .by_effect_type
        .iter()
        .filter(|(key, _)| key.split("::").next() == Some(et.as_str()))
        .flat_map(|(_, entries)| entries.iter().map(|e| e.layout.name.clone()))
        .collect();
    copy_name(&s.layout_designer.name.text, &taken)
}

/// Opens the layout designer on an effect's layout, or on a new one when `layout_id` is empty or
/// unknown. A factory layout opens as a copy, as it cannot be changed.
pub fn open_layout_designer_for(
    s: &mut AppState,
    effect_type: &str,
    blend_id: &str,
    layout_id: &str,
    default_name: &str,
) {
    open_layout_designer(s, effect_type, blend_id, layout_id, default_name, false);
}

/// Opens the layout designer on a copy of a layout.
pub fn open_layout_copy(s: &mut AppState, effect_type: &str, blend_id: &str, layout_id: &str) {
    open_layout_designer(s, effect_type, blend_id, layout_id, "", true);
}

fn open_layout_designer(
    s: &mut AppState,
    effect_type: &str,
    blend_id: &str,
    layout_id: &str,
    default_name: &str,
    as_copy: bool,
) {
    // Under the blend first, then the effect: a blend can show either's layouts.
    let et = effect_type.to_lowercase();
    let keys = [format!("{et}::{}", blend_id.to_lowercase()), et];
    let entry = keys
        .iter()
        .filter(|_| !layout_id.is_empty())
        .filter_map(|k| s.client.ext.layout_library.by_effect_type.get(k))
        .flatten()
        .find(|e| e.layout_id == layout_id)
        .cloned();
    s.layout_designer.undo.clear();
    s.layout_designer.redo.clear();

    if let Some(entry) = entry {
        load_layout_into(&mut s.layout_designer, &entry.layout);

        if s.layout_designer.effect_type.is_empty() {
            s.layout_designer.effect_type = effect_type.to_string();
        }

        if as_copy || entry.is_factory {
            s.layout_designer.id = crate::layout_rules::new_id("layout");
            s.layout_designer.name = TextEdit::new(&draft_copy_name(s));

            if let Some(obj) = s.layout_designer.base_json.as_mut().and_then(|v| v.as_object_mut()) {
                obj.insert("createdAt".into(), json!(crate::layout_rules::iso_now()));
                obj.remove("modifiedAt");
            }
        }
    } else {
        s.layout_designer.base_json = None;
        s.layout_designer.effect_type = effect_type.to_string();
        s.layout_designer.blend_id = blend_id.to_string();
        s.layout_designer.id = crate::layout_rules::new_id("layout");
        s.layout_designer.name = TextEdit::new(default_name);
        s.layout_designer.w = 560.0;
        s.layout_designer.h = 300.0;
        s.layout_designer.bg_hex = TextEdit::new("#181B22");
        s.layout_designer.bg_grad = TextEdit::new("");
        s.layout_designer.bg_image_id.clear();
        s.layout_designer.use_default = false;
        s.layout_designer.shadow_enabled = false;
        s.layout_designer.scaling_mode = "fit-width".to_string();
        s.layout_designer.overlays.clear();
        s.layout_designer.text_labels.clear();
        s.layout_designer.selected_kind = "control".to_string();
        s.layout_designer.selected_idx = None;
        s.layout_designer.controls = default_control_grid(s, [48.0, 54.0], [102.0, 114.0]);
    }

    s.layout_designer.resource_slots = s
        .client
        .find_effect_type(&s.layout_designer.effect_type)
        .map(crate::layouts::layout_resource_slots)
        .unwrap_or_default();
    s.layout_designer.saved_json = Some(designer_layout_json(&s.layout_designer));
    s.layout_designer.preview = false;
    s.layout_designer.zoom = 1.0;
    s.layout_designer.img_picker_open = false;
    s.layout_designer.saving = false;
    s.layout_designer.save_error.clear();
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

#[cfg(test)]
mod tests {
    use super::copy_name;

    #[test]
    fn a_copy_of_a_copy_counts_up_instead_of_nesting() {
        let first = copy_name("Crow", &[]);
        assert_ne!(first, "Crow");
        let second = copy_name("Crow", &[first.clone()]);
        assert_ne!(second, first);
        assert_eq!(copy_name(&first, &["Crow".into(), first.clone()]), second);
        assert_eq!(
            copy_name(&second, &[first.clone(), second.clone()])
                .matches("(copy")
                .count(),
            1
        );
    }
}

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layouts::{LayoutOverlay, LayoutTextLabel};
use crate::model::Page;
use crate::model_ext::{BlendDefinition, BlendModelMapping, CompositeExposedParam, CompositeExposedResource};
use crate::text_field::TextEdit;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, icon_or_narrow, narrow_icon};
use crate::ui::widgets::{ButtonLook, h_slider, icon_el, skinned_button, toggle_switch};
use crate::ui_shared;
use rune::{Color, Cursor, Drag, El, Phase, ScrollSpec, SurfaceFit, Tx, col, el, row, spacer, text, text_input};
use serde_json::json;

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

    s.blend_editor_name = TextEdit::new(&draft.name);
    s.blend_editor_draft = draft;
    s.blend_editor_columns = cols;
    s.blend_editor_try_active = false;
    s.blend_editor_try_values.clear();
    s.blend_editor_search = TextEdit::new("");
    s.client.ext.blend_tool_result = None;
    s.blend_editor_open = true;
}

pub fn request_close_blend_editor(s: &mut AppState) {
    let dirty = !s.blend_editor_draft.model_mappings.is_empty()
        || s.blend_editor_name.text.trim() != s.blend_editor_draft.name.trim();

    if dirty {
        s.ask_confirm(
            tr("common.unsavedChanges"),
            tr("common.discardUnsavedChanges"),
            tr("common.discard"),
            crate::app_state::ConfirmAction::DiscardBlendEditor,
        );
    } else {
        s.blend_editor_open = false;
    }
}

pub fn request_close_composite_editor(s: &mut AppState) {
    let dirty = !s.composite_editor_name.text.trim().is_empty()
        || !s.composite_editor_params.is_empty()
        || !s.composite_editor_resources.is_empty();

    if dirty {
        s.ask_confirm(
            tr("common.unsavedChanges"),
            tr("common.discardUnsavedChanges"),
            tr("common.discard"),
            crate::app_state::ConfirmAction::DiscardCompositeEditor,
        );
    } else {
        s.composite_editor_open = false;
    }
}

pub fn request_close_layout_designer(s: &mut AppState) {
    if s.layout_designer_saving {
        return;
    }

    if !s.layout_designer_undo.is_empty() {
        s.ask_confirm(
            tr("common.unsavedChanges"),
            tr("layouts.closeTheLayoutDesignerAnd"),
            tr("common.discard"),
            crate::app_state::ConfirmAction::DiscardLayoutDesigner,
        );
    } else {
        s.layout_designer_open = false;
    }
}

/// Resets Layout Designer controls back to default grid while preserving layout ID, `base_json`,
/// and pushing the previous arrangement onto the undo stack.
pub fn reset_layout_designer_in_place(s: &mut AppState) {
    push_ld_undo(s);
    s.layout_designer_controls.clear();
    s.layout_designer_selected_idx = None;
    let et = s.layout_designer_effect_type.clone();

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

        s.layout_designer_controls = next;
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
    s.layout_designer_effect_type = effect_type.to_string();
    s.layout_designer_blend_id = blend_id.to_string();
    s.layout_designer_selected_idx = None;

    let lk = if blend_id.is_empty() {
        effect_type.to_lowercase()
    } else {
        format!("{}::{}", effect_type.to_lowercase(), blend_id.to_lowercase())
    };
    s.layout_designer_undo.clear();
    s.layout_designer_redo.clear();

    if !layout_id.is_empty() {
        if let Some(entry) = s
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
            s.layout_designer_id = if entry.is_factory {
                format!("{}-copy", l.layout_id)
            } else {
                l.layout_id.clone()
            };
            s.layout_designer_name = TextEdit::new(&if entry.is_factory {
                tr_args("common.copy", &[("forkedFrom", &l.name)])
            } else {
                l.name.clone()
            });
            s.layout_designer_w = l.width.clamp(280.0, 900.0);
            s.layout_designer_h = l.height.clamp(180.0, 520.0);
            s.layout_designer_use_default = l.use_default_controls;
            s.layout_designer_bg_image_id = l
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
            s.layout_designer_bg_hex = TextEdit::new(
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
            s.layout_designer_bg_grad = TextEdit::new(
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
            s.layout_designer_controls = l
                .controls
                .iter()
                .map(|c| (c.param_key.clone(), c.x, c.y, c.control_type.clone()))
                .collect();
            s.layout_designer_overlays = l.overlays.clone();
            s.layout_designer_text_labels = l.text_labels.clone();
            s.layout_designer_shadow_enabled = l.control_shadow.as_ref().is_some_and(|sh| sh.enabled);
            s.layout_designer_scaling_mode = l.scaling.mode.clone();
            s.layout_designer_preview = false;
            s.layout_designer_zoom = 1.0;
            s.layout_designer_selected_kind = "control".to_string();
            s.layout_designer_img_picker_open = false;
            s.layout_designer_saving = false;
            s.layout_designer_save_error.clear();
            s.layout_designer_base_json = if l.raw_json.is_object() {
                Some(l.raw_json.clone())
            } else {
                None
            };
            s.layout_designer_open = true;
            s.proto.send("requestLayoutImages", json!({}));
            return;
        }
    }

    s.layout_designer_base_json = None;

    s.layout_designer_id = format!(
        "layout-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1)
    );
    s.layout_designer_name = TextEdit::new(default_name);
    s.layout_designer_w = 560.0;
    s.layout_designer_h = 300.0;
    s.layout_designer_bg_hex = TextEdit::new("#181B22");
    s.layout_designer_bg_grad = TextEdit::new("");
    s.layout_designer_bg_image_id.clear();
    s.layout_designer_use_default = false;
    s.layout_designer_preview = false;
    s.layout_designer_zoom = 1.0;
    s.layout_designer_shadow_enabled = false;
    s.layout_designer_scaling_mode = "fit-width".to_string();
    s.layout_designer_controls.clear();
    s.layout_designer_overlays.clear();
    s.layout_designer_text_labels.clear();
    s.layout_designer_selected_kind = "control".to_string();
    s.layout_designer_img_picker_open = false;
    s.layout_designer_saving = false;
    s.layout_designer_save_error.clear();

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
            s.layout_designer_controls.push((
                p.key.clone(),
                48.0 + col_i * 102.0,
                54.0 + row_i * 114.0,
                kind.to_string(),
            ));
        }
    }

    s.layout_designer_open = true;
    s.proto.send("requestLayoutImages", json!({}));
}

/// Opens the Composite Effect Editor modal seeded from the active preset's nodes & parameters.
pub fn open_composite_editor_for_active(s: &mut AppState, existing_id: &str) {
    s.composite_editor_id = existing_id.to_string();

    if let Some(comp) = s.client.ext.composites.iter().find(|c| c.id == existing_id).cloned() {
        s.composite_editor_name = TextEdit::new(&comp.name);
        s.composite_editor_category = comp.category;
        s.composite_editor_desc = TextEdit::new(&comp.description);
        s.composite_editor_author = TextEdit::new(&comp.author);
        s.composite_editor_tags = TextEdit::new(&comp.tags.join(", "));
        s.composite_editor_params = comp.exposed_params;
        s.composite_editor_resources = comp.exposed_resources;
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
        s.composite_editor_name = TextEdit::new(&p.name);
        s.composite_editor_category = cat.to_string();
        s.composite_editor_desc = TextEdit::new(&p.description);
        s.composite_editor_author = TextEdit::new(author);
        s.composite_editor_tags = TextEdit::new(&p.tags.join(", "));
        s.composite_editor_params = comp_obj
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
        s.composite_editor_resources = comp_obj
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
        s.composite_editor_name = TextEdit::new(&tr_args("common.composite", &[("name", &title)]));
        s.composite_editor_category = "channel".to_string();
        s.composite_editor_desc = TextEdit::new("");
        s.composite_editor_author = TextEdit::new("");
        s.composite_editor_tags = TextEdit::new("");
        s.composite_editor_params.clear();
        s.composite_editor_resources.clear();
    }

    s.composite_editor_selected_param = None;
    s.composite_editor_selected_res = None;
    s.composite_editor_open = true;
}

// ── 1. NAM Blend Editor Modal ──────────────────────────────────────────────────

fn auto_parse_param_tokens(name: &str) -> Vec<(String, f64)> {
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
                if let Some(rest) = word.strip_prefix(pref) {
                    if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == '.') {
                        if let Ok(num) = rest.parse::<f64>() {
                            if (0.0..=10.0).contains(&num) {
                                out.push(((*pk).to_string(), (num / 10.0).clamp(0.0, 1.0)));
                            }
                        }
                    }
                }
            }
        }
    }

    out
}

fn detect_voicing_groups(mappings: &[BlendModelMapping]) -> std::collections::BTreeMap<String, Vec<BlendModelMapping>> {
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

fn export_blend_as_namz(s: &mut AppState) {
    let mut b = s.blend_editor_draft.clone();
    b.name = s.blend_editor_name.text.trim().to_string();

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

            if !lr.file_path.is_empty() {
                if let Ok(bytes) = std::fs::read(&lr.file_path) {
                    res_files.push((format!("resources/{fname}"), bytes));
                }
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

pub fn build_blend_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.blend_editor_open {
        return el();
    }

    let draft = &s.blend_editor_draft;
    let is_sweep = draft.axis.eq_ignore_ascii_case("sweep");

    // Columns active in the multi-column matrix table
    let mut cols: Vec<String> = if is_sweep {
        vec!["blend".to_string()]
    } else {
        let mut c = s.blend_editor_columns.clone();

        for m in &draft.model_mappings {
            for k in m.parameters.keys() {
                if !c.contains(k) {
                    c.push(k.clone());
                }
            }
        }

        if c.is_empty() {
            c.push("gain".to_string());
        }

        c
    };

    if cols.len() > 6 {
        cols.truncate(6);
    }

    let mut axis_row = row().w_full().gap(4.0).center_y().flex_wrap().child(
        text(if is_sweep {
            tr("app.sweepOrder")
        } else {
            tr("app.columns")
        })
        .font(theme.ui_font(9.0, 700.0).tracking(0.6))
        .color(theme.modal_text_muted()),
    );

    if !is_sweep {
        for spec in ui_shared::BLEND_PARAM_SPECS {
            let ax = spec.id.to_string();
            let on = cols.contains(&ax);
            let cols_snap = cols.clone();
            axis_row = axis_row.child(skinned_button(
                &format!("be/ax/{ax}"),
                theme,
                &s.assets,
                if on { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some(&if on {
                    format!("{} ×", spec.label)
                } else {
                    format!("+ {}", spec.label)
                }),
                None,
                20.0,
                9.0,
                false,
                move |s| {
                    if on {
                        if cols_snap.len() > 1 {
                            s.blend_editor_columns = cols_snap.iter().filter(|x| *x != &ax).cloned().collect();

                            for mm in &mut s.blend_editor_draft.model_mappings {
                                mm.parameters.remove(&ax);
                            }
                        }
                    } else {
                        if !s.blend_editor_columns.contains(&ax) {
                            s.blend_editor_columns.push(ax.clone());
                        }

                        s.blend_new_param_key = ax.clone();

                        for mm in &mut s.blend_editor_draft.model_mappings {
                            mm.parameters.entry(ax.clone()).or_insert(0.5);
                        }
                    }
                },
            ));
        }
    } else {
        axis_row = axis_row.child(
            text(tr("app.modelsAreInterpolatedInTop"))
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap(),
        );
    }

    // Inline live warnings + Split by voicing detection
    let mut inline_warns: Vec<String> = Vec::new();

    if draft.model_mappings.len() < 2 {
        inline_warns.push(tr("app.addAtLeast2Models").to_string());
    }

    if !is_sweep && draft.model_mappings.len() >= 2 {
        let mut seen_coords: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut dup_found = false;

        for m in &draft.model_mappings {
            let key: String = cols
                .iter()
                .map(|c| format!("{:.2}", m.parameters.get(c).copied().unwrap_or(m.parameter_value)))
                .collect::<Vec<_>>()
                .join("|");

            if !seen_coords.insert(key) {
                dup_found = true;
            }
        }

        if dup_found {
            inline_warns.push(tr("app.twoOrMoreModelsShare").to_string());
        }
    }

    let voicing_groups = detect_voicing_groups(&draft.model_mappings);
    let can_split_voicing = voicing_groups.len() >= 2 && voicing_groups.values().filter(|v| v.len() >= 2).count() >= 1;

    // Matrix header + per-model rows
    let mapping_len = draft.model_mappings.len();
    let mut header_r = row().w_full().px(8.0).py(3.0).gap(6.0).center_y().child(
        text(tr_upper("common.model"))
            .font(theme.ui_font(8.5, 700.0))
            .color(theme.modal_text_muted())
            .grow(1.0),
    );

    for c_key in &cols {
        header_r = header_r.child(
            text(c_key.to_uppercase())
                .font(theme.ui_font(8.5, 700.0))
                .color(theme.accent())
                .w(78.0),
        );
    }

    header_r = header_r
        .child(
            text(tr("app.trimDb"))
                .font(theme.ui_font(8.5, 700.0))
                .color(theme.modal_text_muted())
                .w(86.0),
        )
        .child(el().w(24.0));

    // Its columns keep their widths, so where they don't all fit the table scrolls sideways.
    let table_w = 320.0 + cols.len() as f32 * 84.0;
    let mut mapped_col = col().w_full().gap(4.0).child(header_r);

    for (idx, m) in draft.model_mappings.iter().enumerate() {
        let trim_v = m.level_trim_db;
        let mut r_el = row()
            .key(format!("be/m/{idx}"))
            .w_full()
            .px(8.0)
            .py(5.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(skinned_button(
                &format!("be/up/{idx}"),
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some("↑"),
                Some(18.0),
                20.0,
                9.0,
                idx == 0,
                move |s| {
                    if idx > 0 && idx < s.blend_editor_draft.model_mappings.len() {
                        s.blend_editor_draft.model_mappings.swap(idx, idx - 1);
                    }
                },
            ))
            .child(skinned_button(
                &format!("be/dn/{idx}"),
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some("↓"),
                Some(18.0),
                20.0,
                9.0,
                idx + 1 >= mapping_len,
                move |s| {
                    if idx + 1 < s.blend_editor_draft.model_mappings.len() {
                        s.blend_editor_draft.model_mappings.swap(idx, idx + 1);
                    }
                },
            ))
            .child(
                text(m.name.as_str())
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.modal_text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );

        for c_key in &cols {
            let v = if is_sweep {
                if mapping_len > 1 {
                    idx as f64 / (mapping_len - 1) as f64
                } else {
                    0.5
                }
            } else {
                m.parameters
                    .get(c_key)
                    .copied()
                    .unwrap_or(if c_key == "gain" { m.parameter_value } else { 0.5 })
            };
            let ck_d = c_key.clone();
            let ck_u = c_key.clone();
            r_el = r_el.child(row().w(78.0).gap(2.0).center_y().child(if is_sweep {
                text(format!("{:.1}", v * 10.0))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.accent())
            } else {
                row()
                    .gap(2.0)
                    .center_y()
                    .child(skinned_button(
                        &format!("be/v-/{idx}/{c_key}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("-"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                                let cur = mm.parameters.get(&ck_d).copied().unwrap_or(mm.parameter_value);
                                let nv = ((cur - 0.05).clamp(0.0, 1.0) * 100.0).round() / 100.0;

                                if ck_d == "gain" {
                                    mm.parameter_value = nv;
                                }

                                mm.parameters.insert(ck_d.clone(), nv);
                            }
                        },
                    ))
                    .child(
                        text(format!("{:.1}", v * 10.0))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.accent())
                            .w(26.0),
                    )
                    .child(skinned_button(
                        &format!("be/v+/{idx}/{c_key}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("+"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                                let cur = mm.parameters.get(&ck_u).copied().unwrap_or(mm.parameter_value);
                                let nv = ((cur + 0.05).clamp(0.0, 1.0) * 100.0).round() / 100.0;

                                if ck_u == "gain" {
                                    mm.parameter_value = nv;
                                }

                                mm.parameters.insert(ck_u.clone(), nv);
                            }
                        },
                    ))
            }));
        }

        r_el = r_el
            .child(
                row()
                    .w(86.0)
                    .gap(2.0)
                    .center_y()
                    .child(skinned_button(
                        &format!("be/t-/{idx}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("-"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                                mm.level_trim_db = (mm.level_trim_db - 0.5).clamp(-24.0, 24.0);
                            }
                        },
                    ))
                    .child(
                        text(format!("{trim_v:+.1}"))
                            .font(theme.ui_font(9.5, 500.0))
                            .color(theme.modal_text_secondary())
                            .w(36.0),
                    )
                    .child(skinned_button(
                        &format!("be/t+/{idx}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("+"),
                        Some(18.0),
                        18.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                                mm.level_trim_db = (mm.level_trim_db + 0.5).clamp(-24.0, 24.0);
                            }
                        },
                    )),
            )
            .child(skinned_button(
                &format!("be/rm/{idx}"),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(20.0),
                20.0,
                10.0,
                false,
                move |s| {
                    if idx < s.blend_editor_draft.model_mappings.len() {
                        s.blend_editor_draft.model_mappings.remove(idx);
                    }
                },
            ));
        mapped_col = mapped_col.child(r_el);
    }

    if draft.model_mappings.is_empty() {
        mapped_col = mapped_col.child(
            text(tr("app.noModelsAddedYetPick"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap(),
        );
    }

    let table_scrolls = !draft.model_mappings.is_empty() && table_w > s.fit_w(780.0) - 36.0;
    let mapped_table = if table_scrolls {
        row()
            .key("be/table")
            .w_full()
            .min_w(0.0)
            .scroll_x()
            .child(mapped_col.w(table_w))
    } else {
        mapped_col
    };

    // Live Try Audition Strip (preview blend weights & send live node params if active node uses this blend)
    let try_strip = if s.blend_editor_try_active && !draft.model_mappings.is_empty() {
        let mut sliders = row().w_full().gap(10.0).flex_wrap().center_y();

        for c_key in &cols {
            let tv = s.blend_editor_try_values.get(c_key).copied().unwrap_or(0.5);
            let ck = c_key.clone();
            sliders =
                sliders.child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(format!("{}: {:.1}", c_key.to_uppercase(), tv * 10.0))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.accent()),
                        )
                        .child(h_slider(
                            &format!("be/try/{c_key}"),
                            theme,
                            110.0,
                            tv.clamp(0.0, 1.0) as f32,
                            0.5,
                            move |s, n| {
                                s.blend_editor_try_values.insert(ck.clone(), n as f64);

                                if let Some(p) = &s.client.active_preset {
                                    if let Some(node) = p.graph.nodes.iter().find(|nd| {
                                        nd.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_AMP_NAM_BLEND)
                                    }) {
                                        let nid = node.id.clone();
                                        s.proto.set_node_param(&mut s.client, &nid, &ck, n as f64);
                                    }
                                }
                            },
                        )),
                );
        }

        // Compute blend weights using the shared engine/WebView `select_blend_mix` algorithm.
        let mut target_map = std::collections::BTreeMap::new();

        if !is_sweep {
            for c in &cols {
                target_map.insert(c.clone(), s.blend_editor_try_values.get(c).copied().unwrap_or(0.5));
            }
        }

        let blend_pos = s.blend_editor_try_values.get("blend").copied().unwrap_or(0.5);
        let picked =
            crate::blend_mix::select_blend_mix(&draft.model_mappings, &target_map, blend_pos, draft.mode == "snap");
        let top_mix: String = picked
            .iter()
            .filter_map(|&(idx, w)| {
                draft
                    .model_mappings
                    .get(idx)
                    .map(|m| format!("{}: {:.0}%", m.name, w * 100.0))
            })
            .collect::<Vec<_>>()
            .join("  ·  ");
        col()
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(6.0)
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, set_alpha(theme.accent(), 0.45))
            .child(sliders)
            .child(
                text(tr_args("app.activeMix", &[("topMix", &top_mix)]))
                    .font(theme.ui_font(9.5, 500.0))
                    .color(theme.modal_text_secondary())
                    .truncate(),
            )
    } else {
        el()
    };

    // Pack filter options + searchable NAM library list
    let q = s.blend_editor_search.text.trim().to_lowercase();
    let pack_filter = s.blend_editor_pack_filter.clone();
    let mut packs: Vec<String> = Vec::new();
    let mut filtered_nams: Vec<(String, String)> = Vec::new();
    let mut nam_list = col().w_full().gap(3.0);

    if let Some(nams) = s.client.resources.get("nam") {
        for r in nams {
            let folder = std::path::Path::new(&r.file_path)
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();

            if !folder.is_empty() && !packs.contains(&folder) {
                packs.push(folder.clone());
            }

            if !pack_filter.is_empty() && !folder.eq_ignore_ascii_case(&pack_filter) {
                continue;
            }

            if !q.is_empty()
                && !r.name.to_lowercase().contains(&q)
                && !r.gear.to_lowercase().contains(&q)
                && !folder.to_lowercase().contains(&q)
            {
                continue;
            }

            let already = draft.model_mappings.iter().any(|m| m.resource_id == r.id);

            if !already {
                filtered_nams.push((r.id.clone(), r.name.clone()));
            }

            let rid = r.id.clone();
            let rname = r.name.clone();
            let ax_add = cols.first().cloned().unwrap_or_else(|| "gain".to_string());
            nam_list = nam_list.child(
                row()
                    .key(format!("be/add/{}", r.id))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .child(
                        text(r.name.as_str())
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(if !folder.is_empty() {
                        text(folder)
                            .font(theme.ui_font(9.0, 400.0))
                            .color(theme.modal_text_muted())
                    } else {
                        el()
                    })
                    .child(skinned_button(
                        &format!("be/addb/{}", r.id),
                        theme,
                        &s.assets,
                        if already { ButtonLook::Active } else { ButtonLook::Edged },
                        Some("ui-plus"),
                        Some(if already { tr("app.added") } else { tr("common.add") }),
                        None,
                        22.0,
                        9.5,
                        already,
                        move |s| {
                            let parsed = auto_parse_param_tokens(&rname);
                            let mut params = std::collections::BTreeMap::new();
                            let mut pval = (s.blend_editor_draft.model_mappings.len() as f64 * 0.25).clamp(0.0, 1.0);

                            for (k, v) in parsed {
                                if k == "gain" {
                                    pval = v;
                                }

                                if !s.blend_editor_columns.contains(&k) {
                                    s.blend_editor_columns.push(k.clone());
                                }

                                params.insert(k, v);
                            }

                            if params.is_empty() {
                                params.insert(ax_add.clone(), pval);
                            }

                            s.blend_editor_draft.model_mappings.push(BlendModelMapping {
                                resource_id: rid.clone(),
                                name: rname.clone(),
                                parameter_id: ax_add.clone(),
                                parameter_value: pval,
                                parameters: params,
                                level_trim_db: 0.0,
                            });
                        },
                    )),
            );
        }
    }

    packs.sort();
    let mut pack_chips = row().w_full().gap(4.0).flex_wrap().center_y();

    if !packs.is_empty() {
        pack_chips = pack_chips.child(skinned_button(
            "be/pk/all",
            theme,
            &s.assets,
            if pack_filter.is_empty() {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            None,
            Some(tr("common.allFolders")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                s.blend_editor_pack_filter.clear();
            },
        ));

        for pk in packs.iter().take(8) {
            let p_c = pk.clone();
            let active = pack_filter.eq_ignore_ascii_case(pk);
            pack_chips = pack_chips.child(skinned_button(
                &format!("be/pk/{pk}"),
                theme,
                &s.assets,
                if active { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some(pk.as_str()),
                None,
                20.0,
                9.0,
                false,
                move |s| {
                    s.blend_editor_pack_filter = p_c.clone();
                },
            ));
        }
    }

    let existing_blend_id = s
        .client
        .ext
        .blends
        .iter()
        .find(|b| b.id == draft.id && !b.factory)
        .map(|b| (b.id.clone(), b.name.clone()));

    let card = col()
        .key("blend-ed/card")
        .w(s.fit_w(780.0))
        .max_h(s.fit_h((s.viewport[1] - 40.0).max(440.0)))
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(9.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(fit_row(s, "be/head", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("app.namBlendEditor"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "be/try-tog",
                    theme,
                    &s.assets,
                    if s.blend_editor_try_active {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-play"),
                    Some(tr("app.tryBlend")),
                    None,
                    24.0,
                    10.0,
                    draft.model_mappings.is_empty(),
                    |s| {
                        s.blend_editor_try_active = !s.blend_editor_try_active;
                    },
                ))
                .child(skinned_button(
                    "be/export-namz",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-save"),
                    Some(tr("app.exportNamz")),
                    None,
                    24.0,
                    10.0,
                    draft.model_mappings.is_empty(),
                    |s| {
                        export_blend_as_namz(s);
                    },
                ))
                .child(skinned_button(
                    "be/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        request_close_blend_editor(s);
                    },
                ))
        }))
        .child(fit_row(s, "be/bar", || {
            row()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(180.0)
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.blend_editor_name, theme.ui_font(12.0, 600.0))
                                .single_line()
                                .label(tr("common.blendName"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.blend_editor_name),
                        ),
                )
                .child(skinned_button(
                    "be/axis-p",
                    theme,
                    &s.assets,
                    if !is_sweep {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.parameters")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor_draft.axis = "params".to_string(),
                ))
                .child(skinned_button(
                    "be/axis-s",
                    theme,
                    &s.assets,
                    if is_sweep {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.sweep")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor_draft.axis = "sweep".to_string(),
                ))
                .child(skinned_button(
                    "be/mode-i",
                    theme,
                    &s.assets,
                    if draft.mode == "interpolate" {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.interpolate")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor_draft.mode = "interpolate".to_string(),
                ))
                .child(skinned_button(
                    "be/mode-s",
                    theme,
                    &s.assets,
                    if draft.mode == "snap" {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.snap")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| s.blend_editor_draft.mode = "snap".to_string(),
                ))
                .child(skinned_button(
                    "be/match-lvl",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    narrow_icon("ui-eq-bars"),
                    Some(tr("common.matchLevels")),
                    None,
                    26.0,
                    10.0,
                    draft.model_mappings.len() < 2,
                    |s| {
                        let models: Vec<serde_json::Value> = s
                            .blend_editor_draft
                            .model_mappings
                            .iter()
                            .map(|m| json!({ "modelId": m.resource_id }))
                            .collect();
                        s.proto
                            .blend_tool_action(json!({ "action": "matchLevels", "models": models }));
                    },
                ))
                .child(skinned_button(
                    "be/validate",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-check"),
                    Some(tr("common.validate")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| {
                        let mappings: Vec<serde_json::Value> = s
                            .blend_editor_draft
                            .model_mappings
                            .iter()
                            .map(|m| json!({ "modelId": m.resource_id, "modelName": m.name, "values": m.parameters }))
                            .collect();
                        s.proto
                            .blend_tool_action(json!({ "action": "validate", "blend": { "mappings": mappings } }));
                    },
                ))
                .child(skinned_button(
                    "be/autofill",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    narrow_icon("ui-list"),
                    Some(tr("app.autoFill")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| {
                        let n = s.blend_editor_draft.model_mappings.len().max(1);

                        for (i, m) in s.blend_editor_draft.model_mappings.iter_mut().enumerate() {
                            let parsed = auto_parse_param_tokens(&m.name);

                            if !parsed.is_empty() {
                                for (k, v) in parsed {
                                    if k == "gain" {
                                        m.parameter_value = v;
                                    }

                                    if !s.blend_editor_columns.contains(&k) {
                                        s.blend_editor_columns.push(k.clone());
                                    }

                                    m.parameters.insert(k, v);
                                }
                            } else {
                                let v = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.5 };
                                m.parameter_value = v;
                                m.parameters.insert("gain".to_string(), v);
                            }
                        }
                    },
                ))
        }))
        .child(axis_row)
        .child(try_strip)
        .child(if !inline_warns.is_empty() || can_split_voicing {
            let mut wrow = row()
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(set_alpha(theme.warning(), 0.14))
                .border(1.0, set_alpha(theme.warning(), 0.45));
            let msg = if !inline_warns.is_empty() {
                inline_warns.join(" · ")
            } else {
                tr_args(
                    "app.detectedVoicingGroupsYouCan",
                    &[
                        ("count", &voicing_groups.len()),
                        ("vec", &(voicing_groups.keys().cloned().collect::<Vec<_>>().join(", "))),
                    ],
                )
            };
            wrow = wrow.child(
                text(msg)
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.warning())
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            );

            if can_split_voicing {
                let groups_c = voicing_groups.clone();
                let base_name = s.blend_editor_name.text.trim().to_string();
                let mode_c = draft.mode.clone();
                let axis_c = draft.axis.clone();
                wrow = wrow.child(skinned_button(
                    "be/split-voice",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("blends.splitByVoicing")),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(1);
                        let mut created = 0usize;

                        for (voicing, list) in &groups_c {
                            if list.len() < 2 {
                                continue;
                            }

                            let b = BlendDefinition {
                                id: format!("blend-{ts}-{voicing}"),
                                name: format!(
                                    "{} ({})",
                                    if base_name.is_empty() {
                                        tr("common.blend")
                                    } else {
                                        base_name.as_str()
                                    },
                                    voicing
                                ),
                                mode: mode_c.clone(),
                                axis: axis_c.clone(),
                                model_mappings: list.clone(),
                                factory: false,
                                ..Default::default()
                            };
                            s.proto.save_blend_definition(&b);
                            created += 1;
                        }

                        s.client
                            .set_toast(tr_args("app.splitIntoVoicingBlendS", &[("created", &created)]));
                    },
                ));
            }

            wrow
        } else {
            el()
        })
        .child(if let Some(bt) = &s.client.ext.blend_tool_result {
            let act = bt.get("action").and_then(|v| v.as_str()).unwrap_or("");

            if act == "matchLevels" {
                let matched = bt.get("matchedCount").and_then(|v| v.as_i64()).unwrap_or(0);
                let trims = bt.get("trims").cloned().unwrap_or(serde_json::Value::Null);
                row()
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.accent_tint())
                    .child(
                        text(tr_args("app.matchedLoudnessOnModelS", &[("matched", &matched)]))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.accent())
                            .grow(1.0),
                    )
                    .child(skinned_button(
                        "be/apply-trims",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("app.applyTrims")),
                        None,
                        22.0,
                        9.5,
                        matched == 0,
                        move |s| {
                            if let Some(obj) = trims.as_object() {
                                for m in &mut s.blend_editor_draft.model_mappings {
                                    if let Some(t) = obj.get(&m.resource_id).and_then(|v| v.as_f64()) {
                                        m.level_trim_db = t;
                                    }
                                }
                            }

                            s.client.ext.blend_tool_result = None;
                        },
                    ))
            } else if act == "validate" {
                let errs: Vec<&str> = bt
                    .get("errors")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                    .unwrap_or_default();
                let warns: Vec<&str> = bt
                    .get("warnings")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
                    .unwrap_or_default();
                let msg = if !errs.is_empty() {
                    tr_args("app.errors", &[("errs", &errs.join(" · "))])
                } else if !warns.is_empty() {
                    tr_args("app.warnings", &[("warns", &warns.join(" · "))])
                } else {
                    tr("app.blendLooksGoodNoIssues").to_string()
                };
                let col_t = if !errs.is_empty() {
                    theme.error()
                } else if !warns.is_empty() {
                    theme.warning()
                } else {
                    theme.success()
                };
                el().w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(set_alpha(col_t, 0.14))
                    .border(1.0, set_alpha(col_t, 0.45))
                    .child(text(msg).font(theme.ui_font(10.5, 600.0)).color(col_t).wrap())
            } else {
                el()
            }
        } else {
            el()
        })
        .child(
            text(tr_args("app.mappedModels", &[("count", &draft.model_mappings.len())]))
                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                .color(theme.modal_text_muted()),
        )
        .child(
            col()
                .w_full()
                .max_h(190.0)
                .scroll(ScrollSpec::default())
                .child(mapped_table),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(fit_row(s, "be/find", || {
            row()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(160.0)
                        .h(28.0)
                        .px(8.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
                        .child(
                            text_input(&s.blend_editor_search, theme.ui_font(11.5, 400.0))
                                .single_line()
                                .label(tr("app.searchNamModelsToAdd"))
                                .placeholder(tr("app.searchNamLibraryToAdd"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.blend_editor_search),
                        ),
                )
                .child({
                    let to_add = filtered_nams.clone();
                    let ax_all = cols.first().cloned().unwrap_or_else(|| "gain".to_string());
                    skinned_button(
                        "be/add-all",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-plus"),
                        Some(&tr_args("app.selectAll", &[("count", &to_add.len())])),
                        None,
                        26.0,
                        9.5,
                        to_add.is_empty(),
                        move |s| {
                            let base_n = s.blend_editor_draft.model_mappings.len();

                            for (i, (rid, rname)) in to_add.iter().enumerate() {
                                if s.blend_editor_draft
                                    .model_mappings
                                    .iter()
                                    .any(|m| &m.resource_id == rid)
                                {
                                    continue;
                                }

                                let parsed = auto_parse_param_tokens(rname);
                                let mut params = std::collections::BTreeMap::new();
                                let mut pval = ((base_n + i) as f64 * 0.2).clamp(0.0, 1.0);

                                for (k, v) in parsed {
                                    if k == "gain" {
                                        pval = v;
                                    }

                                    if !s.blend_editor_columns.contains(&k) {
                                        s.blend_editor_columns.push(k.clone());
                                    }

                                    params.insert(k, v);
                                }

                                if params.is_empty() {
                                    params.insert(ax_all.clone(), pval);
                                }

                                s.blend_editor_draft.model_mappings.push(BlendModelMapping {
                                    resource_id: rid.clone(),
                                    name: rname.clone(),
                                    parameter_id: ax_all.clone(),
                                    parameter_value: pval,
                                    parameters: params,
                                    level_trim_db: 0.0,
                                });
                            }
                        },
                    )
                })
                .child(if s.client.ext.feature_enabled("tone3000") {
                    skinned_button(
                        "be/t3k",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-search"),
                        Some("Tone3000…"),
                        None,
                        26.0,
                        9.5,
                        false,
                        |s| {
                            s.blend_editor_open = false;
                            s.page = Page::Tones;
                            s.tones_tab = 2;
                        },
                    )
                } else {
                    el()
                })
        }))
        .child(pack_chips)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(90.0)
                .scroll(ScrollSpec::default())
                .child(nam_list),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(if let Some((del_id, del_name)) = existing_blend_id {
                    skinned_button(
                        "be/del",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.deleteBlend")),
                        None,
                        28.0,
                        10.5,
                        false,
                        move |s| {
                            s.blend_editor_open = false;
                            s.ask_confirm(
                                tr("app.deleteNamBlend"),
                                tr_args("app.deleteFromYourNamBlends", &[("delName", &del_name)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteBlend(del_id.clone()),
                            );
                        },
                    )
                } else {
                    el()
                })
                .child(spacer())
                .child(skinned_button(
                    "be/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        request_close_blend_editor(s);
                    },
                ))
                .child(skinned_button(
                    "be/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("app.saveBlend")),
                    None,
                    28.0,
                    11.0,
                    s.blend_editor_name.text.trim().is_empty() || draft.model_mappings.is_empty(),
                    |s| {
                        let mut b = s.blend_editor_draft.clone();
                        b.name = s.blend_editor_name.text.trim().to_string();

                        if b.id.is_empty() {
                            b.id = format!(
                                "blend-{}",
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(1)
                            );
                        }

                        s.proto.save_blend_definition(&b);
                        s.blend_editor_open = false;
                        s.client.set_toast(tr_args("app.savedNamBlend", &[("name", &b.name)]));
                    },
                )),
        );

    el().key("blend-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| request_close_blend_editor(s))
        .child(card)
}

// ── 2. Composite Effect Editor Modal ───────────────────────────────────────────

pub fn build_composite_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.composite_editor_open {
        return el();
    }

    let cats = [
        "channel",
        "amp",
        "drive",
        "eq",
        "modulation",
        "delay",
        "reverb",
        "dynamics",
        "utility",
    ];
    let mut cat_row = row().w_full().gap(4.0).flex_wrap();

    for c in cats {
        let active = s.composite_editor_category == c;
        cat_row = cat_row.child(skinned_button(
            &format!("ce/cat/{c}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(c),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.composite_editor_category = c.to_string();
            },
        ));
    }

    // Duplicate ID validation
    let mut dup_err: Option<String> = None;
    let mut seen_pids = std::collections::HashSet::new();

    for ep in &s.composite_editor_params {
        let id = ep.param_id.trim().to_lowercase();

        if id.is_empty() || !seen_pids.insert(id.clone()) {
            dup_err = Some(tr_args(
                "app.duplicateOrEmptyExposedParameter",
                &[("paramId", &ep.param_id)],
            ));
            break;
        }
    }

    if dup_err.is_none() {
        let mut seen_rids = std::collections::HashSet::new();

        for er in &s.composite_editor_resources {
            let id = er.resource_id.trim().to_lowercase();

            if id.is_empty() || !seen_rids.insert(id.clone()) {
                dup_err = Some(tr_args(
                    "app.duplicateOrEmptyExposedResource",
                    &[("resourceId", &er.resource_id)],
                ));
                break;
            }
        }
    }

    // Available chain parameters & resources to expose (including optional advanced params + IR Cab slot B)
    let mut params_list = col().w_full().gap(4.0);
    let mut res_list = col().w_full().gap(4.0);

    if let Some(p) = &s.client.active_preset {
        for node in &p.graph.nodes {
            if node.node_type == "input"
                || node.node_type == "output"
                || node.node_type == "splitter"
                || node.node_type == "mixer"
            {
                continue;
            }

            let dname = s.client.node_display_name(node);

            if let Some(info) = s.client.find_effect_type(&node.node_type) {
                for pr in &info.parameters {
                    if pr.advanced && !s.composite_editor_show_advanced {
                        continue;
                    }

                    let exposed = s
                        .composite_editor_params
                        .iter()
                        .any(|ep| ep.node_id == node.id && ep.node_param_key == pr.key);
                    let nid = node.id.clone();
                    let pk = pr.key.clone();
                    let label = format!("{dname}: {}", pr.name);
                    let min_v = pr.min_value;
                    let max_v = pr.max_value;
                    let def_v = pr.default_value;
                    let unit = pr.unit.clone();
                    let curve = if pr.log_taper { "log" } else { "linear" }.to_string();
                    params_list = params_list.child(
                        row()
                            .key(format!("ce/p/{}/{}", node.id, pr.key))
                            .w_full()
                            .px(8.0)
                            .py(4.0)
                            .gap(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(if exposed { theme.accent_tint() } else { theme.input() })
                            .child(
                                text(if pr.advanced {
                                    tr_args("app.adv", &[("label", &label)])
                                } else {
                                    label.clone()
                                })
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                            )
                            .child(skinned_button(
                                &format!("ce/ptog/{}/{}", node.id, pr.key),
                                theme,
                                &s.assets,
                                if exposed { ButtonLook::Active } else { ButtonLook::Edged },
                                None,
                                Some(if exposed { tr("app.exposed") } else { tr("app.expose") }),
                                None,
                                22.0,
                                9.5,
                                false,
                                move |s| {
                                    if let Some(pos) = s
                                        .composite_editor_params
                                        .iter()
                                        .position(|ep| ep.node_id == nid && ep.node_param_key == pk)
                                    {
                                        s.composite_editor_params.remove(pos);

                                        if s.composite_editor_selected_param == Some(pos) {
                                            s.composite_editor_selected_param = None;
                                        }
                                    } else {
                                        s.composite_editor_params.push(CompositeExposedParam {
                                            param_id: format!("{}_{}", nid, pk),
                                            display_name: label.clone(),
                                            node_id: nid.clone(),
                                            node_param_key: pk.clone(),
                                            min_value: Some(min_v),
                                            max_value: Some(max_v),
                                            default_value: Some(def_v),
                                            unit: unit.clone(),
                                            curve: curve.clone(),
                                        });
                                        s.composite_editor_selected_param = Some(s.composite_editor_params.len() - 1);
                                    }
                                },
                            )),
                    );
                }

                if info.requires_resource || !info.resource_type.is_empty() {
                    let rtype = if info.resource_type.is_empty() {
                        "nam".to_string()
                    } else {
                        info.resource_type.clone()
                    };
                    let slot_count: i32 = if node.node_type.eq_ignore_ascii_case(crate::model::GUID_IR_CAB) {
                        2
                    } else {
                        1
                    };

                    for slot_i in 0..slot_count {
                        let exposed = s
                            .composite_editor_resources
                            .iter()
                            .any(|er| er.node_id == node.id && er.resource_index == slot_i);
                        let nid = node.id.clone();
                        let rt_c = rtype.clone();
                        let slot_lbl = if slot_count > 1 {
                            tr_args(
                                "app.slot",
                                &[
                                    ("dname", &dname),
                                    ("rtype", &rtype.to_uppercase()),
                                    ("slot", &(if slot_i == 0 { "A" } else { "B" })),
                                ],
                            )
                        } else {
                            format!("{dname} ({})", rtype.to_uppercase())
                        };
                        res_list = res_list.child(
                            row()
                                .key(format!("ce/r/{}/{slot_i}", node.id))
                                .w_full()
                                .px(8.0)
                                .py(4.0)
                                .gap(8.0)
                                .center_y()
                                .radius(5.0)
                                .fill(if exposed { theme.accent_tint() } else { theme.input() })
                                .child(
                                    text(slot_lbl.clone())
                                        .font(theme.ui_font(11.0, 500.0))
                                        .color(theme.modal_text())
                                        .truncate()
                                        .grow(1.0)
                                        .min_w(0.0),
                                )
                                .child(skinned_button(
                                    &format!("ce/rtog/{}/{slot_i}", node.id),
                                    theme,
                                    &s.assets,
                                    if exposed { ButtonLook::Active } else { ButtonLook::Edged },
                                    None,
                                    Some(if exposed { tr("app.exposed") } else { tr("app.expose") }),
                                    None,
                                    22.0,
                                    9.5,
                                    false,
                                    move |s| {
                                        if let Some(pos) = s
                                            .composite_editor_resources
                                            .iter()
                                            .position(|er| er.node_id == nid && er.resource_index == slot_i)
                                        {
                                            s.composite_editor_resources.remove(pos);

                                            if s.composite_editor_selected_res == Some(pos) {
                                                s.composite_editor_selected_res = None;
                                            }
                                        } else {
                                            s.composite_editor_resources.push(CompositeExposedResource {
                                                resource_id: if slot_i == 0 {
                                                    format!("res_{nid}")
                                                } else {
                                                    format!("res_{nid}_b")
                                                },
                                                display_name: slot_lbl.clone(),
                                                node_id: nid.clone(),
                                                resource_type: rt_c.clone(),
                                                resource_index: slot_i,
                                                allow_browse_file: true,
                                            });
                                            s.composite_editor_selected_res =
                                                Some(s.composite_editor_resources.len() - 1);
                                        }
                                    },
                                )),
                        );
                    }
                }
            }
        }
    }

    // Exposed parameters editor (reorder, taper curve, range, allowBrowseFile)
    let ep_len = s.composite_editor_params.len();
    let mut exposed_editor = col().w_full().gap(4.0);

    for (ei, ep) in s.composite_editor_params.iter().enumerate() {
        let min_v = ep.min_value.unwrap_or(0.0);
        let max_v = ep.max_value.unwrap_or(1.0);
        let def_v = ep.default_value.unwrap_or((min_v + max_v) * 0.5);
        let cur_curve = ep.curve.clone();
        exposed_editor = exposed_editor.child(
            row()
                .key(format!("ce/ep/{ei}"))
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(skinned_button(
                    &format!("ce/ep-up/{ei}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("↑"),
                    Some(18.0),
                    18.0,
                    9.0,
                    ei == 0,
                    move |s| {
                        if ei > 0 && ei < s.composite_editor_params.len() {
                            s.composite_editor_params.swap(ei, ei - 1);
                        }
                    },
                ))
                .child(skinned_button(
                    &format!("ce/ep-dn/{ei}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("↓"),
                    Some(18.0),
                    18.0,
                    9.0,
                    ei + 1 >= ep_len,
                    move |s| {
                        if ei + 1 < s.composite_editor_params.len() {
                            s.composite_editor_params.swap(ei, ei + 1);
                        }
                    },
                ))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(format!("{} [{}]", ep.display_name, ep.param_id))
                                .font(theme.ui_font(10.5, 600.0))
                                .color(theme.modal_text())
                                .truncate(),
                        )
                        .child(
                            text(tr_args(
                                "app.rangeDef",
                                &[
                                    ("min", &format!("{:.2}", min_v)),
                                    ("max", &format!("{:.2}", max_v)),
                                    ("defaultValue", &format!("{:.2}", def_v)),
                                    (
                                        "unit",
                                        &(if ep.unit.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" {}", ep.unit)
                                        }),
                                    ),
                                ],
                            ))
                            .font(theme.ui_font(9.0, 400.0))
                            .color(theme.modal_text_muted()),
                        ),
                )
                .child(skinned_button(
                    &format!("ce/ep-c/{ei}"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(&tr_args("app.taper", &[("curCurve", &cur_curve)])),
                    None,
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        if let Some(p) = s.composite_editor_params.get_mut(ei) {
                            p.curve = match p.curve.as_str() {
                                "linear" => "log".to_string(),
                                "log" => "exp".to_string(),
                                _ => "linear".to_string(),
                            };
                        }
                    },
                ))
                .child(skinned_button(
                    &format!("ce/ep-rm/{ei}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(18.0),
                    18.0,
                    9.0,
                    false,
                    move |s| {
                        if ei < s.composite_editor_params.len() {
                            s.composite_editor_params.remove(ei);
                        }
                    },
                )),
        );
    }

    for (ri, er) in s.composite_editor_resources.iter().enumerate() {
        let browse = er.allow_browse_file;
        exposed_editor = exposed_editor.child(
            row()
                .key(format!("ce/er/{ri}"))
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(
                    text(tr_args(
                        "app.slot2",
                        &[
                            ("name", &er.display_name),
                            ("resourceId", &er.resource_id),
                            ("resourceIndex", &er.resource_index),
                        ],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.accent())
                    .grow(1.0)
                    .truncate(),
                )
                .child(skinned_button(
                    &format!("ce/er-br/{ri}"),
                    theme,
                    &s.assets,
                    if browse { ButtonLook::Active } else { ButtonLook::Edged },
                    None,
                    Some(if browse {
                        tr("app.browseOn")
                    } else {
                        tr("app.browseOff")
                    }),
                    None,
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        if let Some(r) = s.composite_editor_resources.get_mut(ri) {
                            r.allow_browse_file = !r.allow_browse_file;
                        }
                    },
                ))
                .child(skinned_button(
                    &format!("ce/er-rm/{ri}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(18.0),
                    18.0,
                    9.0,
                    false,
                    move |s| {
                        if ri < s.composite_editor_resources.len() {
                            s.composite_editor_resources.remove(ri);
                        }
                    },
                )),
        );
    }

    let parse_tags = |raw: &str| -> Vec<String> {
        raw.split(',')
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect()
    };

    let card = col()
        .key("comp-ed/card")
        .w(s.fit_w(680.0))
        .max_h(s.fit_h((s.viewport[1] - 40.0).max(440.0)))
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(9.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("app.compositeEffectEditor"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    if !s.composite_editor_id.is_empty() && s.client.ext.feature_enabled("effectLayouts") {
                        let cid = format!("composite:{}", s.composite_editor_id);
                        let cname = tr_args("common.layout2", &[("name", &s.composite_editor_name.text.trim())]);
                        skinned_button(
                            "ce/design-layout",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-theme"),
                            Some(tr("app.designLayout")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                s.composite_editor_open = false;
                                open_layout_designer_for(s, &cid, "", "", &cname);
                            },
                        )
                    } else {
                        el()
                    },
                )
                .child(skinned_button(
                    "ce/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        request_close_composite_editor(s);
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .grow(1.5)
                        .min_w(0.0)
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor_name, theme.ui_font(12.0, 600.0))
                                .single_line()
                                .label(tr("app.compositeEffectName"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor_name),
                        ),
                )
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor_author, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.author"))
                                .placeholder(tr("app.author"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor_author),
                        ),
                ),
        )
        .child(cat_row)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .grow(1.5)
                        .min_w(0.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor_desc, theme.ui_font(11.5, 400.0))
                                .single_line()
                                .label(tr("common.description"))
                                .placeholder(tr("app.describeThisCompositeEffect"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor_desc),
                        ),
                )
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.composite_editor_tags, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.commaSeparatedTags"))
                                .placeholder(tr("common.commaSeparatedTags"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.composite_editor_tags),
                        ),
                ),
        )
        .child(if let Some(err) = &dup_err {
            el().w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(set_alpha(theme.error(), 0.14))
                .border(1.0, set_alpha(theme.error(), 0.5))
                .child(text(err.as_str()).font(theme.ui_font(10.5, 600.0)).color(theme.error()))
        } else {
            el()
        })
        .child(fit_row(s, "ce/exposed", || {
            row()
                .center_y()
                .child(
                    text(tr_args(
                        "app.exposedParamsResources",
                        &[
                            ("count", &s.composite_editor_params.len()),
                            ("total", &s.composite_editor_resources.len()),
                        ],
                    ))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "ce/adv-tog",
                    theme,
                    &s.assets,
                    if s.composite_editor_show_advanced {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Tool
                    },
                    None,
                    Some(tr("app.showAdvancedParams")),
                    None,
                    20.0,
                    9.0,
                    false,
                    |s| {
                        s.composite_editor_show_advanced = !s.composite_editor_show_advanced;
                    },
                ))
        }))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(160.0)
                .gap(6.0)
                .scroll(ScrollSpec::default())
                .child(exposed_editor)
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(params_list)
                .child(res_list),
        )
        .child(fit_row(s, "ce/foot", || {
            row()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "ce/cancel-edit",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        request_close_composite_editor(s);
                    },
                ))
                .child(skinned_button(
                    "ce/save-new",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    icon_or_narrow("ui-save", "ui-copy"),
                    Some(tr("app.saveAsNew")),
                    None,
                    28.0,
                    11.0,
                    s.composite_editor_name.text.trim().is_empty() || dup_err.is_some(),
                    move |s| {
                        let name = s.composite_editor_name.text.trim().to_string();
                        let cat = s.composite_editor_category.clone();
                        let desc = s.composite_editor_desc.text.trim().to_string();
                        let tags = parse_tags(&s.composite_editor_tags.text);
                        s.proto.save_active_as_composite(
                            true,
                            "",
                            &name,
                            &cat,
                            &desc,
                            &tags,
                            &s.composite_editor_params,
                            &s.composite_editor_resources,
                        );
                        s.composite_editor_open = false;
                    },
                ))
                .child(skinned_button(
                    "ce/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.saveComposite")),
                    None,
                    28.0,
                    11.0,
                    s.composite_editor_name.text.trim().is_empty() || dup_err.is_some(),
                    move |s| {
                        let id = s.composite_editor_id.clone();
                        let name = s.composite_editor_name.text.trim().to_string();
                        let cat = s.composite_editor_category.clone();
                        let desc = s.composite_editor_desc.text.trim().to_string();
                        let tags = parse_tags(&s.composite_editor_tags.text);
                        s.proto.save_active_as_composite(
                            id.is_empty(),
                            &id,
                            &name,
                            &cat,
                            &desc,
                            &tags,
                            &s.composite_editor_params,
                            &s.composite_editor_resources,
                        );
                        s.composite_editor_open = false;
                    },
                ))
        }));

    el().key("comp-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| request_close_composite_editor(s))
        .child(card)
}

// ── 3. Custom Effect Layout Designer Modal ─────────────────────────────────────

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
                    if let Some(v) = b.get("value").and_then(|x| x.as_str()) {
                        if !v.is_empty() {
                            bg_hex = v.to_string();
                        }
                    }
                }
                "image" => {
                    if let Some(v) = b.get("value").and_then(|x| x.as_str()) {
                        if !v.is_empty() && bg_img.is_empty() {
                            bg_img = v.to_string();
                        }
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

    if s.layout_designer_open {
        let parsed_layout = crate::layouts::parse_layout_library(&json!({
            "byEffectType": { "_": [{ "layoutId": lid, "layout": lv }] }
        }))
        .by_effect_type
        .remove("_")
        .and_then(|mut v| v.pop())
        .map(|e| e.layout);
        s.layout_designer_effect_type = et;
        s.layout_designer_blend_id = bid;
        s.layout_designer_id = lid;
        s.layout_designer_name = TextEdit::new(&name);
        s.layout_designer_w = w.clamp(200.0, 4096.0);
        s.layout_designer_h = h.clamp(150.0, 4096.0);
        s.layout_designer_use_default = use_def;
        s.layout_designer_bg_hex = TextEdit::new(&bg_hex);
        s.layout_designer_bg_grad = TextEdit::new(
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
        s.layout_designer_bg_image_id = bg_img;
        s.layout_designer_controls = controls;
        s.layout_designer_overlays = parsed_layout.as_ref().map(|l| l.overlays.clone()).unwrap_or_default();
        s.layout_designer_text_labels = parsed_layout
            .as_ref()
            .map(|l| l.text_labels.clone())
            .unwrap_or_default();
        s.layout_designer_undo.clear();
        s.layout_designer_redo.clear();
        s.layout_designer_base_json = Some(lv);
        s.layout_designer_selected_idx = None;
    }
}

fn build_designer_layout_json(s: &AppState) -> serde_json::Value {
    // Patch onto original layout JSON when editing so overlays, textLabels, per-control styles,
    // knob/switch/slider images, shadows, scaling, and containerTheme are preserved losslessly.
    let mut root = s
        .layout_designer_base_json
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
    let hex_val = s.layout_designer_bg_hex.text.trim();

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

    let grad_val = s.layout_designer_bg_grad.text.trim();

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

    if !s.layout_designer_bg_image_id.is_empty() {
        if let Some(bg_i) = bgs
            .iter_mut()
            .find(|b| b.get("type").and_then(|x| x.as_str()) == Some("image"))
        {
            bg_i["value"] = json!(s.layout_designer_bg_image_id);
        } else {
            bgs.push(json!({
                "layerIndex": bgs.len(),
                "type": "image",
                "value": s.layout_designer_bg_image_id,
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
        s.layout_designer_controls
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
        .layout_designer_overlays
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
        .layout_designer_text_labels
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
        obj.insert("effectType".into(), json!(s.layout_designer_effect_type));
        obj.insert("blendId".into(), json!(s.layout_designer_blend_id));
        obj.insert("layoutId".into(), json!(s.layout_designer_id));
        obj.insert("name".into(), json!(s.layout_designer_name.text.trim()));
        obj.insert(
            "dimensions".into(),
            json!({ "width": s.layout_designer_w, "height": s.layout_designer_h }),
        );
        obj.insert("useDefaultControls".into(), json!(s.layout_designer_use_default));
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
        shadow_obj.insert("enabled".into(), json!(s.layout_designer_shadow_enabled));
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
        scaling_obj.insert("mode".into(), json!(s.layout_designer_scaling_mode));
        obj.insert("scaling".into(), serde_json::Value::Object(scaling_obj));
    }

    root
}

fn push_ld_undo(s: &mut AppState) {
    s.layout_designer_undo.push(s.layout_designer_controls.clone());

    if s.layout_designer_undo.len() > 40 {
        s.layout_designer_undo.remove(0);
    }

    s.layout_designer_redo.clear();
}

pub fn build_layout_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.layout_designer_open {
        return el();
    }

    let bg_col = crate::ui::layout_view::parse_css_color(s.layout_designer_bg_hex.text.trim())
        .unwrap_or_else(|| theme.surface());
    let zoom = s.layout_designer_zoom.clamp(0.5, 1.5);
    let raw_w = s.layout_designer_w.clamp(280.0, 900.0);
    let raw_h = s.layout_designer_h.clamp(180.0, 520.0);
    let cw = (raw_w * zoom).clamp(200.0, 680.0);
    let ch = (raw_h * zoom).clamp(130.0, 340.0);
    let eff_scale = (cw / raw_w).min(ch / raw_h);
    let snap_grid = s.layout_designer_snap_grid;

    let stage_box = if s.layout_designer_preview {
        // Live Control Preview: render real interactive layout view using the current draft JSON
        let draft_json = build_designer_layout_json(s);
        let parsed = crate::layouts::parse_layout_library(&json!({
            "byEffectType": {
                "preview": [{ "layoutId": s.layout_designer_id, "layout": draft_json }]
            }
        }));
        let preview_layout = parsed
            .by_effect_type
            .get("preview")
            .and_then(|v| v.first())
            .map(|e| e.layout.clone());
        let target_node = s.client.active_preset.as_ref().and_then(|p| {
            p.graph
                .find_node(&s.selected_node_id)
                .filter(|n| n.node_type.eq_ignore_ascii_case(&s.layout_designer_effect_type))
                .or_else(|| {
                    p.graph
                        .nodes
                        .iter()
                        .find(|n| n.node_type.eq_ignore_ascii_case(&s.layout_designer_effect_type))
                })
        });

        if let (Some(lay), Some(node), Some(info)) = (
            preview_layout,
            target_node,
            s.client.find_effect_type(&s.layout_designer_effect_type),
        ) {
            crate::ui::layout_view::build_custom_layout_view(s, node, info, &lay, cw, theme, None)
        } else {
            el().size(cw, ch)
                .center()
                .radius(10.0)
                .fill(bg_col)
                .border(1.5, theme.modal_border())
                .child(
                    text(tr("app.addThisEffectToThe"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_muted()),
                )
        }
    } else {
        let mut stage = el()
            .key("ld/canvas")
            .size(cw, ch)
            .radius(10.0)
            .clip_rounded(10.0)
            .fill(bg_col)
            .border(1.5, theme.modal_border());

        // Optional gradient layer preview
        let grad_raw = s.layout_designer_bg_grad.text.trim();

        if !grad_raw.is_empty() {
            let mut found = Vec::new();

            for tok in grad_raw.split(|c: char| c == ',' || c == '(' || c == ')' || c == ' ') {
                if let Some(c) = crate::ui::layout_view::parse_css_color(tok) {
                    found.push(c);
                }
            }

            if found.len() >= 2 {
                stage = stage.child(
                    el().absolute(0.0, 0.0)
                        .size(cw, ch)
                        .gradient(set_alpha(found[0], 0.85), set_alpha(found[1], 0.85)),
                );
            }
        }

        if !s.layout_designer_bg_image_id.is_empty() {
            if let Some(path) = s.proto.resolve_layout_image(&s.layout_designer_bg_image_id) {
                if let Some(px) = s.assets.image_abs_sized(&path, cw.max(ch)) {
                    stage = stage.child(el().absolute(0.0, 0.0).size(cw, ch).pixels_fit(&px, SurfaceFit::Fill));
                }
            }
        }

        // Overlays (draggable)
        for (oi, ov) in s.layout_designer_overlays.iter().enumerate() {
            let sel = s.layout_designer_selected_kind == "overlay" && s.layout_designer_selected_idx == Some(oi);
            let orig_x = ov.x;
            let orig_y = ov.y;
            let ow = (ov.width * eff_scale).max(16.0);
            let oh = (ov.height * eff_scale).max(16.0);
            let fill_c = crate::ui::layout_view::parse_css_color(&ov.background_color)
                .map(|c| set_alpha(c, ov.background_opacity.clamp(0.12, 1.0)))
                .unwrap_or_else(|| set_alpha(theme.info_col(), 0.25));
            let mut ov_el = el()
                .key(format!("ld/ov/{oi}"))
                .absolute(
                    (ov.x * eff_scale).clamp(0.0, (cw - ow).max(0.0)),
                    (ov.y * eff_scale).clamp(0.0, (ch - oh).max(0.0)),
                )
                .size(ow, oh)
                .radius(ov.border_radius * eff_scale)
                .fill(fill_c)
                .border(
                    if sel { 2.0 } else { 1.0 },
                    if sel {
                        theme.accent()
                    } else {
                        set_alpha(Color::WHITE, 0.4)
                    },
                )
                .cursor(Cursor::Grab)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        s.layout_designer_selected_kind = "overlay".to_string();
                        s.layout_designer_selected_idx = Some(oi);
                        d.set_data_xy([orig_x, orig_y]);
                    }
                    Phase::Move => {
                        let [sx, sy] = d.data_xy();

                        if let Some(o) = s.layout_designer_overlays.get_mut(oi) {
                            let rx = sx + d.dx / eff_scale.max(0.1);
                            let ry = sy + d.dy / eff_scale.max(0.1);
                            o.x = if snap_grid {
                                (rx / 8.0).round() * 8.0
                            } else {
                                rx.round()
                            }
                            .clamp(0.0, (raw_w - o.width).max(0.0));
                            o.y = if snap_grid {
                                (ry / 8.0).round() * 8.0
                            } else {
                                ry.round()
                            }
                            .clamp(0.0, (raw_h - o.height).max(0.0));
                        }
                    }
                    Phase::Up => {}
                });

            if ov.toggle_bypass_on_click {
                ov_el = ov_el.center().child(
                    text(tr_upper("common.bypass"))
                        .font(theme.ui_font(8.0, 700.0))
                        .color(Color::WHITE),
                );
            }

            stage = stage.child(ov_el);
        }

        if s.layout_designer_use_default {
            stage = stage.child(
                el().absolute(0.0, 0.0).size(cw, ch).center().child(
                    el().px(14.0).py(8.0).radius(6.0).fill(argb(0xBB10131A)).child(
                        text(tr("app.defaultControlsBackdropMode"))
                            .font(theme.ui_font(12.0, 600.0))
                            .color(Color::WHITE),
                    ),
                ),
            );
        } else {
            for (idx, (pk, x, y, kind)) in s.layout_designer_controls.iter().enumerate() {
                let sel = s.layout_designer_selected_kind == "control" && s.layout_designer_selected_idx == Some(idx);
                let orig_x = *x;
                let orig_y = *y;
                let max_x = (raw_w - 64.0).max(8.0);
                let max_y = (raw_h - 56.0).max(8.0);
                let tile = col()
                    .key(format!("ld/ctrl/{idx}"))
                    .absolute(
                        (*x * eff_scale).clamp(2.0, (cw - 56.0).max(2.0)),
                        (*y * eff_scale).clamp(2.0, (ch - 48.0).max(2.0)),
                    )
                    .size((64.0 * eff_scale).max(46.0), (54.0 * eff_scale).max(40.0))
                    .center()
                    .gap(2.0)
                    .radius(8.0)
                    .fill(if sel {
                        set_alpha(theme.accent(), 0.28)
                    } else {
                        argb(0xCC161A22)
                    })
                    .border(
                        if sel { 2.0 } else { 1.0 },
                        if sel {
                            theme.accent()
                        } else {
                            set_alpha(Color::WHITE, 0.3)
                        },
                    )
                    .cursor(Cursor::Grab)
                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                        Phase::Down => {
                            s.layout_designer_selected_kind = "control".to_string();
                            s.layout_designer_selected_idx = Some(idx);
                            d.set_data_xy([orig_x, orig_y]);
                            push_ld_undo(s);
                        }
                        Phase::Move => {
                            let [sx, sy] = d.data_xy();

                            if let Some(c) = s.layout_designer_controls.get_mut(idx) {
                                let raw_x = sx + d.dx / eff_scale.max(0.1);
                                let raw_y = sy + d.dy / eff_scale.max(0.1);
                                let nx = if snap_grid {
                                    (raw_x / 8.0).round() * 8.0
                                } else {
                                    raw_x.round()
                                };
                                let ny = if snap_grid {
                                    (raw_y / 8.0).round() * 8.0
                                } else {
                                    raw_y.round()
                                };
                                c.1 = nx.clamp(4.0, max_x);
                                c.2 = ny.clamp(4.0, max_y);
                            }
                        }
                        Phase::Up => {}
                    })
                    .child(
                        text(pk.trim_start_matches("__resource__:").to_string())
                            .font(theme.ui_font(9.0, 700.0))
                            .color(Color::WHITE)
                            .truncate(),
                    )
                    .child(
                        text(kind.as_str())
                            .font(theme.ui_font(7.5, 500.0))
                            .color(theme.accent()),
                    );
                stage = stage.child(tile);
            }
        }

        // Text Labels (draggable)
        for (li, tl) in s.layout_designer_text_labels.iter().enumerate() {
            let sel = s.layout_designer_selected_kind == "label" && s.layout_designer_selected_idx == Some(li);
            let orig_x = tl.x;
            let orig_y = tl.y;
            let ink = crate::ui::layout_view::parse_css_color(&tl.color).unwrap_or(Color::WHITE);
            let t_copy = tl.text.clone();
            stage = stage.child(
                el().key(format!("ld/lbl/{li}"))
                    .absolute(
                        (tl.x * eff_scale).clamp(2.0, (cw - 24.0).max(2.0)),
                        (tl.y * eff_scale).clamp(2.0, (ch - 18.0).max(2.0)),
                    )
                    .px(4.0)
                    .py(2.0)
                    .radius(4.0)
                    .border(if sel { 1.5 } else { 0.0 }, theme.accent())
                    .cursor(Cursor::Grab)
                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                        Phase::Down => {
                            s.layout_designer_selected_kind = "label".to_string();
                            s.layout_designer_selected_idx = Some(li);
                            s.layout_designer_label_text_edit = TextEdit::new(&t_copy);
                            d.set_data_xy([orig_x, orig_y]);
                        }
                        Phase::Move => {
                            let [sx, sy] = d.data_xy();

                            if let Some(l) = s.layout_designer_text_labels.get_mut(li) {
                                let rx = sx + d.dx / eff_scale.max(0.1);
                                let ry = sy + d.dy / eff_scale.max(0.1);
                                l.x = if snap_grid {
                                    (rx / 8.0).round() * 8.0
                                } else {
                                    rx.round()
                                }
                                .clamp(0.0, raw_w - 20.0);
                                l.y = if snap_grid {
                                    (ry / 8.0).round() * 8.0
                                } else {
                                    ry.round()
                                }
                                .clamp(0.0, raw_h - 16.0);
                            }
                        }
                        Phase::Up => {}
                    })
                    .child(
                        text(tl.text.as_str())
                            .font(theme.ui_font(
                                (tl.font_size * eff_scale).clamp(8.0, 36.0),
                                if tl.bold { 700.0 } else { 500.0 },
                            ))
                            .color(ink),
                    ),
            );
        }

        stage
    };

    // Alignment toolbar (Left / Center / Right / Top / Middle / Bottom) for selected element
    let align_bar = if s.layout_designer_selected_idx.is_some() {
        let align_btn = |key: &str, lbl: &str, op: &'static str| {
            skinned_button(
                key,
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(lbl),
                None,
                20.0,
                9.0,
                false,
                move |s| {
                    let Some(idx) = s.layout_designer_selected_idx else {
                        return;
                    };
                    let w = s.layout_designer_w;
                    let h = s.layout_designer_h;

                    match s.layout_designer_selected_kind.as_str() {
                        "overlay" => {
                            if let Some(o) = s.layout_designer_overlays.get_mut(idx) {
                                match op {
                                    "l" => o.x = 12.0,
                                    "c" => o.x = ((w - o.width) * 0.5).max(0.0),
                                    "r" => o.x = (w - o.width - 12.0).max(0.0),
                                    "t" => o.y = 12.0,
                                    "m" => o.y = ((h - o.height) * 0.5).max(0.0),
                                    _ => o.y = (h - o.height - 12.0).max(0.0),
                                }
                            }
                        }
                        "label" => {
                            if let Some(l) = s.layout_designer_text_labels.get_mut(idx) {
                                match op {
                                    "l" => l.x = 16.0,
                                    "c" => l.x = w * 0.5,
                                    "r" => l.x = (w - 60.0).max(0.0),
                                    "t" => l.y = 14.0,
                                    "m" => l.y = h * 0.5,
                                    _ => l.y = (h - 28.0).max(0.0),
                                }
                            }
                        }
                        _ => {
                            if idx < s.layout_designer_controls.len() {
                                push_ld_undo(s);

                                if let Some(c) = s.layout_designer_controls.get_mut(idx) {
                                    match op {
                                        "l" => c.1 = 16.0,
                                        "c" => c.1 = ((w - 64.0) * 0.5).max(4.0),
                                        "r" => c.1 = (w - 80.0).max(4.0),
                                        "t" => c.2 = 16.0,
                                        "m" => c.2 = ((h - 56.0) * 0.5).max(4.0),
                                        _ => c.2 = (h - 72.0).max(4.0),
                                    }
                                }
                            }
                        }
                    }
                },
            )
        };
        row()
            .gap(3.0)
            .center_y()
            .child(
                text(tr("app.align"))
                    .font(theme.ui_font(8.5, 700.0))
                    .color(theme.modal_text_muted()),
            )
            .child(align_btn("ld/al-l", "L", "l"))
            .child(align_btn("ld/al-c", "C", "c"))
            .child(align_btn("ld/al-r", "R", "r"))
            .child(align_btn("ld/al-t", "T", "t"))
            .child(align_btn("ld/al-m", "M", "m"))
            .child(align_btn("ld/al-b", "B", "b"))
    } else {
        el()
    };

    // Context Inspector for selected element (control | overlay | label)
    let inspector = match (s.layout_designer_selected_kind.as_str(), s.layout_designer_selected_idx) {
        ("overlay", Some(idx)) if idx < s.layout_designer_overlays.len() => {
            let ov = s.layout_designer_overlays[idx].clone();
            let o_len = s.layout_designer_overlays.len();
            fit_row(s, "ld/overlay", || {
                row()
                    .gap(5.0)
                    .center_y()
                    .child(
                        text(tr_args(
                            "app.overlay",
                            &[
                                ("value", &format!("{:.0}", ov.x)),
                                ("value2", &format!("{:.0}", ov.y)),
                                ("width", &format!("{:.0}", ov.width)),
                                ("height", &format!("{:.0}", ov.height)),
                            ],
                        ))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.accent()),
                    )
                    .child(skinned_button(
                        "ld/ov-vis",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(&tr_args("app.vis", &[("visibilityMode", &ov.visibility_mode)])),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(o) = s.layout_designer_overlays.get_mut(idx) {
                                o.visibility_mode = match o.visibility_mode.as_str() {
                                    "always" => "enabled".to_string(),
                                    "enabled" => "bypassed".to_string(),
                                    _ => "always".to_string(),
                                };
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-bp",
                        theme,
                        &s.assets,
                        if ov.toggle_bypass_on_click {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        narrow_icon("ui-power"),
                        Some(tr("app.clickBypass")),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(o) = s.layout_designer_overlays.get_mut(idx) {
                                o.toggle_bypass_on_click = !o.toggle_bypass_on_click;
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-w+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("W+"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(o) = s.layout_designer_overlays.get_mut(idx) {
                                o.width = (o.width + 16.0).min(600.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-w-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("W-"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(o) = s.layout_designer_overlays.get_mut(idx) {
                                o.width = (o.width - 16.0).max(16.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-h+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("H+"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(o) = s.layout_designer_overlays.get_mut(idx) {
                                o.height = (o.height + 16.0).min(400.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-h-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("H-"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(o) = s.layout_designer_overlays.get_mut(idx) {
                                o.height = (o.height - 16.0).max(16.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-up",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↑"),
                        None,
                        20.0,
                        9.0,
                        idx + 1 >= o_len,
                        move |s| {
                            if idx + 1 < s.layout_designer_overlays.len() {
                                s.layout_designer_overlays.swap(idx, idx + 1);
                                s.layout_designer_selected_idx = Some(idx + 1);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/ov-dn",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↓"),
                        None,
                        20.0,
                        9.0,
                        idx == 0,
                        move |s| {
                            if idx > 0 {
                                s.layout_designer_overlays.swap(idx, idx - 1);
                                s.layout_designer_selected_idx = Some(idx - 1);
                            }
                        },
                    ))
                    .child(align_bar)
                    .child(spacer())
                    .child(skinned_button(
                        "ld/ov-rm",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.remove")),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            if idx < s.layout_designer_overlays.len() {
                                s.layout_designer_overlays.remove(idx);
                            }

                            s.layout_designer_selected_idx = None;
                        },
                    ))
            })
        }
        ("label", Some(idx)) if idx < s.layout_designer_text_labels.len() => {
            let tl = s.layout_designer_text_labels[idx].clone();
            fit_row(s, "ld/label", || {
                row()
                    .gap(5.0)
                    .center_y()
                    .child(
                        text(tr("app.label"))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.accent()),
                    )
                    .child(
                        row()
                            .w(140.0)
                            .h(24.0)
                            .px(6.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.layout_designer_label_text_edit, theme.ui_font(10.5, 500.0))
                                    .single_line()
                                    .label(tr("app.labelText"))
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.layout_designer_label_text_edit)
                                    .on_submit(move |s: &mut AppState, _| {
                                        if let Some(l) = s.layout_designer_text_labels.get_mut(idx) {
                                            l.text = s.layout_designer_label_text_edit.text.clone();
                                        }
                                    })
                                    .on_focus_lost(move |s: &mut AppState, _| {
                                        if let Some(l) = s.layout_designer_text_labels.get_mut(idx) {
                                            l.text = s.layout_designer_label_text_edit.text.clone();
                                        }
                                    }),
                            ),
                    )
                    .child(skinned_button(
                        "ld/lb-sz-",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("A-"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(l) = s.layout_designer_text_labels.get_mut(idx) {
                                l.font_size = (l.font_size - 2.0).max(8.0);
                            }
                        },
                    ))
                    .child(
                        text(format!("{:.0}px", tl.font_size))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(theme.modal_text_secondary()),
                    )
                    .child(skinned_button(
                        "ld/lb-sz+",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("A+"),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(l) = s.layout_designer_text_labels.get_mut(idx) {
                                l.font_size = (l.font_size + 2.0).min(48.0);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/lb-b",
                        theme,
                        &s.assets,
                        if tl.bold { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some("B"),
                        None,
                        20.0,
                        9.5,
                        false,
                        move |s| {
                            if let Some(l) = s.layout_designer_text_labels.get_mut(idx) {
                                l.bold = !l.bold;
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/lb-al",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(&tr_args("app.align2", &[("align", &tl.align)])),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            if let Some(l) = s.layout_designer_text_labels.get_mut(idx) {
                                l.align = match l.align.as_str() {
                                    "left" => "center".to_string(),
                                    "center" => "right".to_string(),
                                    _ => "left".to_string(),
                                };
                            }
                        },
                    ))
                    .child(align_bar)
                    .child(spacer())
                    .child(skinned_button(
                        "ld/lb-rm",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.remove")),
                        None,
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            if idx < s.layout_designer_text_labels.len() {
                                s.layout_designer_text_labels.remove(idx);
                            }

                            s.layout_designer_selected_idx = None;
                        },
                    ))
            })
        }
        (_, Some(idx)) if idx < s.layout_designer_controls.len() => {
            let (pk, x, y, kind) = s.layout_designer_controls[idx].clone();
            let c_len = s.layout_designer_controls.len();
            fit_row(s, "ld/control", || {
                row()
                    .gap(5.0)
                    .center_y()
                    .child(
                        text(format!("{pk} ({:.0}, {:.0})", x, y))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.accent()),
                    )
                    .child(skinned_button(
                        "ld/type-k",
                        theme,
                        &s.assets,
                        if kind == "knob" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.knob")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer_controls.get_mut(idx) {
                                c.3 = "knob".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/type-s",
                        theme,
                        &s.assets,
                        if kind == "slider" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.slider")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer_controls.get_mut(idx) {
                                c.3 = "slider".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/type-t",
                        theme,
                        &s.assets,
                        if kind == "toggle" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.toggle")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer_controls.get_mut(idx) {
                                c.3 = "toggle".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/type-d",
                        theme,
                        &s.assets,
                        if kind == "dropdown" {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("common.dropdown")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if let Some(c) = s.layout_designer_controls.get_mut(idx) {
                                c.3 = "dropdown".into();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/c-zup",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↑"),
                        None,
                        20.0,
                        9.0,
                        idx + 1 >= c_len,
                        move |s| {
                            push_ld_undo(s);

                            if idx + 1 < s.layout_designer_controls.len() {
                                s.layout_designer_controls.swap(idx, idx + 1);
                                s.layout_designer_selected_idx = Some(idx + 1);
                            }
                        },
                    ))
                    .child(skinned_button(
                        "ld/c-zdn",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("Z↓"),
                        None,
                        20.0,
                        9.0,
                        idx == 0,
                        move |s| {
                            push_ld_undo(s);

                            if idx > 0 {
                                s.layout_designer_controls.swap(idx, idx - 1);
                                s.layout_designer_selected_idx = Some(idx - 1);
                            }
                        },
                    ))
                    .child(align_bar)
                    .child(spacer())
                    .child(skinned_button(
                        "ld/rm-ctrl",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.remove")),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            push_ld_undo(s);

                            if idx < s.layout_designer_controls.len() {
                                s.layout_designer_controls.remove(idx);
                            }

                            s.layout_designer_selected_idx = None;
                        },
                    ))
            })
        }
        _ => text(if snap_grid {
            tr("app.dragControlsOverlaysOrLabels")
        } else {
            tr("app.dragElementsFreelyGridSnap")
        })
        .font(theme.ui_font(10.0, 400.0))
        .color(theme.modal_text_muted())
        .w_full()
        .wrap(),
    };

    // Add elements & unplaced parameters bar
    let mut add_bar = row()
        .w_full()
        .gap(4.0)
        .flex_wrap()
        .center_y()
        .child(skinned_button(
            "ld/add-lbl",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("common.textLabel")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                let n = s.layout_designer_text_labels.len();
                s.layout_designer_text_labels.push(LayoutTextLabel {
                    id: format!("lbl-{n}"),
                    text: tr("common.title").to_string(),
                    x: 24.0,
                    y: 20.0 + (n as f32 * 22.0),
                    font_size: 16.0,
                    bold: true,
                    color: "#ffffff".to_string(),
                    align: "left".to_string(),
                });
                s.layout_designer_selected_kind = "label".to_string();
                s.layout_designer_selected_idx = Some(n);
                s.layout_designer_label_text_edit = TextEdit::new(tr("common.title"));
            },
        ))
        .child(skinned_button(
            "ld/add-rect",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("app.rectOverlay")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                let n = s.layout_designer_overlays.len();
                s.layout_designer_overlays.push(LayoutOverlay {
                    id: format!("ov-{n}"),
                    x: 24.0,
                    y: 24.0,
                    width: 140.0,
                    height: 64.0,
                    visibility_mode: "always".to_string(),
                    toggle_bypass_on_click: false,
                    background_color: "#222733".to_string(),
                    background_opacity: 0.55,
                    border_color: "#60a5fa".to_string(),
                    border_width: 1.0,
                    border_radius: 8.0,
                    image_id: String::new(),
                    image_fit: "contain".to_string(),
                });
                s.layout_designer_selected_kind = "overlay".to_string();
                s.layout_designer_selected_idx = Some(n);
            },
        ))
        .child(skinned_button(
            "ld/add-bypass",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("app.bypassFootswitch")),
            None,
            20.0,
            9.0,
            false,
            |s| {
                let n = s.layout_designer_overlays.len();
                s.layout_designer_overlays.push(LayoutOverlay {
                    id: format!("bypass-{n}"),
                    x: (s.layout_designer_w * 0.5 - 32.0).max(8.0),
                    y: (s.layout_designer_h - 72.0).max(8.0),
                    width: 64.0,
                    height: 64.0,
                    visibility_mode: "always".to_string(),
                    toggle_bypass_on_click: true,
                    background_color: "#ef4444".to_string(),
                    background_opacity: 0.25,
                    border_color: "#ef4444".to_string(),
                    border_width: 1.5,
                    border_radius: 32.0,
                    image_id: String::new(),
                    image_fit: "contain".to_string(),
                });
                s.layout_designer_selected_kind = "overlay".to_string();
                s.layout_designer_selected_idx = Some(n);
            },
        ));

    if let Some(info) = s.client.find_effect_type(&s.layout_designer_effect_type) {
        if info.requires_resource || !info.resource_type.is_empty() {
            let rkey = format!(
                "__resource__:{}",
                if info.resource_type.is_empty() {
                    "nam"
                } else {
                    info.resource_type.as_str()
                }
            );

            if !s.layout_designer_controls.iter().any(|c| c.0 == rkey) {
                add_bar = add_bar.child(skinned_button(
                    "ld/add-res",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-plus"),
                    Some(tr("app.resourcePicker")),
                    None,
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        push_ld_undo(s);
                        s.layout_designer_controls
                            .push((rkey.clone(), 24.0, 16.0, "resource".to_string()));
                    },
                ));
            }
        }

        for p in &info.parameters {
            if !s.layout_designer_controls.iter().any(|c| c.0 == p.key) {
                let pk = p.key.clone();
                add_bar = add_bar.child(skinned_button(
                    &format!("ld/add/{pk}"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-plus"),
                    Some(&p.name),
                    None,
                    22.0,
                    9.0,
                    false,
                    move |s| {
                        push_ld_undo(s);
                        let n = s.layout_designer_controls.len() as f32;
                        s.layout_designer_controls.push((
                            pk.clone(),
                            40.0 + (n % 5.0) * 96.0,
                            48.0 + (n / 5.0).floor() * 96.0,
                            "knob".to_string(),
                        ));
                    },
                ));
            }
        }
    }

    // Image Library Picker drawer (when toggled open)
    let img_picker = if s.layout_designer_img_picker_open {
        let cats = ["all", "backgrounds", "knobs", "switches", "overlays", "general"];
        let mut cat_bar = row().w_full().gap(4.0).center_y().flex_wrap().child(
            text(tr("app.imageLibrary"))
                .font(theme.ui_font(9.0, 700.0))
                .color(theme.accent()),
        );

        for c in cats {
            let active = s.layout_designer_img_cat == c;
            cat_bar = cat_bar.child(skinned_button(
                &format!("ld/ic/{c}"),
                theme,
                &s.assets,
                if active { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some(c),
                None,
                18.0,
                8.5,
                false,
                move |s| {
                    s.layout_designer_img_cat = c.to_string();
                },
            ));
        }

        cat_bar = cat_bar
            .child(spacer())
            .child(skinned_button(
                "ld/ic-up",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-folder"),
                Some(tr("app.uploadNew")),
                None,
                20.0,
                9.0,
                false,
                |s| {
                    let lid = s.layout_designer_id.clone();
                    let tgt = s.layout_designer_img_target.clone();
                    s.proto.browse_layout_image(&lid, &tgt);
                },
            ))
            .child(skinned_button(
                "ld/ic-clr",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("app.clearBg")),
                None,
                20.0,
                9.0,
                s.layout_designer_bg_image_id.is_empty(),
                |s| {
                    s.layout_designer_bg_image_id.clear();
                },
            ));
        let mut thumbs = row().w_full().gap(6.0).flex_wrap();

        for img in s
            .client
            .ext
            .layout_images
            .iter()
            .filter(|im| {
                s.layout_designer_img_cat == "all" || im.category.eq_ignore_ascii_case(&s.layout_designer_img_cat)
            })
            .take(24)
        {
            let iid = img.id.clone();
            let iid_cat = img.id.clone();
            let active = s.layout_designer_bg_image_id == img.id;
            let px_opt = s
                .proto
                .resolve_layout_image(&img.id)
                .and_then(|p| s.assets.image_abs_sized(&p, 72.0));
            let next_cat = if img.category == "backgrounds" {
                "general"
            } else {
                "backgrounds"
            };
            let mut tile = col()
                .key(format!("ld/img/{}", img.id))
                .w(88.0)
                .padding(4.0)
                .gap(3.0)
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { theme.input() })
                .border(1.0, if active { theme.accent() } else { theme.modal_border() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if s.layout_designer_img_target == "overlay" && s.layout_designer_selected_kind == "overlay" {
                        if let Some(oi) = s.layout_designer_selected_idx {
                            if let Some(ov) = s.layout_designer_overlays.get_mut(oi) {
                                ov.image_id = iid.clone();
                            }
                        }
                    } else {
                        s.layout_designer_bg_image_id = iid.clone();
                    }
                });

            if let Some(px) = px_opt {
                tile = tile.child(
                    el().w(80.0)
                        .h(42.0)
                        .radius(4.0)
                        .clip_rounded(4.0)
                        .pixels_fit(&px, SurfaceFit::Fill),
                );
            }

            tile = tile.child(
                text(if img.file_name.is_empty() {
                    img.id.as_str()
                } else {
                    img.file_name.as_str()
                })
                .font(theme.ui_font(8.5, 500.0))
                .color(theme.modal_text())
                .truncate(),
            );

            if !img.credit.is_empty() || !img.license.is_empty() {
                tile = tile.child(
                    text(format!("{} {}", img.license, img.credit))
                        .font(theme.ui_font(7.5, 400.0))
                        .color(theme.modal_text_muted())
                        .truncate(),
                );
            } else if !img.factory {
                tile = tile.child(skinned_button(
                    &format!("ld/imgcat/{}", img.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(&img.category),
                    None,
                    16.0,
                    7.5,
                    false,
                    move |s| {
                        s.proto.set_layout_image_category(&iid_cat, next_cat);
                    },
                ));
            }

            thumbs = thumbs.child(tile);
        }

        col()
            .w_full()
            .h(150.0)
            .padding(8.0)
            .gap(6.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(cat_bar)
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(thumbs),
            )
    } else {
        el()
    };

    let title = text(tr("app.customEffectLayoutDesigner"))
        .font(theme.title_font(15.0))
        .color(theme.modal_text());
    let tools = |head: El| {
        head.child(skinned_button(
            "ld/mode-prev",
            theme,
            &s.assets,
            if s.layout_designer_preview {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some("ui-play"),
            Some(if s.layout_designer_preview {
                tr("app.livePreview")
            } else {
                tr("common.preview")
            }),
            None,
            24.0,
            9.5,
            false,
            |s| {
                s.layout_designer_preview = !s.layout_designer_preview;
            },
        ))
        .child(skinned_button(
            "ld/z-",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("-"),
            Some(20.0),
            22.0,
            9.5,
            zoom <= 0.5,
            |s| s.layout_designer_zoom = (s.layout_designer_zoom - 0.25).max(0.5),
        ))
        .child(
            text(format!("{:.0}%", zoom * 100.0))
                .font(theme.ui_font(9.5, 600.0))
                .color(theme.modal_text_secondary()),
        )
        .child(skinned_button(
            "ld/z+",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("+"),
            Some(20.0),
            22.0,
            9.5,
            zoom >= 1.5,
            |s| s.layout_designer_zoom = (s.layout_designer_zoom + 0.25).min(1.5),
        ))
        .child(skinned_button(
            "ld/h-undo",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-undo"),
            None,
            Some(24.0),
            24.0,
            11.0,
            s.layout_designer_undo.is_empty(),
            |s| {
                if let Some(prev) = s.layout_designer_undo.pop() {
                    s.layout_designer_redo.push(s.layout_designer_controls.clone());
                    s.layout_designer_controls = prev;
                }
            },
        ))
        .child(skinned_button(
            "ld/h-redo",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-redo"),
            None,
            Some(24.0),
            24.0,
            11.0,
            s.layout_designer_redo.is_empty(),
            |s| {
                if let Some(next) = s.layout_designer_redo.pop() {
                    s.layout_designer_undo.push(s.layout_designer_controls.clone());
                    s.layout_designer_controls = next;
                }
            },
        ))
        .child(spacer())
        .child(skinned_button(
            "ld/dup",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-copy"),
            Some(tr("common.duplicate")),
            None,
            24.0,
            9.5,
            false,
            |s| {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(1);
                s.layout_designer_id = format!("layout-{ts}");
                s.layout_designer_name = TextEdit::new(&tr_args(
                    "common.copy",
                    &[("forkedFrom", &s.layout_designer_name.text.trim())],
                ));
                s.client.set_toast(tr("app.duplicatedDraftAsNewLayout").to_string());
            },
        ))
        .child(skinned_button(
            "ld/reset",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(tr("common.reset")),
            None,
            24.0,
            9.5,
            false,
            |s| {
                s.ask_confirm(
                    tr("common.reset"),
                    tr("common.discardUnsavedChanges"),
                    tr("common.reset"),
                    crate::app_state::ConfirmAction::ResetLayoutDesigner,
                );
            },
        ))
    };
    let close = skinned_button(
        "ld/x",
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(24.0),
        24.0,
        12.0,
        false,
        |s| request_close_layout_designer(s),
    );
    let header = if s.is_narrow() {
        let tools = fit_row(s, "ld/head", || tools(row().gap(6.0).center_y()));
        col()
            .w_full()
            .gap(8.0)
            .child(row().w_full().center_y().child(title).child(spacer()).child(close))
            .child(tools)
    } else {
        tools(row().w_full().center_y().gap(6.0).child(title)).child(close)
    };
    let card = col()
        .key("ld/card")
        .w(s.fit_w(820.0))
        .max_h(s.fit_h((s.viewport[1] - 32.0).max(480.0)))
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(8.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(fit_row(s, "ld/bar", || {
            row()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .w(170.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.layout_designer_name, theme.ui_font(11.0, 600.0))
                                .single_line()
                                .label(tr("common.layoutName"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.layout_designer_name),
                        ),
                )
                .child(
                    row()
                        .w(84.0)
                        .h(26.0)
                        .px(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.layout_designer_bg_hex, theme.ui_font(10.5, 500.0))
                                .single_line()
                                .label(tr("app.bgHex"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.layout_designer_bg_hex),
                        ),
                )
                .child(
                    row()
                        .w(140.0)
                        .h(26.0)
                        .px(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.layout_designer_bg_grad, theme.ui_font(10.0, 400.0))
                                .single_line()
                                .label(tr("common.gradient"))
                                .placeholder(tr("app.gradient111333"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.layout_designer_bg_grad),
                        ),
                )
                .child(skinned_button(
                    "ld/img-lib",
                    theme,
                    &s.assets,
                    if s.layout_designer_img_picker_open {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-folder"),
                    Some(tr("app.images")),
                    None,
                    24.0,
                    9.5,
                    false,
                    |s| {
                        s.layout_designer_img_picker_open = !s.layout_designer_img_picker_open;
                        s.proto.send("requestLayoutImages", json!({}));
                    },
                ))
                .child(skinned_button(
                    "ld/shadow",
                    theme,
                    &s.assets,
                    if s.layout_designer_shadow_enabled {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.shadow")),
                    None,
                    24.0,
                    9.5,
                    false,
                    |s| {
                        s.layout_designer_shadow_enabled = !s.layout_designer_shadow_enabled;
                    },
                ))
                .child(skinned_button(
                    "ld/scale-m",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(&s.layout_designer_scaling_mode),
                    None,
                    24.0,
                    9.0,
                    false,
                    |s| {
                        s.layout_designer_scaling_mode = match s.layout_designer_scaling_mode.as_str() {
                            "fit-width" => "fit".to_string(),
                            "fit" => "fixed".to_string(),
                            _ => "fit-width".to_string(),
                        };
                    },
                ))
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(toggle_switch(
                            "ld/def-ctrl",
                            theme,
                            s.layout_designer_use_default,
                            false,
                            |s| {
                                s.layout_designer_use_default = !s.layout_designer_use_default;
                            },
                        ))
                        .child(
                            text(tr("app.defaultCtrls"))
                                .font(theme.ui_font(9.5, 500.0))
                                .color(theme.modal_text_secondary()),
                        ),
                )
                .child(skinned_button(
                    "ld/snap",
                    theme,
                    &s.assets,
                    if snap_grid {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some("8px"),
                    None,
                    24.0,
                    9.0,
                    false,
                    |s| {
                        s.layout_designer_snap_grid = !s.layout_designer_snap_grid;
                    },
                ))
                .child(
                    text(format!("{:.0}×{:.0}", s.layout_designer_w, s.layout_designer_h))
                        .font(theme.ui_font(9.5, 600.0))
                        .color(theme.modal_text_muted()),
                )
                .child(skinned_button(
                    "ld/w-",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("W-"),
                    None,
                    20.0,
                    8.5,
                    s.layout_designer_w <= 280.0,
                    |s| s.layout_designer_w = (s.layout_designer_w - 40.0).max(280.0),
                ))
                .child(skinned_button(
                    "ld/w+",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("W+"),
                    None,
                    20.0,
                    8.5,
                    s.layout_designer_w >= 880.0,
                    |s| s.layout_designer_w = (s.layout_designer_w + 40.0).min(880.0),
                ))
                .child(skinned_button(
                    "ld/h-",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("H-"),
                    None,
                    20.0,
                    8.5,
                    s.layout_designer_h <= 180.0,
                    |s| s.layout_designer_h = (s.layout_designer_h - 20.0).max(180.0),
                ))
                .child(skinned_button(
                    "ld/h+",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("H+"),
                    None,
                    20.0,
                    8.5,
                    s.layout_designer_h >= 520.0,
                    |s| s.layout_designer_h = (s.layout_designer_h + 20.0).min(520.0),
                ))
        }))
        .child(img_picker)
        .child(if cw > s.fit_w(820.0) - 32.0 {
            // Wider than the dialog: it scrolls sideways in place of being cut off.
            row()
                .key("ld/stage-scroll")
                .w_full()
                .min_w(0.0)
                .scroll_x()
                .child(stage_box)
        } else {
            el().w_full().center().child(stage_box)
        })
        .child(inspector)
        .child(add_bar)
        .child(if !s.layout_designer_save_error.is_empty() {
            el().w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(set_alpha(theme.error(), 0.14))
                .border(1.0, theme.error())
                .child(
                    text(tr_args(
                        "common.saveFailed",
                        &[("message", &s.layout_designer_save_error)],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.error()),
                )
        } else {
            el()
        })
        .child(fit_row(s, "ld/foot", || {
            row()
                .gap(8.0)
                .child(skinned_button(
                    "ld/export",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-save"),
                    Some(tr("app.exportZip")),
                    None,
                    28.0,
                    10.5,
                    false,
                    |s| {
                        let lj = build_designer_layout_json(s);
                        let safe: String = s
                            .layout_designer_name
                            .text
                            .trim()
                            .chars()
                            .map(|c| {
                                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                                    c
                                } else {
                                    '_'
                                }
                            })
                            .collect();
                        let stem = if safe.is_empty() { "layout" } else { safe.as_str() };
                        let fname = format!("{stem}.sgfxlayout.zip");
                        s.proto.export_effect_layout(&fname, lj);
                    },
                ))
                .child(skinned_button(
                    "ld/import",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-folder"),
                    Some(tr("common.import")),
                    None,
                    28.0,
                    10.5,
                    false,
                    |s| {
                        let lid = s.layout_designer_id.clone();
                        s.proto.import_effect_layout(&lid);
                    },
                ))
                .child({
                    let del_et = s.layout_designer_effect_type.clone();
                    let del_lid = s.layout_designer_id.clone();
                    let del_bid = s.layout_designer_blend_id.clone();
                    let del_nm = s.layout_designer_name.text.clone();
                    let exists_saved = !del_lid.is_empty()
                        && s.client
                            .ext
                            .layout_library
                            .by_effect_type
                            .values()
                            .any(|entries| entries.iter().any(|e| !e.is_factory && e.layout.layout_id == del_lid));
                    skinned_button(
                        "ld/del-lay",
                        theme,
                        &s.assets,
                        ButtonLook::Danger,
                        Some("ui-trash"),
                        Some(tr("common.delete")),
                        None,
                        28.0,
                        10.5,
                        !exists_saved,
                        move |s| {
                            s.layout_designer_open = false;
                            s.ask_confirm(
                                tr("app.deleteCustomLayout"),
                                tr_args("common.deleteLayout2", &[("name", &del_nm)]),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteLayout(
                                    del_et.clone(),
                                    del_lid.clone(),
                                    del_bid.clone(),
                                ),
                            );
                        },
                    )
                })
                .child(spacer())
                .child(skinned_button(
                    "ld/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        request_close_layout_designer(s);
                    },
                ))
                .child(skinned_button(
                    "ld/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(if s.layout_designer_saving {
                        tr("common.saving")
                    } else {
                        tr("common.saveLayout")
                    }),
                    None,
                    28.0,
                    11.0,
                    s.layout_designer_saving || s.layout_designer_name.text.trim().is_empty(),
                    |s| {
                        let lj = build_designer_layout_json(s);
                        let bid_opt = if s.layout_designer_blend_id.is_empty() {
                            None
                        } else {
                            Some(s.layout_designer_blend_id.as_str())
                        };
                        s.layout_designer_save_error.clear();
                        s.layout_designer_saving = true;
                        s.client.ext.layout_save_status = None;
                        s.proto
                            .patch_effect_layout(&s.layout_designer_effect_type, &s.layout_designer_id, bid_opt, lj);
                    },
                ))
        }));

    el().key("ld/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            request_close_layout_designer(s);
        })
        .child(card)
}

// ── 4. Custom WASM Effect Save / Designer Modal ────────────────────────────────

pub fn build_wasm_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.wasm_designer_open {
        return el();
    }

    let cats = [
        "utility",
        "drive",
        "eq",
        "modulation",
        "delay",
        "reverb",
        "dynamics",
        "amp",
    ];
    let mut cat_row = row().w_full().gap(4.0).flex_wrap();

    for c in cats {
        let active = s.wasm_designer_category == c;
        cat_row = cat_row.child(skinned_button(
            &format!("wd/cat/{c}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(c),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.wasm_designer_category = c.to_string();
            },
        ));
    }

    let card = col()
        .key("wasm-ed/card")
        .w(s.fit_w(540.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("app.saveCustomWasmEffect"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "wd/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| s.wasm_designer_open = false,
                )),
        )
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.wasm_designer_name, theme.ui_font(12.0, 600.0))
                        .single_line()
                        .label(tr("app.customEffectName"))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.wasm_designer_name),
                ),
        )
        .child(cat_row)
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.wasm_designer_desc, theme.ui_font(11.5, 400.0))
                        .single_line()
                        .label(tr("common.description"))
                        .placeholder(tr("app.describeYourWasmEffect"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.wasm_designer_desc),
                ),
        )
        .child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.wasm_designer_tags, theme.ui_font(11.0, 400.0))
                        .single_line()
                        .label(tr("common.commaSeparatedTags"))
                        .placeholder(tr("app.tagsEGFuzzVintage"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.wasm_designer_tags),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .flex_wrap()
                .gap(8.0)
                .child(skinned_button(
                    "wd/imp",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-folder"),
                    Some(tr("app.importBundle")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| {
                        let nid = s.wasm_designer_node_id.clone();
                        s.proto.import_generated_custom_effect(&nid);
                    },
                ))
                .child({
                    let wasm_path: Option<String> = s
                        .client
                        .active_preset
                        .as_ref()
                        .and_then(|p| p.graph.find_node(&s.wasm_designer_node_id))
                        .and_then(|n| n.resource_at(0))
                        .and_then(|r| {
                            if !r.file_path.is_empty() {
                                Some(r.file_path.clone())
                            } else {
                                s.client
                                    .find_library_resource("wasm", &r.resource_id)
                                    .map(|lr| lr.file_path.clone())
                            }
                        })
                        .filter(|p| !p.is_empty() && std::path::Path::new(p).is_file());
                    let has_wasm = wasm_path.is_some();
                    skinned_button(
                        "wd/exp",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-save"),
                        Some(tr("app.exportBundle")),
                        None,
                        26.0,
                        10.0,
                        s.wasm_designer_name.text.trim().is_empty() || !has_wasm,
                        move |s| {
                            let Some(ref wp) = wasm_path else { return };
                            let Ok(wasm_bytes) = std::fs::read(wp) else {
                                s.client.set_toast(tr("library.fileNotFound").to_string());
                                return;
                            };
                            let name = s.wasm_designer_name.text.trim().to_string();
                            let tags: Vec<String> = s
                                .wasm_designer_tags
                                .text
                                .split(',')
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();
                            let manifest = json!({
                                "formatVersion": 1,
                                "name": name,
                                "category": s.wasm_designer_category,
                                "description": s.wasm_designer_desc.text.trim(),
                                "tags": tags,
                                "wasmFile": "effect.wasm",
                            });
                            let m_bytes = serde_json::to_vec_pretty(&manifest).unwrap_or_default();
                            let zip_bytes = crate::protocol_ext::write_namz_archive(&[
                                ("manifest.json", &m_bytes),
                                ("effect.wasm", &wasm_bytes),
                            ]);
                            let safe: String = name
                                .chars()
                                .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
                                .collect();
                            let stem = if safe.is_empty() {
                                "custom_effect"
                            } else {
                                safe.as_str()
                            };
                            s.proto.export_generated_custom_effect_bundle(
                                &format!("{stem}.custom-effect.zip"),
                                &zip_bytes,
                            );
                        },
                    )
                })
                .child(spacer())
                .child(skinned_button(
                    "wd/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| s.wasm_designer_open = false,
                ))
                .child(skinned_button(
                    "wd/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("app.saveToLibrary")),
                    None,
                    28.0,
                    11.0,
                    s.wasm_designer_name.text.trim().is_empty(),
                    |s| {
                        let nid = s.wasm_designer_node_id.clone();
                        let name = s.wasm_designer_name.text.trim().to_string();
                        let cat = s.wasm_designer_category.clone();
                        let desc = s.wasm_designer_desc.text.trim().to_string();
                        let tags: Vec<String> = s
                            .wasm_designer_tags
                            .text
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();
                        s.proto.save_current_custom_effect(&nid, &name, &cat, &desc, &tags);
                        s.wasm_designer_open = false;
                    },
                )),
        );

    el().key("wasm-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.wasm_designer_open = false)
        .child(card)
}

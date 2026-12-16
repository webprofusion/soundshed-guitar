#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model_ext::{
    BlendModelMapping, CompositeExposedParam, CompositeExposedResource,
};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button, toggle_switch};
use rune::{Color, Cursor, Drag, El, Phase, ScrollSpec, SurfaceFit, TextEdit, Tx, col, el, row, spacer, text, text_input};
use serde_json::json;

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
                format!("{} (Copy)", l.name)
            } else {
                l.name.clone()
            });
            s.layout_designer_w = l.width.clamp(280.0, 900.0);
            s.layout_designer_h = l.height.clamp(180.0, 520.0);
            s.layout_designer_use_default = l.use_default_controls;
            s.layout_designer_bg_image_id = l
                .backgrounds
                .iter()
                .find_map(|b| if b.bg_type == "image" && !b.value.is_empty() { Some(b.value.clone()) } else { None })
                .unwrap_or_default();
            s.layout_designer_bg_hex = TextEdit::new(
                l.backgrounds
                    .iter()
                    .find_map(|b| if b.bg_type == "color" && !b.value.is_empty() { Some(b.value.as_str()) } else { None })
                    .unwrap_or("#181B22"),
            );
            s.layout_designer_controls = l
                .controls
                .iter()
                .map(|c| (c.param_key.clone(), c.x, c.y, c.control_type.clone()))
                .collect();
            s.layout_designer_base_json = if l.raw_json.is_object() { Some(l.raw_json.clone()) } else { None };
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
    s.layout_designer_bg_image_id.clear();
    s.layout_designer_use_default = false;
    s.layout_designer_controls.clear();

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
        s.composite_editor_params = comp.exposed_params;
        s.composite_editor_resources = comp.exposed_resources;
    } else {
        let title = s.client.preset_title();
        s.composite_editor_name = TextEdit::new(&format!("{title} Composite"));
        s.composite_editor_category = "channel".to_string();
        s.composite_editor_desc = TextEdit::new("");
        s.composite_editor_params.clear();
        s.composite_editor_resources.clear();
    }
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

pub fn build_blend_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.blend_editor_open {
        return el();
    }
    let draft = &s.blend_editor_draft;

    let active_axis = if s.blend_new_param_key.is_empty() {
        "gain".to_string()
    } else {
        s.blend_new_param_key.clone()
    };
    let mut axis_row = row().w_full().gap(4.0).center_y().wrap()
        .child(text("EDIT AXIS:").font(theme.ui_font(9.0, 700.0).tracking(0.6)).color(theme.modal_text_muted()));
    for spec in &s.assets.shared.blend_param_specs {
        let ax = spec.id.clone();
        let on = active_axis == ax;
        axis_row = axis_row.child(skinned_button(
            &format!("be/ax/{ax}"),
            theme,
            &s.assets,
            if on { ButtonLook::Active } else { ButtonLook::Tool },
            None,
            Some(&spec.label),
            None,
            20.0,
            9.0,
            false,
            move |s| s.blend_new_param_key = ax.clone(),
        ));
    }

    let mapping_len = draft.model_mappings.len();
    let mut mapped_col = col().w_full().gap(6.0);
    for (idx, m) in draft.model_mappings.iter().enumerate() {
        let ax_v = m
            .parameters
            .get(&active_axis)
            .copied()
            .unwrap_or(if active_axis == "gain" { m.parameter_value } else { 0.5 });
        let trim_v = m.level_trim_db;
        let ax_d = active_axis.clone();
        let ax_u = active_axis.clone();
        let all_axes: String = m
            .parameters
            .iter()
            .map(|(k, v)| format!("{k}:{:.1}", v * 10.0))
            .collect::<Vec<_>>()
            .join(" ");
        mapped_col = mapped_col.child(
            row()
                .key(format!("be/m/{idx}"))
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(skinned_button(&format!("be/up/{idx}"), theme, &s.assets, ButtonLook::Tool, None, Some("↑"), Some(18.0), 20.0, 9.0, idx == 0, move |s| {
                    if idx > 0 && idx < s.blend_editor_draft.model_mappings.len() {
                        s.blend_editor_draft.model_mappings.swap(idx, idx - 1);
                    }
                }))
                .child(skinned_button(&format!("be/dn/{idx}"), theme, &s.assets, ButtonLook::Tool, None, Some("↓"), Some(18.0), 20.0, 9.0, idx + 1 >= mapping_len, move |s| {
                    if idx + 1 < s.blend_editor_draft.model_mappings.len() {
                        s.blend_editor_draft.model_mappings.swap(idx, idx + 1);
                    }
                }))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(text(m.name.as_str()).font(theme.ui_font(11.0, 600.0)).color(theme.modal_text()).truncate())
                        .child(text(all_axes).font(theme.ui_font(8.5, 400.0)).color(theme.modal_text_muted()).truncate()),
                )
                .child(text(format!("{active_axis}: {:.1}", ax_v * 10.0)).font(theme.ui_font(9.5, 600.0)).color(theme.accent()))
                .child(skinned_button(&format!("be/v-/{idx}"), theme, &s.assets, ButtonLook::Tool, None, Some("-"), Some(20.0), 20.0, 10.0, false, move |s| {
                    if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                        let cur = mm.parameters.get(&ax_d).copied().unwrap_or(mm.parameter_value);
                        let nv = (cur - 0.1).clamp(0.0, 1.0);
                        if ax_d == "gain" { mm.parameter_value = nv; }
                        mm.parameters.insert(ax_d.clone(), nv);
                    }
                }))
                .child(skinned_button(&format!("be/v+/{idx}"), theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(20.0), 20.0, 10.0, false, move |s| {
                    if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                        let cur = mm.parameters.get(&ax_u).copied().unwrap_or(mm.parameter_value);
                        let nv = (cur + 0.1).clamp(0.0, 1.0);
                        if ax_u == "gain" { mm.parameter_value = nv; }
                        mm.parameters.insert(ax_u.clone(), nv);
                    }
                }))
                .child(text(format!("Trim: {trim_v:+.1} dB")).font(theme.ui_font(9.5, 500.0)).color(theme.modal_text_secondary()))
                .child(skinned_button(&format!("be/t-/{idx}"), theme, &s.assets, ButtonLook::Tool, None, Some("-"), Some(20.0), 20.0, 10.0, false, move |s| {
                    if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                        mm.level_trim_db = (mm.level_trim_db - 0.5).clamp(-24.0, 24.0);
                    }
                }))
                .child(skinned_button(&format!("be/t+/{idx}"), theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(20.0), 20.0, 10.0, false, move |s| {
                    if let Some(mm) = s.blend_editor_draft.model_mappings.get_mut(idx) {
                        mm.level_trim_db = (mm.level_trim_db + 0.5).clamp(-24.0, 24.0);
                    }
                }))
                .child(skinned_button(&format!("be/rm/{idx}"), theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(20.0), 20.0, 10.0, false, move |s| {
                    if idx < s.blend_editor_draft.model_mappings.len() {
                        s.blend_editor_draft.model_mappings.remove(idx);
                    }
                })),
        );
    }
    if draft.model_mappings.is_empty() {
        mapped_col = mapped_col.child(
            text("No models added yet — pick 2 or more NAM captures from the library below.")
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_muted()),
        );
    }

    // Searchable NAM library list to add models (full library, no 40-item cap)
    let q = s.blend_editor_search.text.trim().to_lowercase();
    let mut nam_list = col().w_full().gap(3.0);
    if let Some(nams) = s.client.resources.get("nam") {
        for r in nams {
            if !q.is_empty() && !r.name.to_lowercase().contains(&q) && !r.gear.to_lowercase().contains(&q) {
                continue;
            }
            let already = draft.model_mappings.iter().any(|m| m.resource_id == r.id);
            let rid = r.id.clone();
            let rname = r.name.clone();
            let ax_add = active_axis.clone();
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
                    .child(text(r.name.as_str()).font(theme.ui_font(11.0, 500.0)).color(theme.modal_text()).truncate().grow(1.0).min_w(0.0))
                    .child(skinned_button(&format!("be/addb/{}", r.id), theme, &s.assets, if already { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-plus"), Some(if already { "Added" } else { "Add" }), None, 22.0, 9.5, already, move |s| {
                        let parsed = auto_parse_param_tokens(&rname);
                        let mut params = std::collections::BTreeMap::new();
                        let mut pval = (s.blend_editor_draft.model_mappings.len() as f64 * 0.25).clamp(0.0, 1.0);
                        for (k, v) in parsed {
                            if k == "gain" {
                                pval = v;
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
                    })),
            );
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
        .w(680.0)
        .max_h((s.viewport[1] - 48.0).max(400.0))
        .padding(18.0)
        .gap(10.0)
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
                .child(text("NAM Blend Editor").font(theme.title_font(15.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("be/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
                    s.blend_editor_open = false;
                })),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row().grow(1.0).h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                        text_input(&s.blend_editor_name, theme.ui_font(12.0, 600.0))
                            .label("Blend name")
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.blend_editor_name),
                    ),
                )
                .child(skinned_button("be/mode-i", theme, &s.assets, if draft.mode == "interpolate" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Interpolate"), None, 26.0, 10.0, false, |s| s.blend_editor_draft.mode = "interpolate".to_string()))
                .child(skinned_button("be/mode-s", theme, &s.assets, if draft.mode == "snap" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Snap"), None, 26.0, 10.0, false, |s| s.blend_editor_draft.mode = "snap".to_string()))
                .child(skinned_button("be/match-lvl", theme, &s.assets, ButtonLook::Edged, None, Some("Match Levels"), None, 26.0, 10.0, draft.model_mappings.len() < 2, |s| {
                    let models: Vec<serde_json::Value> = s.blend_editor_draft.model_mappings.iter().map(|m| json!({ "modelId": m.resource_id })).collect();
                    s.proto.blend_tool_action(json!({ "action": "matchLevels", "models": models }));
                }))
                .child(skinned_button("be/validate", theme, &s.assets, ButtonLook::Edged, Some("ui-check"), Some("Validate"), None, 26.0, 10.0, false, |s| {
                    let mappings: Vec<serde_json::Value> = s.blend_editor_draft.model_mappings.iter().map(|m| json!({ "modelId": m.resource_id, "modelName": m.name, "values": m.parameters })).collect();
                    s.proto.blend_tool_action(json!({ "action": "validate", "blend": { "mappings": mappings } }));
                }))
                .child(skinned_button("be/autofill", theme, &s.assets, ButtonLook::Edged, None, Some("Auto-Fill"), None, 26.0, 10.0, false, |s| {
                    let n = s.blend_editor_draft.model_mappings.len().max(1);
                    for (i, m) in s.blend_editor_draft.model_mappings.iter_mut().enumerate() {
                        let parsed = auto_parse_param_tokens(&m.name);
                        if !parsed.is_empty() {
                            for (k, v) in parsed {
                                if k == "gain" { m.parameter_value = v; }
                                m.parameters.insert(k, v);
                            }
                        } else {
                            let v = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.5 };
                            m.parameter_value = v;
                            m.parameters.insert("gain".to_string(), v);
                        }
                    }
                })),
        )
        .child(axis_row)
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
                    .child(text(format!("Matched loudness on {matched} model(s).")).font(theme.ui_font(10.5, 600.0)).color(theme.accent()).grow(1.0))
                    .child(skinned_button("be/apply-trims", theme, &s.assets, ButtonLook::Primary, None, Some("Apply Trims"), None, 22.0, 9.5, matched == 0, move |s| {
                        if let Some(obj) = trims.as_object() {
                            for m in &mut s.blend_editor_draft.model_mappings {
                                if let Some(t) = obj.get(&m.resource_id).and_then(|v| v.as_f64()) {
                                    m.level_trim_db = t;
                                }
                            }
                        }
                        s.client.ext.blend_tool_result = None;
                    }))
            } else if act == "validate" {
                let errs: Vec<&str> = bt.get("errors").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                let warns: Vec<&str> = bt.get("warnings").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                let msg = if !errs.is_empty() {
                    format!("Errors: {}", errs.join(" · "))
                } else if !warns.is_empty() {
                    format!("Warnings: {}", warns.join(" · "))
                } else {
                    "Blend looks good — no issues detected.".to_string()
                };
                let col_t = if !errs.is_empty() { theme.error() } else if !warns.is_empty() { theme.warning() } else { theme.success() };
                el().w_full().px(8.0).py(5.0).radius(6.0).fill(set_alpha(col_t, 0.14)).border(1.0, set_alpha(col_t, 0.45))
                    .child(text(msg).font(theme.ui_font(10.5, 600.0)).color(col_t).wrap())
            } else {
                el()
            }
        } else {
            el()
        })
        .child(text(format!("MAPPED MODELS ({})", draft.model_mappings.len())).font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
        .child(col().w_full().max_h(180.0).scroll(ScrollSpec::default()).child(mapped_col))
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            row()
                .w_full()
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
                        .label("Search NAM models to add")
                        .placeholder("Search NAM library to add models…", theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.blend_editor_search),
                ),
        )
        .child(col().w_full().grow(1.0).min_h(100.0).scroll(ScrollSpec::default()).child(nam_list))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(if let Some((del_id, del_name)) = existing_blend_id {
                    skinned_button("be/del", theme, &s.assets, ButtonLook::Danger, Some("ui-trash"), Some("Delete Blend"), None, 28.0, 10.5, false, move |s| {
                        s.blend_editor_open = false;
                        s.ask_confirm(
                            "Delete NAM Blend?",
                            format!("Delete '{del_name}' from your NAM Blends library?"),
                            "Delete",
                            crate::app_state::ConfirmAction::DeleteBlend(del_id.clone()),
                        );
                    })
                } else {
                    el()
                })
                .child(spacer())
                .child(skinned_button("be/cancel", theme, &s.assets, ButtonLook::Edged, None, Some("Cancel"), None, 28.0, 11.0, false, |s| {
                    s.blend_editor_open = false;
                }))
                .child(skinned_button("be/save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save Blend"), None, 28.0, 11.0, s.blend_editor_name.text.trim().is_empty() || draft.model_mappings.is_empty(), |s| {
                    let mut b = s.blend_editor_draft.clone();
                    b.name = s.blend_editor_name.text.trim().to_string();
                    if b.id.is_empty() {
                        b.id = format!("blend-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(1));
                    }
                    s.proto.save_blend_definition(&b);
                    s.blend_editor_open = false;
                    s.client.set_toast(format!("Saved NAM Blend '{}'", b.name));
                })),
        );

    el().key("blend-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.blend_editor_open = false)
        .child(card)
}

// ── 2. Composite Effect Editor Modal ───────────────────────────────────────────

pub fn build_composite_editor_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.composite_editor_open {
        return el();
    }
    let cats = ["channel", "amp", "drive", "eq", "modulation", "delay", "reverb", "dynamics", "utility"];
    let mut cat_row = row().w_full().gap(4.0).wrap();
    for c in cats {
        let active = s.composite_editor_category == c;
        cat_row = cat_row.child(skinned_button(&format!("ce/cat/{c}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(c), None, 22.0, 9.5, false, move |s| {
            s.composite_editor_category = c.to_string();
        }));
    }

    let mut params_list = col().w_full().gap(4.0);
    let mut res_list = col().w_full().gap(4.0);
    if let Some(p) = &s.client.active_preset {
        for node in &p.graph.nodes {
            if node.node_type == "input" || node.node_type == "output" || node.node_type == "splitter" || node.node_type == "mixer" {
                continue;
            }
            let dname = s.client.node_display_name(node);
            if let Some(info) = s.client.find_effect_type(&node.node_type) {
                for pr in &info.parameters {
                    if pr.advanced {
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
                            .child(text(label.clone()).font(theme.ui_font(11.0, 500.0)).color(theme.modal_text()).truncate().grow(1.0).min_w(0.0))
                            .child(skinned_button(&format!("ce/ptog/{}/{}", node.id, pr.key), theme, &s.assets, if exposed { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(if exposed { "Exposed" } else { "Expose" }), None, 22.0, 9.5, false, move |s| {
                                if let Some(pos) = s.composite_editor_params.iter().position(|ep| ep.node_id == nid && ep.node_param_key == pk) {
                                    s.composite_editor_params.remove(pos);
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
                                        curve: "linear".to_string(),
                                    });
                                }
                            })),
                    );
                }
                if info.requires_resource || !info.resource_type.is_empty() {
                    let rtype = if info.resource_type.is_empty() { "nam".to_string() } else { info.resource_type.clone() };
                    let exposed = s.composite_editor_resources.iter().any(|er| er.node_id == node.id);
                    let nid = node.id.clone();
                    let label = format!("{dname} ({})", rtype.to_uppercase());
                    res_list = res_list.child(
                        row()
                            .key(format!("ce/r/{}", node.id))
                            .w_full()
                            .px(8.0)
                            .py(4.0)
                            .gap(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(if exposed { theme.accent_tint() } else { theme.input() })
                            .child(text(label.clone()).font(theme.ui_font(11.0, 500.0)).color(theme.modal_text()).truncate().grow(1.0).min_w(0.0))
                            .child(skinned_button(&format!("ce/rtog/{}", node.id), theme, &s.assets, if exposed { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(if exposed { "Exposed" } else { "Expose" }), None, 22.0, 9.5, false, move |s| {
                                if let Some(pos) = s.composite_editor_resources.iter().position(|er| er.node_id == nid) {
                                    s.composite_editor_resources.remove(pos);
                                } else {
                                    s.composite_editor_resources.push(CompositeExposedResource {
                                        resource_id: format!("res_{nid}"),
                                        display_name: label.clone(),
                                        node_id: nid.clone(),
                                        resource_type: rtype.clone(),
                                        resource_index: 0,
                                        allow_browse_file: true,
                                    });
                                }
                            })),
                    );
                }
            }
        }
    }

    let card = col()
        .key("comp-ed/card")
        .w(620.0)
        .max_h((s.viewport[1] - 48.0).max(400.0))
        .padding(18.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("Composite Effect Editor").font(theme.title_font(15.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("ce/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
                    s.composite_editor_open = false;
                })),
        )
        .child(
            row().w_full().h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                text_input(&s.composite_editor_name, theme.ui_font(12.0, 600.0))
                    .label("Composite effect name")
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.composite_editor_name),
            ),
        )
        .child(cat_row)
        .child(
            row().w_full().h(28.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                text_input(&s.composite_editor_desc, theme.ui_font(11.5, 400.0))
                    .label("Description")
                    .placeholder("Describe this composite effect…", theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.composite_editor_desc),
            ),
        )
        .child(text(format!("EXPOSED PARAMETERS ({}) & RESOURCES ({})", s.composite_editor_params.len(), s.composite_editor_resources.len())).font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
        .child(col().w_full().grow(1.0).min_h(140.0).gap(6.0).scroll(ScrollSpec::default()).child(params_list).child(res_list))
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("ce/cancel-edit", theme, &s.assets, ButtonLook::Edged, None, Some("Close"), None, 28.0, 11.0, false, |s| {
                    // Sync draft edits back to the active composite editing session without discarding the session.
                    if s.client.ext.composite_edit.active {
                        let name = s.composite_editor_name.text.trim().to_string();
                        if !name.is_empty() {
                            s.client.ext.composite_edit.name = name.clone();
                            s.proto.update_active_composite_spec(
                                &name,
                                &s.composite_editor_category,
                                s.composite_editor_desc.text.trim(),
                                &[],
                                &s.composite_editor_params,
                                &s.composite_editor_resources,
                            );
                        }
                    }
                    s.composite_editor_open = false;
                }))
                .child(skinned_button("ce/save-new", theme, &s.assets, ButtonLook::Edged, Some("ui-save"), Some("Save as New"), None, 28.0, 11.0, s.composite_editor_name.text.trim().is_empty(), |s| {
                    let name = s.composite_editor_name.text.trim().to_string();
                    let cat = s.composite_editor_category.clone();
                    let desc = s.composite_editor_desc.text.trim().to_string();
                    s.proto.save_active_as_composite(true, "", &name, &cat, &desc, &[], &s.composite_editor_params, &s.composite_editor_resources);
                    s.composite_editor_open = false;
                }))
                .child(skinned_button("ce/save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save Composite"), None, 28.0, 11.0, s.composite_editor_name.text.trim().is_empty(), |s| {
                    let id = s.composite_editor_id.clone();
                    let name = s.composite_editor_name.text.trim().to_string();
                    let cat = s.composite_editor_category.clone();
                    let desc = s.composite_editor_desc.text.trim().to_string();
                    s.proto.save_active_as_composite(id.is_empty(), &id, &name, &cat, &desc, &[], &s.composite_editor_params, &s.composite_editor_resources);
                    s.composite_editor_open = false;
                })),
        );

    el().key("comp-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.composite_editor_open = false)
        .child(card)
}

// ── 3. Custom Effect Layout Designer Modal ─────────────────────────────────────

pub fn load_imported_layout_into_designer(
    s: &mut AppState,
    effect_type: &str,
    layout_id: &str,
    lv: serde_json::Value,
) {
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
    let name = lv.get("name").and_then(|x| x.as_str()).unwrap_or("Imported Layout").to_string();
    let w = lv.get("dimensions").and_then(|d| d.get("width")).and_then(|x| x.as_f64()).unwrap_or(560.0) as f32;
    let h = lv.get("dimensions").and_then(|d| d.get("height")).and_then(|x| x.as_f64()).unwrap_or(300.0) as f32;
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
            let x = c.get("position").and_then(|p| p.get("x")).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let y = c.get("position").and_then(|p| p.get("y")).and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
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
        s.layout_designer_effect_type = et;
        s.layout_designer_blend_id = bid;
        s.layout_designer_id = lid;
        s.layout_designer_name = TextEdit::new(&name);
        s.layout_designer_w = w.clamp(200.0, 4096.0);
        s.layout_designer_h = h.clamp(150.0, 4096.0);
        s.layout_designer_use_default = use_def;
        s.layout_designer_bg_hex = TextEdit::new(&bg_hex);
        s.layout_designer_bg_image_id = bg_img;
        s.layout_designer_controls = controls;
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
    if let Some(bg_c) = bgs.iter_mut().find(|b| b.get("type").and_then(|x| x.as_str()) == Some("color")) {
        bg_c["value"] = json!(hex_val);
    } else if !hex_val.is_empty() {
        bgs.insert(0, json!({ "layerIndex": 0, "type": "color", "value": hex_val, "opacity": 1.0 }));
    }
    if !s.layout_designer_bg_image_id.is_empty() {
        if let Some(bg_i) = bgs.iter_mut().find(|b| b.get("type").and_then(|x| x.as_str()) == Some("image")) {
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
    let mut controls: Vec<serde_json::Value> = s
        .layout_designer_controls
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
    // Preserve non-parameter (e.g. resource selector) controls that aren't edited in the simple canvas list
    for (idx, orig) in existing_controls.into_iter().enumerate() {
        if !used_existing[idx] && orig.get("bindingType").and_then(|v| v.as_str()) == Some("resource") {
            controls.push(orig);
        }
    }

    if let Some(obj) = root.as_object_mut() {
        obj.insert("effectType".into(), json!(s.layout_designer_effect_type));
        obj.insert("blendId".into(), json!(s.layout_designer_blend_id));
        obj.insert("layoutId".into(), json!(s.layout_designer_id));
        obj.insert("name".into(), json!(s.layout_designer_name.text.trim()));
        obj.insert("dimensions".into(), json!({ "width": s.layout_designer_w, "height": s.layout_designer_h }));
        obj.insert("useDefaultControls".into(), json!(s.layout_designer_use_default));
        obj.insert("backgrounds".into(), json!(bgs));
        obj.insert("controls".into(), json!(controls));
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
    let bg_col = crate::ui::layout_view::parse_css_color(s.layout_designer_bg_hex.text.trim()).unwrap_or_else(|| theme.surface());
    let cw = s.layout_designer_w.clamp(280.0, 660.0);
    let ch = s.layout_designer_h.clamp(180.0, 340.0);
    let snap_grid = s.layout_designer_snap_grid;

    let mut stage = el()
        .key("ld/canvas")
        .size(cw, ch)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(bg_col)
        .border(1.5, theme.modal_border());

    if !s.layout_designer_bg_image_id.is_empty() {
        if let Some(path) = s.proto.resolve_layout_image(&s.layout_designer_bg_image_id) {
            if let Some(px) = s.assets.image_abs_sized(&path, cw.max(ch)) {
                stage = stage.child(el().absolute(0.0, 0.0).size(cw, ch).pixels_fit(&px, SurfaceFit::Fill));
            }
        }
    }

    if s.layout_designer_use_default {
        stage = stage.child(
            el().absolute(0.0, 0.0)
                .size(cw, ch)
                .center()
                .child(
                    el().px(14.0)
                        .py(8.0)
                        .radius(6.0)
                        .fill(argb(0xBB10131A))
                        .child(text("Default Controls Backdrop Mode").font(theme.ui_font(12.0, 600.0)).color(Color::WHITE)),
                ),
        );
    } else {
        for (idx, (pk, x, y, kind)) in s.layout_designer_controls.iter().enumerate() {
            let sel = s.layout_designer_selected_idx == Some(idx);
            let orig_x = *x;
            let orig_y = *y;
            let max_x = (cw - 64.0).max(8.0);
            let max_y = (ch - 56.0).max(8.0);
            let tile = col()
                .key(format!("ld/ctrl/{idx}"))
                .absolute((*x).clamp(4.0, max_x), (*y).clamp(4.0, max_y))
                .size(64.0, 56.0)
                .center()
                .gap(2.0)
                .radius(8.0)
                .fill(if sel { set_alpha(theme.accent(), 0.28) } else { argb(0xCC161A22) })
                .border(if sel { 2.0 } else { 1.0 }, if sel { theme.accent() } else { set_alpha(Color::WHITE, 0.3) })
                .cursor(Cursor::Grab)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        s.layout_designer_selected_idx = Some(idx);
                        d.set_data_xy([orig_x, orig_y]);
                        push_ld_undo(s);
                    }
                    Phase::Move => {
                        let [sx, sy] = d.data_xy();
                        if let Some(c) = s.layout_designer_controls.get_mut(idx) {
                            let raw_x = sx + d.dx;
                            let raw_y = sy + d.dy;
                            let nx = if snap_grid { (raw_x / 8.0).round() * 8.0 } else { raw_x.round() };
                            let ny = if snap_grid { (raw_y / 8.0).round() * 8.0 } else { raw_y.round() };
                            c.1 = nx.clamp(4.0, max_x);
                            c.2 = ny.clamp(4.0, max_y);
                        }
                    }
                    Phase::Up => {}
                })
                .child(text(pk.as_str()).font(theme.ui_font(9.5, 700.0)).color(Color::WHITE).truncate())
                .child(text(kind.as_str()).font(theme.ui_font(8.0, 500.0)).color(theme.accent()));
            stage = stage.child(tile);
        }
    }

    // Inspector for selected control
    let inspector = if let Some(idx) = s.layout_designer_selected_idx {
        if let Some((pk, x, y, kind)) = s.layout_designer_controls.get(idx).cloned() {
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .wrap()
                .child(text(format!("Selected: {pk} ({:.0}, {:.0})", x, y)).font(theme.ui_font(11.0, 600.0)).color(theme.accent()))
                .child(skinned_button("ld/type-k", theme, &s.assets, if kind == "knob" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Knob"), None, 22.0, 9.5, false, move |s| { push_ld_undo(s); if let Some(c) = s.layout_designer_controls.get_mut(idx) { c.3 = "knob".into(); } }))
                .child(skinned_button("ld/type-s", theme, &s.assets, if kind == "slider" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Slider"), None, 22.0, 9.5, false, move |s| { push_ld_undo(s); if let Some(c) = s.layout_designer_controls.get_mut(idx) { c.3 = "slider".into(); } }))
                .child(skinned_button("ld/type-t", theme, &s.assets, if kind == "toggle" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Toggle"), None, 22.0, 9.5, false, move |s| { push_ld_undo(s); if let Some(c) = s.layout_designer_controls.get_mut(idx) { c.3 = "toggle".into(); } }))
                .child(skinned_button("ld/type-d", theme, &s.assets, if kind == "dropdown" { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Dropdown"), None, 22.0, 9.5, false, move |s| { push_ld_undo(s); if let Some(c) = s.layout_designer_controls.get_mut(idx) { c.3 = "dropdown".into(); } }))
                .child(spacer())
                .child(skinned_button("ld/rm-ctrl", theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), Some("Remove"), None, 22.0, 9.5, false, move |s| {
                    push_ld_undo(s);
                    if idx < s.layout_designer_controls.len() {
                        s.layout_designer_controls.remove(idx);
                    }
                    s.layout_designer_selected_idx = None;
                }))
        } else {
            el()
        }
    } else {
        text(if snap_grid {
            "Drag controls on the canvas (8px grid snap ON), or click a control to change its widget type."
        } else {
            "Drag controls freely on the canvas (grid snap OFF), or click a control to change its widget type."
        })
        .font(theme.ui_font(10.5, 400.0))
        .color(theme.modal_text_muted())
    };

    // Add unplaced parameters
    let mut add_bar = row().w_full().gap(4.0).wrap();
    if let Some(info) = s.client.find_effect_type(&s.layout_designer_effect_type) {
        for p in &info.parameters {
            if !s.layout_designer_controls.iter().any(|c| c.0 == p.key) {
                let pk = p.key.clone();
                add_bar = add_bar.child(skinned_button(&format!("ld/add/{pk}"), theme, &s.assets, ButtonLook::Tool, Some("ui-plus"), Some(&p.name), None, 20.0, 9.0, false, move |s| {
                    push_ld_undo(s);
                    let n = s.layout_designer_controls.len() as f32;
                    s.layout_designer_controls.push((pk.clone(), 40.0 + (n % 5.0) * 96.0, 48.0 + (n / 5.0).floor() * 96.0, "knob".to_string()));
                }));
            }
        }
    }

    let card = col()
        .key("ld/card")
        .w(740.0)
        .max_h((s.viewport[1] - 40.0).max(460.0))
        .padding(18.0)
        .gap(10.0)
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
                .child(text("Custom Effect Layout Designer").font(theme.title_font(15.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("ld/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| s.layout_designer_open = false)),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .wrap()
                .child(
                    row().w(220.0).h(28.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                        text_input(&s.layout_designer_name, theme.ui_font(11.5, 600.0))
                            .label("Layout name")
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.layout_designer_name),
                    ),
                )
                .child(
                    row().w(96.0).h(28.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                        text_input(&s.layout_designer_bg_hex, theme.ui_font(11.0, 500.0))
                            .label("Bg color hex")
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.layout_designer_bg_hex),
                    ),
                )
                .child(skinned_button("ld/bg-img", theme, &s.assets, ButtonLook::Edged, Some("ui-folder"), Some("Bg Image…"), None, 26.0, 10.0, false, |s| {
                    let lid = s.layout_designer_id.clone();
                    s.proto.browse_layout_image(&lid, "background");
                }))
                .child(if let Some(last_img) = s.client.ext.layout_images.last() {
                    let iid = last_img.id.clone();
                    let active = s.layout_designer_bg_image_id == iid;
                    skinned_button("ld/use-last-img", theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Tool }, None, Some(if active { "Clear Image" } else { "Use Picked Image" }), None, 26.0, 9.5, false, move |s| {
                        if s.layout_designer_bg_image_id == iid {
                            s.layout_designer_bg_image_id.clear();
                        } else {
                            s.layout_designer_bg_image_id = iid.clone();
                        }
                    })
                } else {
                    el()
                })
                .child(
                    row().gap(6.0).center_y()
                        .child(toggle_switch("ld/def-ctrl", theme, s.layout_designer_use_default, false, |s| {
                            s.layout_designer_use_default = !s.layout_designer_use_default;
                        }))
                        .child(text("Default Controls").font(theme.ui_font(10.5, 500.0)).color(theme.modal_text_secondary())),
                )
                .child(skinned_button("ld/snap", theme, &s.assets, if snap_grid { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Snap 8px"), None, 24.0, 9.5, false, |s| {
                    s.layout_designer_snap_grid = !s.layout_designer_snap_grid;
                }))
                .child(skinned_button("ld/undo", theme, &s.assets, ButtonLook::Tool, Some("ui-undo"), None, Some(24.0), 24.0, 11.0, s.layout_designer_undo.is_empty(), |s| {
                    if let Some(prev) = s.layout_designer_undo.pop() {
                        s.layout_designer_redo.push(s.layout_designer_controls.clone());
                        s.layout_designer_controls = prev;
                    }
                }))
                .child(skinned_button("ld/redo", theme, &s.assets, ButtonLook::Tool, Some("ui-redo"), None, Some(24.0), 24.0, 11.0, s.layout_designer_redo.is_empty(), |s| {
                    if let Some(next) = s.layout_designer_redo.pop() {
                        s.layout_designer_undo.push(s.layout_designer_controls.clone());
                        s.layout_designer_controls = next;
                    }
                }))
                .child(text(format!("W:{:.0}", s.layout_designer_w)).font(theme.ui_font(10.0, 600.0)).color(theme.modal_text_muted()))
                .child(skinned_button("ld/w-", theme, &s.assets, ButtonLook::Tool, None, Some("-"), Some(18.0), 20.0, 9.5, s.layout_designer_w <= 280.0, |s| s.layout_designer_w = (s.layout_designer_w - 40.0).max(280.0)))
                .child(skinned_button("ld/w+", theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(18.0), 20.0, 9.5, s.layout_designer_w >= 880.0, |s| s.layout_designer_w = (s.layout_designer_w + 40.0).min(880.0)))
                .child(text(format!("H:{:.0}", s.layout_designer_h)).font(theme.ui_font(10.0, 600.0)).color(theme.modal_text_muted()))
                .child(skinned_button("ld/h-", theme, &s.assets, ButtonLook::Tool, None, Some("-"), Some(18.0), 20.0, 9.5, s.layout_designer_h <= 180.0, |s| s.layout_designer_h = (s.layout_designer_h - 20.0).max(180.0)))
                .child(skinned_button("ld/h+", theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(18.0), 20.0, 9.5, s.layout_designer_h >= 520.0, |s| s.layout_designer_h = (s.layout_designer_h + 20.0).min(520.0))),
        )
        .child(el().w_full().center().child(stage))
        .child(inspector)
        .child(add_bar)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(skinned_button("ld/export", theme, &s.assets, ButtonLook::Edged, Some("ui-save"), Some("Export Zip"), None, 28.0, 10.5, false, |s| {
                    let lj = build_designer_layout_json(s);
                    let fname = format!("{}.sgfxlayout.zip", s.layout_designer_name.text.trim());
                    s.proto.export_effect_layout(&fname, lj);
                }))
                .child(skinned_button("ld/import", theme, &s.assets, ButtonLook::Edged, Some("ui-folder"), Some("Import…"), None, 28.0, 10.5, false, |s| {
                    let lid = s.layout_designer_id.clone();
                    s.proto.import_effect_layout(&lid);
                }))
                .child(spacer())
                .child(skinned_button("ld/cancel", theme, &s.assets, ButtonLook::Edged, None, Some("Close"), None, 28.0, 11.0, false, |s| s.layout_designer_open = false))
                .child(skinned_button("ld/save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save Layout"), None, 28.0, 11.0, s.layout_designer_name.text.trim().is_empty(), |s| {
                    let lj = build_designer_layout_json(s);
                    let bid_opt = if s.layout_designer_blend_id.is_empty() { None } else { Some(s.layout_designer_blend_id.as_str()) };
                    s.proto.patch_effect_layout(
                        &s.layout_designer_effect_type,
                        &s.layout_designer_id,
                        bid_opt,
                        lj,
                    );
                    s.layout_designer_open = false;
                })),
        );

    el().key("ld/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.layout_designer_open = false)
        .child(card)
}

// ── 4. Custom WASM Effect Save / Designer Modal ────────────────────────────────

pub fn build_wasm_designer_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.wasm_designer_open {
        return el();
    }
    let cats = ["utility", "drive", "eq", "modulation", "delay", "reverb", "dynamics", "amp"];
    let mut cat_row = row().w_full().gap(4.0).wrap();
    for c in cats {
        let active = s.wasm_designer_category == c;
        cat_row = cat_row.child(skinned_button(&format!("wd/cat/{c}"), theme, &s.assets, if active { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(c), None, 22.0, 9.5, false, move |s| {
            s.wasm_designer_category = c.to_string();
        }));
    }

    let card = col()
        .key("wasm-ed/card")
        .w(460.0)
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
                .child(text("Save Custom WASM Effect").font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("wd/x", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| s.wasm_designer_open = false)),
        )
        .child(
            row().w_full().h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                text_input(&s.wasm_designer_name, theme.ui_font(12.0, 600.0))
                    .label("Custom effect name")
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.wasm_designer_name),
            ),
        )
        .child(cat_row)
        .child(
            row().w_full().h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input()).border(1.0, theme.modal_border()).child(
                text_input(&s.wasm_designer_desc, theme.ui_font(11.5, 400.0))
                    .label("Description")
                    .placeholder("Describe your WASM effect…", theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.wasm_designer_desc),
            ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("wd/cancel", theme, &s.assets, ButtonLook::Edged, None, Some("Cancel"), None, 28.0, 11.0, false, |s| s.wasm_designer_open = false))
                .child(skinned_button("wd/save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save to Library"), None, 28.0, 11.0, s.wasm_designer_name.text.trim().is_empty(), |s| {
                    let nid = s.wasm_designer_node_id.clone();
                    let name = s.wasm_designer_name.text.trim().to_string();
                    let cat = s.wasm_designer_category.clone();
                    let desc = s.wasm_designer_desc.text.trim().to_string();
                    s.proto.save_current_custom_effect(&nid, &name, &cat, &desc, &[]);
                    s.wasm_designer_open = false;
                })),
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

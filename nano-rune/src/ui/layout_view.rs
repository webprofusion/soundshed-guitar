//! Native Rust Rune renderer for Custom Effect Layouts (`core/ui/ts/layoutRenderer.ts` parity).
//! Supports both `useDefaultControls: true` (custom backdrop/overlays + standard controls, e.g.
//! shipped Verbal & Chaos Engine factory layouts) and `useDefaultControls: false` (positioned
//! knobs, toggles, sliders, dropdowns, resource pickers, overlays, and text labels).

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::layouts::{EffectLayout, LayoutControl, compute_layout_scale};
use crate::model::*;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{
    icon_el, param_knob_sized, toggle_switch,
};
use rune::{Color, Cursor, Drag, El, Phase, SurfaceFit, Tx, col, el, row, text};

pub fn parse_css_color(raw: &str) -> Option<Color> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("transparent") {
        return None;
    }
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some(argb(0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)));
        }
        if hex.len() == 6 {
            let rgb = u32::from_str_radix(hex, 16).ok()?;
            return Some(argb(0xFF00_0000 | rgb));
        }
        if hex.len() == 8 {
            let rgba = u32::from_str_radix(hex, 16).ok()?;
            let a = rgba & 0xFF;
            let rgb = rgba >> 8;
            return Some(argb((a << 24) | rgb));
        }
    }
    if let Some(inner) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() >= 3 {
            let r = parts[0].parse::<f32>().ok()?.clamp(0.0, 255.0) as u32;
            let g = parts[1].parse::<f32>().ok()?.clamp(0.0, 255.0) as u32;
            let b = parts[2].parse::<f32>().ok()?.clamp(0.0, 255.0) as u32;
            let a = if parts.len() >= 4 {
                parts[3].parse::<f32>().ok()?.clamp(0.0, 1.0)
            } else {
                1.0
            };
            return Some(set_alpha(argb(0xFF00_0000 | (r << 16) | (g << 8) | b), a));
        }
    }
    None
}

/// Renders a resolved `EffectLayout` for `node`. When `layout.use_default_controls` is true,
/// `default_controls_el` is placed at `defaultControlsOffset` inside `defaultControlsArea`.
pub fn build_custom_layout_view(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    layout: &EffectLayout,
    avail_w: f32,
    theme: &Theme,
    default_controls_el: Option<El>,
) -> El {
    let eff_theme = if !layout.container_theme.is_empty() {
        Theme::by_name(&layout.container_theme)
    } else {
        theme.clone()
    };

    let (scale, centred) = compute_layout_scale(
        layout.width,
        layout.height,
        avail_w.max(320.0),
        (s.viewport[1] - 240.0).max(260.0),
        &layout.scaling,
    );
    let canvas_w = (layout.width * scale).round().max(160.0);
    let canvas_h = (layout.height * scale).round().max(100.0);

    let mut stage = el()
        .key(format!("custom-layout/{}/{}", node.id, layout.layout_id))
        .w(canvas_w)
        .h(canvas_h)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(eff_theme.surface());

    // Layer 0: Backgrounds (sorted by layerIndex)
    for (bg_idx, bg) in layout.backgrounds.iter().enumerate() {
        let opacity = bg.opacity.clamp(0.0, 1.0);
        if opacity <= 0.005 {
            continue;
        }
        match bg.bg_type.as_str() {
            "color" => {
                if let Some(c) = parse_css_color(&bg.value) {
                    stage = stage.child(
                        el().key(format!("cl-bg/{bg_idx}"))
                            .absolute(0.0, 0.0)
                            .w(canvas_w)
                            .h(canvas_h)
                            .fill(set_alpha(c, opacity)),
                    );
                }
            }
            "gradient" => {
                // Extract first two hex/rgb colors if present for linear gradient approximation
                let mut found: Vec<Color> = Vec::new();
                for tok in bg.value.split(|c: char| c == ',' || c == '(' || c == ')' || c == ' ') {
                    if let Some(c) = parse_css_color(tok) {
                        found.push(c);
                    }
                }
                if found.len() >= 2 {
                    stage = stage.child(
                        el().key(format!("cl-bg/{bg_idx}"))
                            .absolute(0.0, 0.0)
                            .w(canvas_w)
                            .h(canvas_h)
                            .gradient(set_alpha(found[0], opacity), set_alpha(found[1], opacity)),
                    );
                } else if let Some(c) = found.first().copied() {
                    stage = stage.child(
                        el().key(format!("cl-bg/{bg_idx}"))
                            .absolute(0.0, 0.0)
                            .w(canvas_w)
                            .h(canvas_h)
                            .fill(set_alpha(c, opacity)),
                    );
                }
            }
            "image" => {
                if let Some(abs_path) = s.proto.resolve_layout_image(&bg.value) {
                    if let Some(px) = s.assets.image_abs_sized(&abs_path, 1400.0) {
                        let fit = match bg.size.as_str() {
                            "contain" => SurfaceFit::Fit,
                            "stretch" => SurfaceFit::Fill,
                            _ => SurfaceFit::Fill,
                        };
                        let img_scale = if bg.size == "custom" && bg.scale > 0.05 {
                            bg.scale
                        } else {
                            1.0
                        };
                        let iw = canvas_w * img_scale;
                        let ih = canvas_h * img_scale;
                        let ox = bg.offset_x * scale;
                        let oy = bg.offset_y * scale;
                        stage = stage.child(
                            el().key(format!("cl-bg/{bg_idx}"))
                                .absolute(ox, oy)
                                .w(iw)
                                .h(ih)
                                .opacity(opacity)
                                .pixels_fit(&px, fit),
                        );
                    }
                }
            }
            _ => {}
        }
    }

    // Layer 1: Visual Overlays (non-clickable drawn below controls; clickable bypass overlays collected for top)
    let mut clickable_overlays: Vec<El> = Vec::new();
    for (ov_idx, ov) in layout.overlays.iter().enumerate() {
        let visible = match ov.visibility_mode.as_str() {
            "enabled" => node.enabled,
            "bypassed" => !node.enabled,
            _ => true,
        };
        if !visible {
            continue;
        }
        let ox = ov.x * scale;
        let oy = ov.y * scale;
        let ow = (ov.width * scale).max(4.0);
        let oh = (ov.height * scale).max(4.0);
        let rad = ov.border_radius * scale;

        let mut ov_el = el()
            .key(format!("cl-ov/{}/{ov_idx}", ov.id))
            .absolute(ox, oy)
            .size(ow, oh);
        if rad > 0.0 {
            ov_el = ov_el.radius(rad).clip_rounded(rad);
        }
        if !ov.image_id.is_empty() {
            if let Some(abs_path) = s.proto.resolve_layout_image(&ov.image_id) {
                if let Some(px) = s.assets.image_abs_sized(&abs_path, 600.0) {
                    let fit = match ov.image_fit.as_str() {
                        "cover" => SurfaceFit::Fill,
                        "stretch" => SurfaceFit::Fill,
                        _ => SurfaceFit::Fit,
                    };
                    ov_el = ov_el.pixels_fit(&px, fit);
                }
            }
        } else if let Some(c) = parse_css_color(&ov.background_color) {
            if ov.background_opacity > 0.005 {
                ov_el = ov_el.fill(set_alpha(c, ov.background_opacity.clamp(0.0, 1.0)));
            }
        }
        if ov.border_width > 0.0 {
            if let Some(bc) = parse_css_color(&ov.border_color) {
                ov_el = ov_el.border((ov.border_width * scale).max(1.0), bc);
            }
        }
        if ov.toggle_bypass_on_click {
            let nid_bp = node.id.clone();
            let cur_en = node.enabled;
            ov_el = ov_el
                .role("button")
                .focusable(true)
                .cursor(Cursor::Pointer)
                .hover_fill(set_alpha(Color::WHITE, 0.06))
                .on_press(move |s: &mut AppState| {
                    s.proto.set_node_bypassed(&mut s.client, &nid_bp, cur_en);
                });
            clickable_overlays.push(ov_el);
        } else {
            stage = stage.child(ov_el);
        }
    }

    // Layer 2: Controls (either `useDefaultControls` flow block OR explicit positioned controls)
    if layout.use_default_controls {
        if let Some(def_el) = default_controls_el {
            let (ox, oy) = layout.default_controls_offset;
            let (sx, _sy) = layout.default_controls_scale;
            let area_w = layout
                .default_controls_area
                .map(|(w, _)| w)
                .unwrap_or((layout.width - ox).max(200.0));
            let area_h = layout
                .default_controls_area
                .map(|(_, h)| h)
                .unwrap_or((layout.height - oy).max(160.0));
            let scaled_w = (area_w * scale * sx.clamp(0.5, 1.5)).min(canvas_w - ox * scale).max(160.0);
            let scaled_h = (area_h * scale).min(canvas_h - oy * scale).max(120.0);
            stage = stage.child(
                col()
                    .key("cl-default-controls")
                    .absolute((ox * scale).max(0.0), (oy * scale).max(0.0))
                    .w(scaled_w)
                    .h(scaled_h)
                    .child(def_el),
            );
        }
    } else {
        for (c_idx, ctrl) in layout.controls.iter().enumerate() {
            if let Some(ctrl_el) = build_layout_control(s, node, info, layout, ctrl, scale, c_idx, &eff_theme) {
                stage = stage.child(ctrl_el);
            }
        }
    }

    // Layer 3: Text Labels
    for (tl_idx, tl) in layout.text_labels.iter().enumerate() {
        let col_ink = parse_css_color(&tl.color).unwrap_or(eff_theme.text());
        let fsz = (tl.font_size * scale).clamp(8.0, 48.0);
        let weight = if tl.bold { 700.0 } else { 500.0 };
        stage = stage.child(
            text(tl.text.as_str())
                .key(format!("cl-lbl/{}/{tl_idx}", tl.id))
                .font(eff_theme.ui_font(fsz, weight))
                .color(col_ink)
                .absolute(tl.x * scale, tl.y * scale),
        );
    }

    // Layer 4: Clickable bypass overlays (e.g. pedal footswitch hitbox on Chaos Engine)
    for ov_el in clickable_overlays {
        stage = stage.child(ov_el);
    }

    if centred {
        row().w_full().justify_center().child(stage)
    } else {
        row().w_full().child(stage)
    }
}

#[allow(clippy::too_many_arguments)]
fn build_layout_control(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    layout: &EffectLayout,
    ctrl: &LayoutControl,
    scale: f32,
    idx: usize,
    theme: &Theme,
) -> Option<El> {
    let cx = ctrl.x * scale;
    let cy = ctrl.y * scale;

    // Resource selector control
    if ctrl.binding_type == "resource" || ctrl.param_key.starts_with("__resource__:") {
        let rtype = if !ctrl.resource_type.is_empty() {
            ctrl.resource_type.clone()
        } else if !info.resource_type.is_empty() {
            info.resource_type.clone()
        } else {
            "nam".to_string()
        };
        let ridx = ctrl.resource_index.max(0);
        let cur_ref = node.resource_at(ridx as usize);
        let cur_id = cur_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
        let disp = cur_ref
            .and_then(|r| s.client.find_library_resource(&r.resource_type, &r.resource_id).map(|lr| lr.name.clone()))
            .unwrap_or_else(|| format!("Select {}…", rtype.to_uppercase()));
        let w = (ctrl.width.unwrap_or(200.0) * scale).max(90.0);
        let nid = node.id.clone();
        return Some(
            row()
                .key(format!("cl-res/{}/{idx}", node.id))
                .role("button")
                .focusable(true)
                .absolute(cx, cy)
                .w(w)
                .h((28.0 * scale).max(22.0))
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(set_alpha(theme.input(), 0.88))
                .border(1.0, theme.border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.close_all_popovers();
                    s.resource_search = rune::TextEdit::new("");
                    s.resource_picker = Some(ResourcePickerState {
                        node_id: nid.clone(),
                        resource_type: rtype.clone(),
                        resource_index: ridx,
                        search: String::new(),
                        category: "all".to_string(),
                        original_resource_id: cur_id.clone(),
                    });
                })
                .child(text(disp).font(theme.ui_font((11.0 * scale).max(9.0), 600.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted())),
        );
    }

    let param = info.find_param(&ctrl.param_key)?;
    let val = node.param(&param.key, param.default_value);
    let label = if !ctrl.label_override.is_empty() {
        ctrl.label_override.clone()
    } else if ctrl.style.hide_label || ctrl.style.label_position == "none" {
        String::new()
    } else {
        param.name.clone()
    };

    let lbl_col = parse_css_color(&ctrl.style.label_color)
        .or_else(|| parse_css_color(&layout.control_label_color))
        .unwrap_or(theme.text_secondary());
    let val_col = parse_css_color(&ctrl.style.value_color)
        .or_else(|| parse_css_color(&layout.control_value_color))
        .unwrap_or(theme.text_muted());

    match ctrl.control_type.as_str() {
        "toggle" => {
            let on = val >= (param.min_value + param.max_value) * 0.5;
            let nid = node.id.clone();
            let pk = param.key.clone();
            let min_v = param.min_value;
            let max_v = param.max_value;
            let toggle_img = ctrl
                .style
                .toggle_image
                .as_ref()
                .or_else(|| layout.switch_image.as_ref().map(|sw| &sw.toggle));

            let sw_el = if let Some(ti) = toggle_img {
                let img_id = if on && !ti.on_image_id.is_empty() {
                    &ti.on_image_id
                } else {
                    &ti.off_image_id
                };
                let tw = (ctrl
                    .style
                    .toggle_width
                    .or_else(|| layout.switch_image.as_ref().and_then(|sw| sw.width))
                    .unwrap_or(36.0)
                    * scale)
                    .max(18.0);
                let th = (ctrl
                    .style
                    .toggle_height
                    .or_else(|| layout.switch_image.as_ref().and_then(|sw| sw.height))
                    .unwrap_or(tw * ti.aspect.unwrap_or(1.0))
                    * scale)
                    .max(14.0);
                if let Some(abs) = s.proto.resolve_layout_image(img_id) {
                    if let Some(px) = s.assets.image_abs_sized(&abs, 256.0) {
                        el().key(format!("cl-tog/{}/{idx}", param.key))
                            .role("switch")
                            .checked(on)
                            .focusable(true)
                            .size(tw, th)
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                s.proto.set_node_param(&mut s.client, &nid, &pk, if on { min_v } else { max_v });
                                s.request_response_if_needed();
                            })
                            .pixels_fit(&px, SurfaceFit::Fit)
                    } else {
                        toggle_switch(&format!("cl-tog/{}/{idx}", param.key), theme, on, false, move |s: &mut AppState| {
                            s.proto.set_node_param(&mut s.client, &nid, &pk, if on { min_v } else { max_v });
                            s.request_response_if_needed();
                        })
                    }
                } else {
                    toggle_switch(&format!("cl-tog/{}/{idx}", param.key), theme, on, false, move |s: &mut AppState| {
                        s.proto.set_node_param(&mut s.client, &nid, &pk, if on { min_v } else { max_v });
                        s.request_response_if_needed();
                    })
                }
            } else {
                toggle_switch(&format!("cl-tog/{}/{idx}", param.key), theme, on, false, move |s: &mut AppState| {
                    s.proto.set_node_param(&mut s.client, &nid, &pk, if on { min_v } else { max_v });
                    s.request_response_if_needed();
                })
            };

            let mut box_el = col().absolute(cx, cy).items_center().gap(3.0);
            if !label.is_empty() && ctrl.style.label_position == "top" {
                box_el = box_el.child(text(label.as_str()).font(theme.ui_font(9.5, 600.0)).color(lbl_col));
            }
            box_el = box_el.child(sw_el);
            if !label.is_empty() && ctrl.style.label_position != "top" {
                box_el = box_el.child(text(label.as_str()).font(theme.ui_font(9.5, 600.0)).color(lbl_col));
            }
            Some(box_el)
        }
        "dropdown" => {
            let sel_i = (val.round() as i32 - param.min_value.round() as i32)
                .clamp(0, (param.labels.len().saturating_sub(1)) as i32) as usize;
            let cur_text = param.labels.get(sel_i).cloned().unwrap_or_else(|| format_param_value(param, val));
            let nid = node.id.clone();
            let pk = param.key.clone();
            let w = (ctrl.width.unwrap_or(120.0) * scale).max(76.0);
            let mut box_el = col().absolute(cx, cy).gap(3.0);
            if !label.is_empty() {
                box_el = box_el.child(text(label).font(theme.ui_font(9.5, 600.0)).color(lbl_col));
            }
            box_el = box_el.child(
                row()
                    .key(format!("cl-dd/{}/{idx}", param.key))
                    .role("combobox")
                    .focusable(true)
                    .w(w)
                    .h(26.0)
                    .px(8.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .fill(set_alpha(theme.input(), 0.9))
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.close_all_popovers();
                        s.enum_menu = Some(EnumMenuState {
                            node_id: nid.clone(),
                            param_key: pk.clone(),
                        });
                    })
                    .child(text(cur_text).font(theme.ui_font(10.5, 500.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                    .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_muted())),
            );
            Some(box_el)
        }
        "slider" => {
            let norm = norm_from_value(param, val) as f32;
            let len = (ctrl.style.slider_length.unwrap_or(90.0) * scale).max(48.0);
            let nid = node.id.clone();
            let p_clone = param.clone();
            let val_txt = format_param_value(param, val);
            let mut box_el = col().absolute(cx, cy).items_center().gap(3.0);
            if !label.is_empty() {
                box_el = box_el.child(text(label).font(theme.ui_font(9.5, 600.0)).color(lbl_col));
            }
            box_el = box_el.child(
                el().key(format!("cl-sl/{}/{idx}", param.key))
                    .role("slider")
                    .focusable(true)
                    .w(len)
                    .h(14.0)
                    .radius(7.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .cursor(Cursor::ResizeEw)
                    .on_drag(move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
                        Phase::Down => drag.data = norm,
                        Phase::Move => {
                            let next = (drag.data + drag.dx / len.max(1.0)).clamp(0.0, 1.0);
                            let v = value_from_norm(&p_clone, next as f64);
                            s.proto.set_node_param(&mut s.client, &nid, &p_clone.key, v);
                            s.request_response_if_needed();
                        }
                        Phase::Up => {}
                    })
                    .child(el().w(len * norm).h(14.0).radius(7.0).fill(theme.accent())),
            );
            if ctrl.style.show_value {
                box_el = box_el.child(text(val_txt).font(theme.ui_font(9.0, 500.0)).color(val_col));
            }
            Some(box_el)
        }
        _ => {
            // Knob (default)
            let diam = (ctrl.style.knob_diameter.unwrap_or(38.0) * scale).clamp(22.0, 96.0);
            Some(
                el().absolute(cx, cy)
                    .child(param_knob_sized(s, &node.id, param, &label, val, diam, theme)),
            )
        }
    }
}

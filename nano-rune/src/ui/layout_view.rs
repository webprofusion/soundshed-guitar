//! Native Rust Rune renderer for Custom Effect Layouts (`core/ui/ts/layoutRenderer.ts` parity).
//! Supports both `useDefaultControls: true` (custom backdrop/overlays + standard controls, e.g.
//! shipped Verbal & Chaos Engine factory layouts) and `useDefaultControls: false` (positioned
//! knobs, toggles, sliders, dropdowns, resource pickers, overlays, and text labels).

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::layouts::{EffectLayout, LayoutControl, LayoutImageStrip, compute_layout_scale};
use crate::model::*;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{
    ButtonLook, icon_el, param_knob_sized, skinned_button, toggle_switch, with_midi_learn,
};
use rune::{
    Color, Cursor, Drag, El, Phase, PixelsWrap, SurfaceFit, Tx, col, el, row, text,
};
use std::f32::consts::PI;

fn strip_frame_uv(strip: &LayoutImageStrip, frame_idx: usize) -> [f32; 4] {
    let frames = strip.frames.max(1);
    let idx = frame_idx.min(frames - 1);
    let cols = if strip.columns > 1 {
        strip.columns.min(frames)
    } else if strip.orientation.eq_ignore_ascii_case("horizontal") {
        frames
    } else {
        1
    };
    let rows = (frames + cols - 1) / cols;
    let col = idx % cols;
    let row = idx / cols;
    let fw = 1.0 / cols as f32;
    let fh = 1.0 / rows.max(1) as f32;
    [col as f32 * fw, row as f32 * fh, fw, fh]
}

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

    // Layer 1: Visual Overlays (non-clickable drawn below controls; clickable bypass overlays ALWAYS stay active even when visually hidden)
    let mut clickable_overlays: Vec<El> = Vec::new();
    for (ov_idx, ov) in layout.overlays.iter().enumerate() {
        let visible = match ov.visibility_mode.as_str() {
            "enabled" => node.enabled,
            "bypassed" => !node.enabled,
            _ => true,
        };
        if !visible && !ov.toggle_bypass_on_click {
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
        if visible {
            if let Some(c) = parse_css_color(&ov.background_color) {
                if ov.background_opacity > 0.005 {
                    ov_el = ov_el.fill(set_alpha(c, ov.background_opacity.clamp(0.0, 1.0)));
                }
            }
            if !ov.image_id.is_empty() {
                if let Some(abs_path) = s.proto.resolve_layout_image(&ov.image_id) {
                    if let Some(px) = s.assets.image_abs_sized(&abs_path, 600.0) {
                        let fit = match ov.image_fit.as_str() {
                            "cover" => SurfaceFit::Fill,
                            "stretch" => SurfaceFit::Fill,
                            _ => SurfaceFit::Fit,
                        };
                        ov_el = ov_el.child(el().absolute(0.0, 0.0).size(ow, oh).pixels_fit(&px, fit));
                    }
                }
            }
            if ov.border_width > 0.0 {
                if let Some(bc) = parse_css_color(&ov.border_color) {
                    ov_el = ov_el.border((ov.border_width * scale).max(1.0), bc);
                }
            }
        }
        if ov.toggle_bypass_on_click {
            let nid_bp = node.id.clone();
            let cur_en = node.enabled;
            ov_el = ov_el
                .role("button")
                .focusable(true)
                .cursor(Cursor::Pointer)
                .help(if cur_en { "Click to bypass effect" } else { "Click to enable effect" })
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

    // Resource selector control (with prev/next, browse, and clear buttons)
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
        let w = (ctrl.width.unwrap_or(220.0) * scale).max(130.0);
        let h = (28.0 * scale).max(22.0);
        let res_list = s.client.resources.get(&rtype).map(Vec::as_slice).unwrap_or_default();
        let cur_pos = res_list.iter().position(|r| r.id == cur_id);
        let prev_id = if !res_list.is_empty() {
            let i = cur_pos.map(|p| if p == 0 { res_list.len() - 1 } else { p - 1 }).unwrap_or(0);
            Some(res_list[i].id.clone())
        } else {
            None
        };
        let next_id = if !res_list.is_empty() {
            let i = cur_pos.map(|p| (p + 1) % res_list.len()).unwrap_or(0);
            Some(res_list[i].id.clone())
        } else {
            None
        };
        let nid_pick = node.id.clone();
        let nid_prev = node.id.clone();
        let nid_next = node.id.clone();
        let nid_br = node.id.clone();
        let nid_clr = node.id.clone();
        let rt_pick = rtype.clone();
        let rt_prev = rtype.clone();
        let rt_next = rtype.clone();
        let rt_br = rtype.clone();
        let rt_clr = rtype.clone();

        return Some(
            row()
                .key(format!("cl-res-wrap/{}/{idx}", node.id))
                .absolute(cx, cy)
                .w(w)
                .h(h)
                .gap(3.0)
                .center_y()
                .child(skinned_button(&format!("cl-res-prev/{}/{idx}", node.id), theme, &s.assets, ButtonLook::Soft, Some("ui-chevron-left"), None, Some(22.0), h, 9.0, prev_id.is_none(), move |s| {
                    if let Some(id) = &prev_id {
                        s.proto.set_node_resource(&mut s.client, &nid_prev, &rt_prev, id, ridx);
                        s.request_response_if_needed();
                    }
                }))
                .child(
                    row()
                        .key(format!("cl-res/{}/{idx}", node.id))
                        .role("button")
                        .focusable(true)
                        .grow(1.0)
                        .min_w(0.0)
                        .h(h)
                        .px(7.0)
                        .gap(4.0)
                        .center_y()
                        .radius(6.0)
                        .fill(set_alpha(theme.input(), 0.9))
                        .border(1.0, theme.border())
                        .hover_border(theme.accent())
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.close_all_popovers();
                            s.resource_search = rune::TextEdit::new("");
                            s.resource_picker = Some(ResourcePickerState {
                                node_id: nid_pick.clone(),
                                resource_type: rt_pick.clone(),
                                resource_index: ridx,
                                search: String::new(),
                                category: "all".to_string(),
                                original_resource_id: cur_id.clone(),
                            });
                        })
                        .child(text(disp).font(theme.ui_font((10.5 * scale).max(8.5), 600.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_muted())),
                )
                .child(skinned_button(&format!("cl-res-next/{}/{idx}", node.id), theme, &s.assets, ButtonLook::Soft, Some("ui-chevron-right"), None, Some(22.0), h, 9.0, next_id.is_none(), move |s| {
                    if let Some(id) = &next_id {
                        s.proto.set_node_resource(&mut s.client, &nid_next, &rt_next, id, ridx);
                        s.request_response_if_needed();
                    }
                }))
                .child(skinned_button(&format!("cl-res-br/{}/{idx}", node.id), theme, &s.assets, ButtonLook::Soft, Some("ui-folder"), None, Some(22.0), h, 10.0, false, move |s| {
                    s.proto.browse_node_resource(&nid_br, &rt_br, ridx);
                }))
                .child(skinned_button(&format!("cl-res-clr/{}/{idx}", node.id), theme, &s.assets, ButtonLook::Soft, Some("ui-close"), None, Some(22.0), h, 9.0, cur_ref.is_none(), move |s| {
                    s.proto.set_node_resource(&mut s.client, &nid_clr, &rt_clr, "", ridx);
                    s.request_response_if_needed();
                })),
        );
    }

    let synthetic_blend_param: Option<EffectParamInfo> = if info.find_param(&ctrl.param_key).is_none()
        && node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_AMP_NAM_BLEND)
    {
        Some(EffectParamInfo {
            key: ctrl.param_key.clone(),
            name: ctrl.param_key.clone(),
            unit: String::new(),
            group: String::new(),
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.5,
            step: 0.01,
            log_taper: false,
            control: "knob".to_string(),
            advanced: false,
            labels: Vec::new(),
            label_info: Vec::new(),
            visible_when_key: String::new(),
            visible_when_values: Vec::new(),
        })
    } else {
        None
    };
    let param = info.find_param(&ctrl.param_key).or(synthetic_blend_param.as_ref())?;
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
    let lbl_fsz = (ctrl
        .style
        .label_font_size
        .or(layout.control_label_font_size)
        .unwrap_or(9.5)
        * scale)
        .clamp(7.5, 22.0);
    let val_fsz = (ctrl
        .style
        .value_font_size
        .or(layout.control_value_font_size)
        .unwrap_or(9.0)
        * scale)
        .clamp(7.5, 20.0);
    let midi_target = crate::ui::widgets::node_param_midi_target(s, &node.id, &param.key);
    let midi_label = if !label.is_empty() { label.clone() } else { param.name.clone() };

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
                if let Some(strip) = &ti.strip {
                    let frame = if on { strip.frames.saturating_sub(1) } else { 0 };
                    let uv = strip_frame_uv(strip, frame);
                    if let Some(abs) = s.proto.resolve_layout_image(&strip.image_id) {
                        if let Some(px) = s.assets.image_abs_sized(&abs, 512.0) {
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
                                .pixels_wrap(&px, uv, PixelsWrap::Extend)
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
                    let img_id = if on && !ti.on_image_id.is_empty() {
                        &ti.on_image_id
                    } else {
                        &ti.off_image_id
                    };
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
                }
            } else {
                toggle_switch(&format!("cl-tog/{}/{idx}", param.key), theme, on, false, move |s: &mut AppState| {
                    s.proto.set_node_param(&mut s.client, &nid, &pk, if on { min_v } else { max_v });
                    s.request_response_if_needed();
                })
            };

            let mut box_el = col().absolute(cx, cy).items_center().gap(3.0);
            if !label.is_empty() && ctrl.style.label_position == "top" {
                box_el = box_el.child(text(label.as_str()).font(theme.ui_font(lbl_fsz, 600.0)).color(lbl_col));
            }
            box_el = box_el.child(with_midi_learn(sw_el, midi_target, midi_label));
            if !label.is_empty() && ctrl.style.label_position != "top" {
                box_el = box_el.child(text(label.as_str()).font(theme.ui_font(lbl_fsz, 600.0)).color(lbl_col));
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
                box_el = box_el.child(text(label).font(theme.ui_font(lbl_fsz, 600.0)).color(lbl_col));
            }
            box_el = box_el.child(with_midi_learn(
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
                midi_target,
                midi_label,
            ));
            Some(box_el)
        }
        "slider" => {
            let norm = norm_from_value(param, val) as f32;
            let def_norm = norm_from_value(param, param.default_value) as f32;
            let len = (ctrl.style.slider_length.unwrap_or(90.0) * scale).max(48.0);
            let nid = node.id.clone();
            let p_clone = param.clone();
            let val_txt = format_param_value(param, val);
            let mut box_el = col().absolute(cx, cy).items_center().gap(3.0);
            if !label.is_empty() {
                box_el = box_el.child(text(label).font(theme.ui_font(lbl_fsz, 600.0)).color(lbl_col));
            }
            box_el = box_el.child(with_midi_learn(
                el().key(format!("cl-sl/{}/{idx}", param.key))
                    .role("slider")
                    .focusable(true)
                    .w(len)
                    .h(14.0)
                    .radius(7.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .cursor(Cursor::ResizeEw)
                    .on_drag(move |s: &mut AppState, drag: &mut Drag, tx: &mut Tx| match drag.phase {
                        Phase::Down => {
                            if drag.clicks >= 2 {
                                let v = value_from_norm(&p_clone, def_norm as f64);
                                s.proto.set_node_param(&mut s.client, &nid, &p_clone.key, v);
                                s.request_response_if_needed();
                                drag.data = -1.0;
                            } else {
                                drag.data = norm;
                            }
                        }
                        Phase::Move => {
                            if drag.data < 0.0 {
                                return;
                            }
                            let fine = tx.mods().shift || drag.press_mods().shift;
                            let denom = if fine { len.max(1.0) * 5.0 } else { len.max(1.0) };
                            let next = (drag.data + drag.dx / denom).clamp(0.0, 1.0);
                            let v = value_from_norm(&p_clone, next as f64);
                            s.proto.set_node_param(&mut s.client, &nid, &p_clone.key, v);
                            s.request_response_if_needed();
                        }
                        Phase::Up => {}
                    })
                    .child(el().w(len * norm).h(14.0).radius(7.0).fill(theme.accent())),
                midi_target,
                midi_label,
            ));
            if ctrl.style.show_value {
                box_el = box_el.child(text(val_txt).font(theme.ui_font(val_fsz, 500.0)).color(val_col));
            }
            Some(box_el)
        }
        _ => {
            // Knob (default): support custom knobImage / filmstrip / base+glare with GPU rotation
            let diam = (ctrl.style.knob_diameter.unwrap_or(38.0) * scale).clamp(22.0, 96.0);
            let norm = norm_from_value(param, val) as f32;
            let def_norm = norm_from_value(param, param.default_value) as f32;
            let val_txt = format_param_value(param, val);
            let knob_img_spec = ctrl.style.knob_image.as_ref().or(layout.knob_image.as_ref());
            let fallback_img_id = if !ctrl.style.knob_image_id.is_empty() {
                Some(ctrl.style.knob_image_id.as_str())
            } else {
                None
            };

            let custom_dial: Option<El> = if let Some(ki) = knob_img_spec {
                let mut dial = el().size(diam, diam);
                if !ki.base_image_id.is_empty() {
                    if let Some(abs) = s.proto.resolve_layout_image(&ki.base_image_id) {
                        if let Some(px) = s.assets.image_abs_sized(&abs, 256.0) {
                            dial = dial.child(el().absolute(0.0, 0.0).size(diam, diam).pixels_fit(&px, SurfaceFit::Fit));
                        }
                    }
                }
                let mut rendered_face = false;
                if let Some(strip) = &ki.strip {
                    let frame = ((norm.clamp(0.0, 1.0) * (strip.frames.saturating_sub(1)) as f32).round()) as usize;
                    let uv = strip_frame_uv(strip, frame);
                    if let Some(abs) = s.proto.resolve_layout_image(&strip.image_id) {
                        if let Some(px) = s.assets.image_abs_sized(&abs, 1024.0) {
                            dial = dial.child(el().absolute(0.0, 0.0).size(diam, diam).pixels_wrap(&px, uv, PixelsWrap::Extend));
                            rendered_face = true;
                        }
                    }
                } else if !ki.image_id.is_empty() {
                    if let Some(abs) = s.proto.resolve_layout_image(&ki.image_id) {
                        if let Some(px) = s.assets.image_abs_sized(&abs, 256.0) {
                            let start_deg = if (ki.end_angle - ki.start_angle).abs() > 1.0 { ki.start_angle } else { -135.0 };
                            let end_deg = if (ki.end_angle - ki.start_angle).abs() > 1.0 { ki.end_angle } else { 135.0 };
                            let rad = (start_deg + norm.clamp(0.0, 1.0) * (end_deg - start_deg)) * PI / 180.0;
                            let mut face = el().absolute(0.0, 0.0).size(diam, diam).pixels_fit(&px, SurfaceFit::Fit).rotate(rad);
                            if ki.clip {
                                face = face.radius(diam * 0.5).clip_rounded(diam * 0.5);
                            }
                            dial = dial.child(face);
                            rendered_face = true;
                        }
                    }
                }
                if !ki.glare_image_id.is_empty() {
                    if let Some(abs) = s.proto.resolve_layout_image(&ki.glare_image_id) {
                        if let Some(px) = s.assets.image_abs_sized(&abs, 256.0) {
                            dial = dial.child(el().absolute(0.0, 0.0).size(diam, diam).pixels_fit(&px, SurfaceFit::Fit));
                        }
                    }
                }
                if rendered_face { Some(dial) } else { None }
            } else if let Some(img_id) = fallback_img_id {
                s.proto
                    .resolve_layout_image(img_id)
                    .and_then(|abs| s.assets.image_abs_sized(&abs, 256.0))
                    .map(|px| {
                        let rad = (-135.0 + norm.clamp(0.0, 1.0) * 270.0) * PI / 180.0;
                        el().size(diam, diam).pixels_fit(&px, SurfaceFit::Fit).rotate(rad)
                    })
            } else {
                None
            };

            if let Some(dial_art) = custom_dial {
                let nid = node.id.clone();
                let nid_w = node.id.clone();
                let p_drag = param.clone();
                let p_wheel = param.clone();
                let interactive_dial = with_midi_learn(
                    dial_art
                        .key(format!("cl-k/{}/{idx}", param.key))
                        .role("slider")
                        .focusable(true)
                        .cursor(Cursor::ResizeNs)
                        .help(format!("{}: {} (Drag · Shift=fine · Double-click=reset)", param.name, val_txt))
                        .on_drag(move |s: &mut AppState, drag: &mut Drag, tx: &mut Tx| match drag.phase {
                            Phase::Down => {
                                if drag.clicks >= 2 {
                                    let v = value_from_norm(&p_drag, def_norm as f64);
                                    s.proto.set_node_param(&mut s.client, &nid, &p_drag.key, v);
                                    s.request_response_if_needed();
                                    drag.data = -1.0;
                                } else {
                                    drag.data = norm;
                                }
                            }
                            Phase::Move => {
                                if drag.data < 0.0 {
                                    return;
                                }
                                let fine = tx.mods().shift || drag.press_mods().shift;
                                let sens = if fine { 900.0_f32 } else { 180.0_f32 };
                                let next = (drag.data - drag.dy / sens).clamp(0.0, 1.0);
                                let v = value_from_norm(&p_drag, next as f64);
                                s.proto.set_node_param(&mut s.client, &nid, &p_drag.key, v);
                                s.request_response_if_needed();
                            }
                            Phase::Up => {}
                        })
                        .on_wheel(move |s: &mut AppState, wheel, _tx| {
                            if !s.client.ext.setting_bool("ui.mouseWheelAdjustsControls", true) {
                                return false;
                            }
                            let step = if wheel.mods.shift { 0.005 } else { 0.03 };
                            let delta = if wheel.dy > 0.0 { step } else if wheel.dy < 0.0 { -step } else { 0.0 };
                            if delta != 0.0 {
                                let v = value_from_norm(&p_wheel, (norm + delta).clamp(0.0, 1.0) as f64);
                                s.proto.set_node_param(&mut s.client, &nid_w, &p_wheel.key, v);
                                s.request_response_if_needed();
                                true
                            } else {
                                false
                            }
                        }),
                    midi_target,
                    midi_label,
                );
                let mut box_el = col().absolute(cx, cy).items_center().gap(3.0);
                if !label.is_empty() && ctrl.style.label_position == "top" {
                    box_el = box_el.child(text(label.as_str()).font(theme.ui_font(lbl_fsz, 600.0)).color(lbl_col));
                }
                box_el = box_el.child(interactive_dial);
                if !label.is_empty() && ctrl.style.label_position != "top" {
                    box_el = box_el.child(text(label.as_str()).font(theme.ui_font(lbl_fsz, 600.0)).color(lbl_col));
                }
                if ctrl.style.show_value {
                    box_el = box_el.child(text(val_txt).font(theme.ui_font(val_fsz, 500.0)).color(val_col));
                }
                Some(box_el)
            } else {
                Some(
                    el().absolute(cx, cy)
                        .child(param_knob_sized(s, &node.id, param, &label, val, diam, theme)),
                )
            }
        }
    }
}

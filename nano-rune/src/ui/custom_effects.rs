#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model::*;
use crate::model_ext::*;
use crate::theme::{Theme, apply_control_box, mix, set_alpha};
use crate::ui::widgets::{
    ButtonLook, fill_circle, icon_el, param_knob, rotary_knob, skinned_button, toggle_switch,
};
use rune::{
    Color, Cursor, Drag, El, LineCap, Path, Phase, Shape, SurfaceFit, Tx, canvas, col, el, row,
    spacer, text,
};
use serde_json::json;

/// Returns a custom effect body/panel for specialized effects (matching `core/ui/ts/signalPath/paramsPanel/`).
/// Returns `(Option<top_custom_panel>, bool_replace_standard_params)`.
pub fn build_custom_effect_section(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
) -> (Option<El>, bool) {
    let nt = node.node_type.as_str();

    // 1. IR Cabinet: Side-by-side IR A / IR B cards + Dual-IR Alignment Panel
    if nt.eq_ignore_ascii_case(GUID_IR_CAB) {
        return (Some(build_ir_cab_panel(s, node, info, theme)), false);
    }

    // 2. Graphic EQ: Vertical slider rack + Reset button
    if nt.eq_ignore_ascii_case(GUID_GRAPHIC_EQ) || info.name.to_lowercase().contains("graphic eq") {
        return (Some(build_graphic_eq_rack(s, node, info, theme)), true);
    }

    // 3. Simple Cabinet: Match an IR & Export as IR action strip
    if nt.eq_ignore_ascii_case(GUID_SIMPLE_CAB) {
        return (Some(build_simple_cab_actions(s, node, theme)), false);
    }

    // 4. Noise Gate & Multi-band Gate: Noise Floor Learn panel
    if nt.eq_ignore_ascii_case(GUID_DYNAMICS_GATE) || nt.eq_ignore_ascii_case(GUID_MULTIBAND_GATE) {
        let is_mb = nt.eq_ignore_ascii_case(GUID_MULTIBAND_GATE);
        return (Some(build_gate_learn_panel(s, node, theme, is_mb)), false);
    }

    // 5. Multi-band Compressor & Multi-band Distortion: 4-band crossover plot
    if nt.eq_ignore_ascii_case(GUID_MULTIBAND_COMP) || nt.eq_ignore_ascii_case(GUID_MULTIBAND_DIST) {
        let is_dist = nt.eq_ignore_ascii_case(GUID_MULTIBAND_DIST);
        return (Some(build_multiband_plot(s, node, theme, is_dist)), false);
    }

    // 6. Signal Analyzer: 11 live metric cards + Spectrogram + Bark Perception
    if nt.eq_ignore_ascii_case(GUID_INPUT_ANALYZER) {
        return (Some(build_signal_analyzer_panel(s, node, theme)), false);
    }

    // 7. 3D Spatializer: Interactive 2D top-down azimuth/distance radar + elevation arc
    if nt.eq_ignore_ascii_case(GUID_SPATIAL_3D) {
        return (Some(build_spatial_3d_panel(s, node, theme)), false);
    }

    // 8. Mixer: Dynamic per-input channel strips
    if nt.eq_ignore_ascii_case(GUID_MIXER) {
        return (Some(build_mixer_inputs_panel(s, node, theme)), false);
    }

    // 9. Hosted Plugin (VST3/AU): Plugin browser + Open Native Editor button
    if nt.eq_ignore_ascii_case(GUID_PLUGIN_HOST) {
        return (Some(build_hosted_plugin_panel(s, node, theme)), false);
    }

    // 10. NAM Blend: Blend header, live mix readout, mode override, Edit Blend & mapped knobs
    if nt.eq_ignore_ascii_case(GUID_AMP_NAM_BLEND) {
        return (Some(build_nam_blend_panel(s, node, theme)), false);
    }

    // 11. Pickup Match: Source/Target grouped pickers + conditional Custom Pickup Design + physical summary
    if nt.eq_ignore_ascii_case(GUID_PICKUP_MATCH) {
        return (Some(build_pickup_match_panel(s, node, info, theme)), false);
    }

    // 12. Pitch Shift: Dynamic [minSemitones, maxSemitones] range & snap-to-semitone reconciliation
    if nt.eq_ignore_ascii_case(GUID_PITCH_SHIFT) {
        return (Some(build_pitch_shift_range_panel(s, node, theme)), false);
    }

    // 13. Custom WASM Effect: Module loader + Save to Custom Effects Library
    if nt.eq_ignore_ascii_case(GUID_WASM_HOST) {
        return (Some(build_wasm_effect_panel(s, node, theme)), false);
    }

    // 14. Composite Effect: Composite badge + Edit Composite / Design Layout actions
    if nt.starts_with("composite:") {
        return (Some(build_composite_effect_banner(s, node, theme)), false);
    }

    (None, false)
}

// ── 1. IR Cabinet A/B + Dual-IR Alignment (`irAbPanel.ts`, `irAlignmentPanel.ts`) ──

fn build_ir_cab_panel(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let blend = node.param("irBlend", node.param("blend", 0.5));
    let lr_split = node.param("lrSplit", node.param("stereoSplit", 0.0)) >= 0.5;
    let mics_on = node.param("micEmulation", node.param("micsEnabled", 0.0)) >= 0.5;
    let inv_a = node.param("slotAPolarity", node.param("invertA", 0.0)) >= 0.5;
    let inv_b = node.param("slotBPolarity", node.param("invertB", 0.0)) >= 0.5;
    let offset_ms = node.param("slotBOffset", node.param("delayMs", 0.0));

    let ir_a = node.resource_at(0).map(|r| r.resource_id.clone()).unwrap_or_default();
    let ir_b = node.resource_at(1).map(|r| r.resource_id.clone()).unwrap_or_default();
    let has_a = !ir_a.is_empty();
    let has_b = !ir_b.is_empty();

    let share_a = if !has_a {
        "Empty".to_string()
    } else if !has_b {
        "Alone".to_string()
    } else if lr_split {
        "Left".to_string()
    } else {
        format!("{:.0}%", (1.0 - blend.clamp(0.0, 1.0)) * 100.0)
    };
    let share_b = if !has_b {
        "Empty".to_string()
    } else if !has_a {
        "Alone".to_string()
    } else if lr_split {
        "Right".to_string()
    } else {
        format!("{:.0}%", blend.clamp(0.0, 1.0) * 100.0)
    };

    let build_slot_card = |idx: i32,
                           label: &str,
                           share: String,
                           res_id: String,
                           inverted: bool,
                           inv_key: &'static str,
                           lvl_key: &'static str,
                           pan_key: &'static str,
                           rad_key: &'static str,
                           prox_key: &'static str| {
        let name = if res_id.is_empty() {
            "Select IR…".to_string()
        } else {
            s.client
                .find_library_resource("ir", &res_id)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| res_id.clone())
        };
        let nid_pick = node.id.clone();
        let nid_clr = node.id.clone();
        let nid_inv = node.id.clone();
        let nid_br = node.id.clone();
        let cur_id = res_id.clone();
        let cab_px = s.assets.image("images/equipment/cabs/cab-01.png");

        let mut card = col()
            .grow(1.0)
            .min_w(0.0)
            .padding(12.0)
            .gap(10.0)
            .radius(10.0)
            .fill(theme.surface())
            .border(1.0, if !res_id.is_empty() { set_alpha(theme.accent(), 0.4) } else { theme.border() });
        card = apply_control_box(card, &theme.skin.group, Some(10.0));

        let head = row()
            .w_full()
            .center_y()
            .gap(8.0)
            .child(text(label).font(theme.ui_font(11.0, 800.0).tracking(0.8)).color(if idx == 0 { theme.info_col() } else { theme.accent() }))
            .child(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.08))
                    .child(text(share).font(theme.ui_font(9.5, 700.0)).color(theme.text_secondary())),
            )
            .child(spacer())
            .child(skinned_button(
                &format!("ir/inv/{}/{idx}", node.id),
                theme,
                &s.assets,
                if inverted { ButtonLook::Active } else { ButtonLook::Tool },
                None,
                Some("Ø"),
                Some(26.0),
                24.0,
                12.0,
                res_id.is_empty(),
                move |s| {
                    s.proto.set_node_param(&mut s.client, &nid_inv, inv_key, if inverted { 0.0 } else { 1.0 });
                    s.request_response_if_needed();
                },
            ));

        let picker_row = row()
            .w_full()
            .gap(4.0)
            .center_y()
            .child(
                row()
                    .key(format!("ir/pick/{}/{idx}", node.id))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(28.0)
                    .px(8.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.close_all_popovers();
                        s.resource_search = rune::TextEdit::new("");
                        s.resource_picker = Some(ResourcePickerState {
                            node_id: nid_pick.clone(),
                            resource_type: "ir".to_string(),
                            resource_index: idx,
                            search: String::new(),
                            category: "all".to_string(),
                            original_resource_id: cur_id.clone(),
                        });
                    })
                    .child(text(name).font(theme.ui_font(11.0, 500.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                    .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted())),
            )
            .child(skinned_button(&format!("ir/br/{}/{idx}", node.id), theme, &s.assets, ButtonLook::Soft, Some("ui-folder"), None, Some(26.0), 28.0, 12.0, false, move |s| {
                s.proto.browse_node_resource(&nid_br, "ir", idx);
            }))
            .child(skinned_button(&format!("ir/clr/{}/{idx}", node.id), theme, &s.assets, ButtonLook::Soft, Some("ui-close"), None, Some(26.0), 28.0, 11.0, res_id.is_empty(), move |s| {
                s.proto.set_node_resource(&mut s.client, &nid_clr, "ir", "", idx);
                s.request_response_if_needed();
            }));

        let mut knobs = row().w_full().justify_around().gap(6.0);
        if let Some(p) = info.find_param(lvl_key) {
            knobs = knobs.child(param_knob(s, &node.id, p, "Gain", node.param(&p.key, p.default_value), theme));
        }
        if let Some(p) = info.find_param(pan_key) {
            knobs = knobs.child(param_knob(s, &node.id, p, "Pan", node.param(&p.key, p.default_value), theme));
        }
        if mics_on {
            if let Some(p) = info.find_param(rad_key) {
                knobs = knobs.child(param_knob(s, &node.id, p, "Radial", node.param(&p.key, p.default_value), theme));
            }
            if let Some(p) = info.find_param(prox_key) {
                knobs = knobs.child(param_knob(s, &node.id, p, "Prox", node.param(&p.key, p.default_value), theme));
            }
        }

        let mut top_row = row().w_full().gap(10.0).center_y();
        if let Some(px) = cab_px {
            top_row = top_row.child(
                el().size(56.0, 48.0)
                    .radius(6.0)
                    .fill(theme.input())
                    .pixels_fit(&px, SurfaceFit::Fit),
            );
        }
        top_row = top_row.child(col().grow(1.0).min_w(0.0).gap(6.0).child(head).child(picker_row));

        card.child(top_row).child(knobs)
    };

    let nid_lr = node.id.clone();
    let nid_mic = node.id.clone();
    let nid_bl = node.id.clone();

    let center_card = col()
        .w(124.0)
        .padding(10.0)
        .gap(8.0)
        .items_center()
        .justify_center()
        .radius(10.0)
        .fill(theme.surface())
        .border(1.0, theme.border())
        .child(rotary_knob(
            &format!("ir/blend/{}", node.id),
            theme,
            &s.assets,
            34.0,
            blend.clamp(0.0, 1.0) as f32,
            0.5,
            "BLEND",
            &format!("{:.0}/{:.0}", (1.0 - blend) * 100.0, blend * 100.0),
            None,
            move |s, norm| {
                let v = norm as f64;
                s.proto.set_node_param(&mut s.client, &nid_bl, "irBlend", v);
                s.request_response_if_needed();
            },
        ))
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(text("L/R").font(theme.ui_font(9.5, 700.0)).color(theme.text_secondary()))
                .child(toggle_switch(&format!("ir/lr/{}", node.id), theme, lr_split, false, move |s| {
                    s.proto.set_node_param(&mut s.client, &nid_lr, "lrSplit", if lr_split { 0.0 } else { 1.0 });
                })),
        )
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(text("Mics").font(theme.ui_font(9.5, 700.0)).color(theme.text_secondary()))
                .child(toggle_switch(&format!("ir/mics/{}", node.id), theme, mics_on, false, move |s| {
                    s.proto.set_node_param(&mut s.client, &nid_mic, "micEmulation", if mics_on { 0.0 } else { 1.0 });
                })),
        );

    let ab_row = row()
        .w_full()
        .gap(10.0)
        .items_stretch()
        .child(build_slot_card(0, "IR A", share_a, ir_a.clone(), inv_a, "slotAPolarity", "slotAGain", "slotAPan", "slotAMicRadial", "slotAMicProximity"))
        .child(center_card)
        .child(build_slot_card(1, "IR B", share_b, ir_b.clone(), inv_b, "slotBPolarity", "slotBGain", "slotBPan", "slotBMicRadial", "slotBMicProximity"));

    let mut out = col().w_full().gap(12.0).child(ab_row);

    // Dual-IR Alignment Panel (when both IR A & IR B are loaded)
    if has_a && has_b {
        let ia = &s.client.ext.ir_alignment;
        let w = 680.0_f32;
        let h = 110.0_f32;
        let mid = h * 0.5;
        let mut sh = Shape::new().view_box(w, h);
        sh = sh.line([0.0, mid], [w, mid], 1.0, LineCap::Butt, theme.plot_grid());

        let draw_wave = |mut shape: Shape, samples: &[f32], col: Color, shift_px: f32| -> Shape {
            if samples.len() >= 2 {
                let mut p = Path::new();
                let n = samples.len();
                for (i, &v) in samples.iter().enumerate() {
                    let x = ((i as f32 / (n - 1) as f32) * w + shift_px).clamp(0.0, w);
                    let y = mid - v.clamp(-1.0, 1.0) * (h * 0.44);
                    if i == 0 { p = p.move_to([x, y]); } else { p = p.line_to([x, y]); }
                }
                shape = shape.stroke_path(&p, 1.6, LineCap::Round, col);
            }
            shape
        };
        sh = draw_wave(sh, &ia.waveform_a, theme.info_col(), 0.0);
        sh = draw_wave(sh, &ia.waveform_b, theme.accent(), (offset_ms as f32) * 18.0);

        let nid_auto = node.id.clone();
        let nid_zero = node.id.clone();
        let nid_n1 = node.id.clone();
        let nid_n2 = node.id.clone();
        let nid_n3 = node.id.clone();
        let nid_n4 = node.id.clone();
        let aligned_ms = ia.aligned_offset_ms;
        let aligned_inv_b = ia.invert_b;
        let dist_cm = offset_ms * 34.3;

        let align_card = col()
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(10.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(text("DUAL-IR PHASE & DELAY ALIGNMENT").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
                    .child(text(format!("Match {:.0}%", ia.match_score * 100.0)).font(theme.ui_font(10.5, 700.0)).color(if ia.match_score >= 0.7 { theme.success() } else { theme.warning() }))
                    .child(text(format!("({dist_cm:+.1} cm)")).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                    .child(spacer())
                    .child(skinned_button("ira/n-10", theme, &s.assets, ButtonLook::Tool, None, Some("-0.1"), None, 22.0, 9.5, false, move |s| {
                        s.proto.set_node_param(&mut s.client, &nid_n1, "slotBOffset", (offset_ms - 0.1).clamp(-10.0, 10.0));
                        s.request_response_if_needed();
                    }))
                    .child(skinned_button("ira/n-01", theme, &s.assets, ButtonLook::Tool, None, Some("-.01"), None, 22.0, 9.5, false, move |s| {
                        s.proto.set_node_param(&mut s.client, &nid_n2, "slotBOffset", (offset_ms - 0.01).clamp(-10.0, 10.0));
                        s.request_response_if_needed();
                    }))
                    .child(text(format!("{offset_ms:+.2} ms")).font(theme.ui_font(11.0, 700.0)).color(theme.accent()))
                    .child(skinned_button("ira/n+01", theme, &s.assets, ButtonLook::Tool, None, Some("+.01"), None, 22.0, 9.5, false, move |s| {
                        s.proto.set_node_param(&mut s.client, &nid_n3, "slotBOffset", (offset_ms + 0.01).clamp(-10.0, 10.0));
                        s.request_response_if_needed();
                    }))
                    .child(skinned_button("ira/n+10", theme, &s.assets, ButtonLook::Tool, None, Some("+0.1"), None, 22.0, 9.5, false, move |s| {
                        s.proto.set_node_param(&mut s.client, &nid_n4, "slotBOffset", (offset_ms + 0.1).clamp(-10.0, 10.0));
                        s.request_response_if_needed();
                    }))
                    .child(skinned_button("ira/auto", theme, &s.assets, ButtonLook::Primary, None, Some("Auto Align"), None, 24.0, 10.0, false, move |s| {
                        s.proto.set_node_param(&mut s.client, &nid_auto, "slotBOffset", aligned_ms);
                        s.proto.set_node_param(&mut s.client, &nid_auto, "slotBPolarity", if aligned_inv_b { 1.0 } else { 0.0 });
                        s.request_response_if_needed();
                    }))
                    .child(skinned_button("ira/zero", theme, &s.assets, ButtonLook::Edged, None, Some("Zero"), None, 24.0, 10.0, false, move |s| {
                        s.proto.set_node_param(&mut s.client, &nid_zero, "slotBOffset", 0.0);
                        s.request_response_if_needed();
                    })),
            )
            .child(el().w_full().h(h).radius(6.0).fill(theme.input()).child(canvas(sh).w_full().h(h)));

        out = out.child(align_card);
    }

    out
}

// ── 2. Graphic EQ Vertical Slider Rack (`paramsPanel/panel.ts`) ────────────────

fn build_graphic_eq_rack(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let band_params: Vec<&EffectParamInfo> = info
        .parameters
        .iter()
        .filter(|p| p.unit == "dB" && !p.advanced && (p.key.contains("band") || p.key.contains("Band") || p.key.contains("gain") || p.key.contains("hz") || p.name.contains("Hz") || p.name.contains("k")))
        .collect();

    let nid_rst = node.id.clone();
    let reset_keys: Vec<(String, f64)> = band_params.iter().map(|p| (p.key.clone(), p.default_value)).collect();

    let mut sliders = row().w_full().justify_around().gap(6.0).py(8.0);
    for p in &band_params {
        let val = node.param(&p.key, p.default_value);
        let norm = norm_from_value(p, val) as f32;
        let track_h = 128.0_f32;
        let fill_y = (1.0 - norm) * track_h;
        let mid_y = track_h * 0.5;
        let nid_drag = node.id.clone();
        let nid_dbl = node.id.clone();
        let p_drag = (*p).clone();
        let pk_dbl = p.key.clone();
        let def_dbl = p.default_value;

        let fader = el()
            .key(format!("geq/fader/{}/{}", node.id, p.key))
            .w(28.0)
            .h(track_h)
            .cursor(Cursor::ResizeNs)
            .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                match d.phase {
                    Phase::Down => {
                        if d.clicks >= 2 {
                            s.proto.set_node_param(&mut s.client, &nid_dbl, &pk_dbl, def_dbl);
                            s.request_response_if_needed();
                        }
                        d.data = norm;
                    }
                    Phase::Move => {
                        let t = (d.data - d.dy / track_h).clamp(0.0, 1.0) as f64;
                        let v = value_from_norm(&p_drag, t);
                        s.proto.set_node_param(&mut s.client, &nid_drag, &p_drag.key, v);
                        s.request_response_if_needed();
                    }
                    Phase::Up => {}
                }
            })
            // Rail groove
            .child(el().absolute(12.0, 0.0).w(4.0).h(track_h).radius(2.0).fill(theme.input()))
            // Center 0 dB line
            .child(el().absolute(4.0, mid_y - 0.5).w(20.0).h(1.0).fill(set_alpha(theme.text(), 0.25)))
            // Active fill from center
            .child(
                el().absolute(12.0, fill_y.min(mid_y))
                    .w(4.0)
                    .h((fill_y - mid_y).abs().max(2.0))
                    .radius(2.0)
                    .fill(theme.accent()),
            )
            // Thumb cap
            .child(
                el().absolute(4.0, (fill_y - 7.0).clamp(0.0, track_h - 14.0))
                    .w(20.0)
                    .h(14.0)
                    .radius(4.0)
                    .fill(theme.elevated())
                    .border(1.5, theme.accent()),
            );

        sliders = sliders.child(
            col()
                .items_center()
                .gap(5.0)
                .child(text(format!("{val:+.1}")).font(theme.ui_font(9.5, 600.0)).color(theme.accent()))
                .child(fader)
                .child(text(p.name.as_str()).font(theme.ui_font(9.0, 700.0)).color(theme.text_secondary())),
        );
    }

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("GRAPHIC EQ BANDS (DRAG OR DOUBLE-CLICK TO RESET)").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                .child(spacer())
                .child(skinned_button("geq/reset", theme, &s.assets, ButtonLook::Edged, None, Some("Reset Flat"), None, 24.0, 10.5, false, move |s| {
                    for (k, dv) in &reset_keys {
                        s.proto.set_node_param(&mut s.client, &nid_rst, k, *dv);
                    }
                    s.request_response_if_needed();
                })),
        )
        .child(sliders);
    card = apply_control_box(card, &theme.skin.group, None);
    card
}
// ── 3. Simple Cabinet Actions (`cabResponse.ts`) ───────────────────────────────

fn build_simple_cab_actions(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let nid = node.id.clone();
    let nt = node.node_type.clone();
    let params = json!(node.params);
    let disp = s.client.node_display_name(node);

    let mut bar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(skinned_button("scab/match", theme, &s.assets, ButtonLook::Edged, Some("ui-search"), Some("Match an IR…"), None, 26.0, 11.0, false, move |s| {
            s.close_all_popovers();
            s.resource_picker_for_cab_match = true;
            s.resource_picker_tab = 0;
            s.resource_search = rune::TextEdit::new("");
            s.resource_picker = Some(ResourcePickerState {
                node_id: nid.clone(),
                resource_type: "ir".to_string(),
                resource_index: 0,
                search: String::new(),
                category: String::new(),
                original_resource_id: String::new(),
            });
        }))
        .child(skinned_button("scab/export", theme, &s.assets, ButtonLook::Edged, Some("ui-save"), Some("Export as IR"), None, 26.0, 11.0, false, move |s| {
            s.proto.export_effect_as_ir(&nt, params.clone(), &format!("{disp} IR"));
        }));

    if let Some(m) = &s.client.ext.simple_cab_match {
        if m.error.is_empty() && !m.params.is_empty() {
            bar = bar.child(
                el().px(8.0)
                    .py(3.0)
                    .radius(5.0)
                    .fill(theme.accent_tint())
                    .child(
                        text(format!("Matched · {:.1} dB RMS error", m.rms_error_db))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.accent()),
                    ),
            );
        }
    }
    bar
}

// ── 4. Noise Gate & Multi-band Gate Learn (`gateLearnPanel.ts`) ────────────────

fn build_gate_learn_panel(s: &AppState, node: &GraphNode, theme: &Theme, is_multiband: bool) -> El {
    let gl = &s.client.ext.gate_learn;
    let listening = gl.state == "listening" && gl.node_id == node.id;
    let nid1 = node.id.clone();
    let was_bypassed = !node.enabled;

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text(if is_multiband { "NOISE FLOOR BY BAND" } else { "NOISE FLOOR DETECTOR" }).font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
                .child(spacer())
                .child(
                    text(if listening {
                        format!("Listening {:.0}%…", gl.progress * 100.0)
                    } else if gl.state == "done" && gl.node_id == node.id {
                        format!("Floor {:.1} dB → Threshold {:.1} dB", gl.noise_floor_db, gl.threshold_db)
                    } else {
                        "Hold guitar still and click Learn".to_string()
                    })
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.text_muted()),
                )
                .child(skinned_button(
                    &format!("gl/btn/{}", node.id),
                    theme,
                    &s.assets,
                    if listening { ButtonLook::Unsaved } else { ButtonLook::Primary },
                    None,
                    Some(if listening { "Cancel" } else { "Learn (2s)" }),
                    None,
                    24.0,
                    10.5,
                    false,
                    move |s| {
                        if !listening && was_bypassed {
                            s.proto.set_node_bypassed(&mut s.client, &nid1, false);
                        }
                        s.proto.gate_learn(if listening { "cancel" } else { "start" }, "preset", &nid1);
                    },
                )),
        );

    if is_multiband {
        let labels = ["<150Hz", "150-400", "400-1k", "1k-2.5k", "2.5k-6k", ">6kHz"];
        let mut bars = row().w_full().gap(6.0);
        for (i, lbl) in labels.iter().enumerate() {
            let db = gl.bands_floor_db.get(i).copied().unwrap_or(-80.0);
            let thr = gl.bands_threshold_db.get(i).copied();
            let norm = ((db + 96.0) / 96.0).clamp(0.05, 1.0) as f32;
            let mut bcol = col()
                .grow(1.0)
                .min_w(0.0)
                .items_center()
                .gap(4.0)
                .child(
                    el().w_full()
                        .h(8.0)
                        .radius(4.0)
                        .fill(theme.input())
                        .child(el().w(90.0 * norm).h(8.0).radius(4.0).fill(theme.accent())),
                )
                .child(text(*lbl).font(theme.ui_font(8.5, 600.0)).color(theme.text_muted()));
            if let Some(t) = thr {
                bcol = bcol.child(text(format!("{t:.0}dB")).font(theme.ui_font(8.0, 600.0)).color(theme.accent()));
            }
            bars = bars.child(bcol);
        }
        card = card.child(bars);
    } else {
        let norm = ((gl.noise_floor_db + 96.0) / 96.0).clamp(0.04, 1.0) as f32;
        card = card.child(
            el().w_full()
                .h(10.0)
                .radius(5.0)
                .fill(theme.input())
                .child(el().w(620.0 * norm).h(10.0).radius(5.0).fill(theme.accent())),
        );
    }

    apply_control_box(card, &theme.skin.group, None)
}

// ── 5. Multi-band Compressor / Distortion 4-Band Crossover Plot ────────────────

fn build_multiband_plot(s: &AppState, node: &GraphNode, theme: &Theme, is_dist: bool) -> El {
    let w = 680.0_f32;
    let h = 150.0_f32;
    let x1_hz = node.param("crossover1", 150.0);
    let x2_hz = node.param("crossover2", 800.0);
    let x3_hz = node.param("crossover3", 3200.0);

    let f2x = |f: f64| -> f32 {
        let t = (f.clamp(20.0, 20000.0).ln() - 20.0_f64.ln()) / (20000.0_f64.ln() - 20.0_f64.ln());
        (t as f32) * w
    };
    let x2f = move |x: f32| -> f64 {
        let t = (x / w).clamp(0.0, 1.0) as f64;
        (20.0_f64.ln() + t * (20000.0_f64.ln() - 20.0_f64.ln())).exp()
    };

    let mut sh = Shape::new().view_box(w, h);
    let band_cols = [theme.info_col(), theme.success(), theme.accent(), theme.warning()];
    let bounds = [0.0, f2x(x1_hz), f2x(x2_hz), f2x(x3_hz), w];
    for i in 0..4 {
        let bx0 = bounds[i];
        let bx1 = bounds[i + 1];
        // Subtle band tint strip at top
        sh = sh.line([bx0 + 2.0, 6.0], [bx1 - 2.0, 6.0], 4.0, LineCap::Round, set_alpha(band_cols[i], 0.65));
        // Live gain-reduction drop bar from top when compressor telemetry is active
        let mb = &s.client.ext.multiband_bands[i];
        if !is_dist && mb.gr_db < -0.2 {
            let gr_h = ((-mb.gr_db).clamp(0.0, 24.0) / 24.0) as f32 * (h * 0.55);
            let mid_x = (bx0 + bx1) * 0.5;
            sh = sh.line(
                [mid_x, 10.0],
                [mid_x, 10.0 + gr_h],
                ((bx1 - bx0) - 8.0).max(4.0),
                LineCap::Butt,
                set_alpha(band_cols[i], 0.22),
            );
        }
        // Threshold / Drive guide line
        let key = if is_dist { format!("drive{}", i + 1) } else { format!("threshold{}", i + 1) };
        let val = node.param(&key, if is_dist { 0.4 } else { -24.0 });
        let ny = if is_dist {
            h * (1.0 - (val.clamp(0.0, 1.0) as f32) * 0.8 - 0.1)
        } else {
            h * (((-val).clamp(0.0, 60.0) / 60.0) as f32 * 0.8 + 0.1)
        };
        sh = sh.line([bx0 + 4.0, ny], [bx1 - 4.0, ny], 2.0, LineCap::Round, band_cols[i]);
    }
    // Live input spectrum
    if s.client.spectrum_bins.len() >= 2 {
        let mut p = Path::new();
        for (i, &db) in s.client.spectrum_bins.iter().enumerate() {
            let x = (i as f32 / (s.client.spectrum_bins.len() - 1) as f32) * w;
            let y = h * (1.0 - ((db + 90.0) / 90.0).clamp(0.0, 1.0) as f32);
            if i == 0 { p = p.move_to([x, y]); } else { p = p.line_to([x, y]); }
        }
        sh = sh.stroke_path(&p, 1.4, LineCap::Round, theme.plot_spectrum_line());
    }
    // Live output spectrum overlay
    if s.client.output_spectrum_bins.len() >= 2 {
        let mut p = Path::new();
        for (i, &db) in s.client.output_spectrum_bins.iter().enumerate() {
            let x = (i as f32 / (s.client.output_spectrum_bins.len() - 1) as f32) * w;
            let y = h * (1.0 - ((db + 90.0) / 90.0).clamp(0.0, 1.0) as f32);
            if i == 0 { p = p.move_to([x, y]); } else { p = p.line_to([x, y]); }
        }
        sh = sh.stroke_path(&p, 1.4, LineCap::Round, set_alpha(theme.accent(), 0.85));
    }

    let mut stage = el().w(w).h(h).radius(6.0).fill(theme.input()).child(canvas(sh).size(w, h));
    for (idx, (key, hz)) in [("crossover1", x1_hz), ("crossover2", x2_hz), ("crossover3", x3_hz)].into_iter().enumerate() {
        let cx = f2x(hz);
        let nid = node.id.clone();
        stage = stage.child(
            el().key(format!("mb/xo/{}/{idx}", node.id))
                .absolute(cx - 5.0, 0.0)
                .w(10.0)
                .h(h)
                .center()
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                    match d.phase {
                        Phase::Down => {
                            d.data = cx;
                        }
                        Phase::Move => {
                            let new_hz = x2f(d.data + d.dx).clamp(40.0, 14000.0);
                            s.proto.set_node_param(&mut s.client, &nid, key, new_hz);
                        }
                        Phase::Up => {}
                    }
                })
                .child(el().w(2.0).h(h).fill(set_alpha(theme.text(), 0.5))),
        );
    }

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(text(if is_dist { "4-BAND DISTORTION CROSSOVERS" } else { "4-BAND COMPRESSOR CROSSOVERS" }).font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
                .child(spacer())
                .child(text(format!("{x1_hz:.0} Hz · {x2_hz:.0} Hz · {x3_hz:.0} Hz")).font(theme.ui_font(10.0, 600.0)).color(theme.text_muted())),
        )
        .child(stage);
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

// ── 6. Signal Analyzer (`paramsPanel/panel.ts`, `telemetry.ts`) ────────────────

fn build_signal_analyzer_panel(s: &AppState, _node: &GraphNode, theme: &Theme) -> El {
    let az = &s.client.ext.analyzer;
    let l = &s.client.ext.dsp_perf.node_loudness;
    let mom_lufs = if az.momentary_lufs > -119.0 { az.momentary_lufs } else { l.momentary };
    let st_lufs = if az.short_term_lufs > -119.0 { az.short_term_lufs } else { l.short_term };
    let int_lufs = if az.integrated_lufs > -119.0 { az.integrated_lufs } else { l.integrated };
    let channels = az.active_channels.max(s.client.telemetry.input.channel_count).max(2);

    let tile = |lbl: &str, val: String| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .padding(8.0)
            .gap(2.0)
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(text(lbl).font(theme.ui_font(8.0, 700.0).tracking(0.5)).color(theme.text_muted()))
            .child(text(val).font(theme.ui_font(11.5, 700.0)).color(theme.text()))
    };

    // Bark Perception bar chart
    let bw = 640.0_f32;
    let bh = 74.0_f32;
    let mut bsh = Shape::new().view_box(bw, bh);
    let bands = if az.bark_bands.is_empty() { vec![-80.0; 24] } else { az.bark_bands.clone() };
    let n = bands.len().max(1);
    let step = bw / n as f32;
    for (i, &db) in bands.iter().enumerate() {
        let norm = ((db + 90.0) / 90.0).clamp(0.03, 1.0);
        let x = i as f32 * step + step * 0.5;
        let col = mix(theme.info_col(), theme.accent(), norm);
        bsh = bsh.line([x, bh], [x, bh * (1.0 - norm)], (step - 3.0).max(2.0), LineCap::Butt, col);
    }

    // Live Spectrogram Waterfall (recent frames from `az.spectrogram_rows`)
    let sw = 640.0_f32;
    let sh_h = 68.0_f32;
    let mut wsh = Shape::new().view_box(sw, sh_h);
    if !az.spectrogram_rows.is_empty() {
        let rows = az.spectrogram_rows.len();
        let row_h = (sh_h / rows.max(1) as f32).max(1.5);
        for (ri, frame) in az.spectrogram_rows.iter().rev().enumerate() {
            let y = ri as f32 * row_h + row_h * 0.5;
            let bins = frame.len().min(64).max(1);
            let bin_w = sw / bins as f32;
            let stride = (frame.len() / bins).max(1);
            for bi in 0..bins {
                let db = frame[bi * stride];
                let norm = ((db + 90.0) / 90.0).clamp(0.0, 1.0);
                if norm > 0.08 {
                    let c = mix(theme.info_col(), theme.accent(), norm);
                    let x0 = bi as f32 * bin_w;
                    wsh = wsh.line([x0, y], [x0 + bin_w + 0.5, y], row_h + 0.4, LineCap::Butt, set_alpha(c, norm));
                }
            }
        }
    }

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(text("SIGNAL ANALYZER METRICS").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(tile("PEAK dBFS", format!("{:.1}", az.peak_dbfs)))
                .child(tile("RMS dBFS", format!("{:.1}", az.rms_dbfs)))
                .child(tile("PEAK %FS", format!("{:.1}%", az.peak_percent)))
                .child(tile("RMS %FS", format!("{:.1}%", az.rms_percent)))
                .child(tile("RMS dBu", format!("{:.1}", az.rms_dbu)))
                .child(tile("RMS dBV", format!("{:.1}", az.rms_dbv))),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(tile("RMS Vrms", format!("{:.3} V", az.rms_volts)))
                .child(tile("MOMENTARY", format!("{mom_lufs:.1} LUFS")))
                .child(tile("SHORT-TERM", format!("{st_lufs:.1} LUFS")))
                .child(tile("INTEGRATED", format!("{int_lufs:.1} LUFS")))
                .child(tile("MODE", if az.stereo { "Stereo".to_string() } else { "Mono".to_string() }))
                .child(tile("CHANNELS", format!("{channels}"))),
        )
        .child(text("SPECTROGRAM WATERFALL").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
        .child(el().w_full().h(sh_h).radius(6.0).fill(theme.input()).child(canvas(wsh).w_full().h(sh_h)))
        .child(text("BARK PERCEPTION SPECTRUM").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
        .child(el().w_full().h(bh).radius(6.0).fill(theme.input()).child(canvas(bsh).w_full().h(bh)));
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

// ── 7. 3D Spatializer Radar (`spatialPanner.ts`) ───────────────────────────────

fn build_spatial_3d_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let az_deg = node.param("azimuth", 0.0);
    let dist = node.param("distance", 1.0).clamp(0.1, 10.0);
    let elev_deg = node.param("elevation", 0.0);
    let sp = &s.client.ext.spatial;

    let sz = 180.0_f32;
    let cx = sz * 0.5;
    let cy = sz * 0.5;
    let r_max = sz * 0.42;

    let dist_to_norm = |d: f64| -> f32 {
        let t = (d.clamp(0.1, 10.0).ln() - 0.1_f64.ln()) / (10.0_f64.ln() - 0.1_f64.ln());
        t.clamp(0.05, 1.0) as f32
    };
    let norm_to_dist = |n: f32| -> f64 {
        let t = n.clamp(0.05, 1.0) as f64;
        (0.1_f64.ln() + t * (10.0_f64.ln() - 0.1_f64.ln())).exp()
    };

    let mut sh = Shape::new().view_box(sz, sz);
    for ring in [0.33_f32, 0.66, 1.0] {
        let rr = r_max * ring;
        let mut p = Path::new();
        for step in 0..=48 {
            let a = (step as f32 / 48.0) * std::f32::consts::TAU;
            let pt = [cx + a.cos() * rr, cy + a.sin() * rr];
            if step == 0 { p = p.move_to(pt); } else { p = p.line_to(pt); }
        }
        sh = sh.stroke_path(&p, 1.0, LineCap::Butt, theme.plot_grid());
    }
    sh = sh.line([cx - r_max, cy], [cx + r_max, cy], 1.0, LineCap::Butt, theme.plot_grid());
    sh = sh.line([cx, cy - r_max], [cx, cy + r_max], 1.0, LineCap::Butt, theme.plot_grid());
    // Listener head at center
    sh = fill_circle(sh, [cx, cy], 7.0, set_alpha(theme.text(), 0.35));

    // Motion trail history from `spatialPosition`
    if !sp.trail.is_empty() {
        let tn = sp.trail.len().max(1) as f32;
        for (i, &(taz, tdist)) in sp.trail.iter().enumerate() {
            let trad = (taz as f32).to_radians();
            let tr = dist_to_norm(tdist as f64) * r_max;
            let tx = cx + trad.sin() * tr;
            let ty = cy - trad.cos() * tr;
            let alpha = ((i + 1) as f32 / tn) * 0.45;
            sh = fill_circle(sh, [tx, ty], 3.5, set_alpha(theme.accent(), alpha));
        }
    }

    // Sound source position
    let rad = (az_deg as f32).to_radians();
    let norm_d = dist_to_norm(dist);
    let sx = cx + rad.sin() * (norm_d * r_max);
    let sy = cy - rad.cos() * (norm_d * r_max);
    sh = sh.line([cx, cy], [sx, sy], 1.8, LineCap::Round, set_alpha(theme.accent(), 0.55));
    sh = fill_circle(sh, [sx, sy], 8.0, theme.accent());
    sh = fill_circle(sh, [sx, sy], 3.0, Color::WHITE);

    let nid = node.id.clone();
    let nid_elev = node.id.clone();
    let radar = el()
        .key(format!("sp3d/radar/{}", node.id))
        .size(sz, sz)
        .radius(sz * 0.5)
        .fill(theme.input())
        .border(1.0, theme.border())
        .cursor(Cursor::Grab)
        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
            match d.phase {
                Phase::Down => {
                    s.spatial_drag_start = Some((sx, sy));
                }
                Phase::Move => {
                    let (start_x, start_y) = s.spatial_drag_start.unwrap_or((sx, sy));
                    let dx = (start_x + d.dx) - cx;
                    let dy = cy - (start_y + d.dy);
                    let az = dx.atan2(dy).to_degrees() as f64;
                    let dist_n = ((dx * dx + dy * dy).sqrt() / r_max).clamp(0.05, 1.0);
                    let dist_v = norm_to_dist(dist_n);
                    s.proto.set_node_param(&mut s.client, &nid, "azimuth", az);
                    s.proto.set_node_param(&mut s.client, &nid, "distance", dist_v);
                }
                Phase::Up => {
                    s.spatial_drag_start = None;
                }
            }
        })
        .child(canvas(sh).size(sz, sz));

    let elev_knob = rotary_knob(
        &format!("sp3d/elev/{}", node.id),
        theme,
        &s.assets,
        36.0,
        ((elev_deg + 90.0) / 180.0).clamp(0.0, 1.0) as f32,
        0.5,
        "ELEVATION",
        &format!("{elev_deg:+.0}°"),
        None,
        move |s, norm| {
            s.proto.set_node_param(&mut s.client, &nid_elev, "elevation", (norm as f64) * 180.0 - 90.0);
        },
    );

    let mut card = row()
        .w_full()
        .padding(14.0)
        .gap(18.0)
        .center_y()
        .child(radar)
        .child(elev_knob)
        .child(
            col()
                .grow(1.0)
                .gap(8.0)
                .child(text("3D SPATIAL RADAR (DRAG SOURCE)").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
                .child(text(format!("Azimuth: {az_deg:+.0}°   Elevation: {elev_deg:+.0}°   Distance: {dist:.2} m")).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                .child(text(format!("ITD: {:.0} µs   ILD: {:+.1} dB", sp.itd_us, sp.ild_db)).font(theme.ui_font(11.0, 500.0)).color(theme.text_muted())),
        );
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

// ── 8. Mixer Dynamic Input Channel Strips (`mixerInput.ts`) ────────────────────

fn build_mixer_inputs_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let incoming: Vec<String> = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            p.graph
                .edges
                .iter()
                .filter(|e| e.to == node.id)
                .map(|e| {
                    p.graph
                        .find_node(&e.from)
                        .map(|n| s.client.node_display_name(n))
                        .unwrap_or_else(|| e.from.clone())
                })
                .collect()
        })
        .unwrap_or_default();

    let count = incoming.len().max(2);
    let mut strips = row().w_full().gap(10.0);
    for i in 0..count {
        let src_name = incoming
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("Branch {}", i + 1));
        let lvl_key = format!("level_{i}");
        let pan_key = format!("pan_{i}");
        let dly_key = format!("delay_{i}");
        let mute_key = format!("mute_{i}");
        let lvl = node.param(&lvl_key, 0.0);
        let pan = node.param(&pan_key, 0.0);
        let dly = node.param(&dly_key, 0.0);
        let muted = node.param(&mute_key, 0.0) >= 0.5;
        let nid1 = node.id.clone();
        let nid2 = node.id.clone();
        let nid3 = node.id.clone();
        let nid4 = node.id.clone();
        let lk = lvl_key.clone();
        let pk = pan_key.clone();
        let dk = dly_key.clone();
        let mk = mute_key.clone();

        strips = strips.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .padding(10.0)
                .gap(8.0)
                .items_center()
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(text(format!("IN {} · {}", i + 1, src_name)).font(theme.ui_font(10.0, 700.0)).color(theme.text_secondary()).truncate())
                .child(
                    row()
                        .gap(8.0)
                        .child(rotary_knob(&format!("mx/lvl/{}/{i}", node.id), theme, &s.assets, 30.0, ((lvl + 60.0) / 72.0).clamp(0.0, 1.0) as f32, 0.833, "LEVEL", &format!("{lvl:+.1}dB"), None, move |s, norm| {
                            s.proto.set_node_param(&mut s.client, &nid1, &lk, (norm as f64) * 72.0 - 60.0);
                        }))
                        .child(rotary_knob(&format!("mx/pan/{}/{i}", node.id), theme, &s.assets, 30.0, ((pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32, 0.5, "PAN", if pan.abs() < 0.05 { "C" } else if pan < 0.0 { "L" } else { "R" }, None, move |s, norm| {
                            s.proto.set_node_param(&mut s.client, &nid2, &pk, (norm as f64) * 2.0 - 1.0);
                        }))
                        .child(rotary_knob(&format!("mx/dly/{}/{i}", node.id), theme, &s.assets, 30.0, (dly / 30.0).clamp(0.0, 1.0) as f32, 0.0, "DELAY", &format!("{dly:.1}ms"), None, move |s, norm| {
                            s.proto.set_node_param(&mut s.client, &nid4, &dk, (norm as f64) * 30.0);
                        })),
                )
                .child(skinned_button(&format!("mx/m/{}/{i}", node.id), theme, &s.assets, if muted { ButtonLook::Unsaved } else { ButtonLook::Edged }, None, Some(if muted { "Muted" } else { "Mute" }), None, 22.0, 10.0, false, move |s| {
                    s.proto.set_node_param(&mut s.client, &nid3, &mk, if muted { 0.0 } else { 1.0 });
                })),
        );
    }

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(text("MIXER INPUT CHANNELS").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
        .child(strips);
    card = apply_control_box(card, &theme.skin.group, None);
    card
}
// ── 9. Hosted VST3/AU Plugin (`pluginHostPanel.ts`) ────────────────────────────

fn build_hosted_plugin_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let cur_ref = node.resource_at(0);
    let cur_id = cur_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
    let cur_name = cur_ref
        .and_then(|r| {
            s.client
                .find_library_resource("plugin", &r.resource_id)
                .map(|lr| lr.name.clone())
                .or_else(|| if !r.resource_id.is_empty() { Some(r.resource_id.clone()) } else { None })
        })
        .unwrap_or_else(|| "No plugin loaded".to_string());

    let nid_open = node.id.clone();
    let nid_clr = node.id.clone();
    let q = s.hosted_plugin_search.text.trim().to_lowercase();
    let plugins: Vec<LibraryResource> = s
        .client
        .resources
        .get("plugin")
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| q.is_empty() || p.name.to_lowercase().contains(&q) || p.category.to_lowercase().contains(&q))
        .collect();

    let mut list = col().w_full().max_h(210.0).scroll(rune::ScrollSpec::default()).gap(3.0);
    if plugins.is_empty() {
        list = list.child(
            text("No hosted VST3/AU plugins found — scan plugins in Settings -> Plugins.")
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_muted()),
        );
    } else {
        for p in plugins.into_iter().take(60) {
            let active = p.id == cur_id;
            let nid = node.id.clone();
            let pid = p.id.clone();
            list = list.child(
                row()
                    .key(format!("hp/{}/{}", node.id, p.id))
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(if active { theme.accent_tint() } else { theme.input() })
                    .border(1.0, if active { theme.accent() } else { theme.border() })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.proto.set_node_resource(&mut s.client, &nid, "plugin", &pid, 0);
                    })
                    .child(text(p.name).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                    .child(text(p.category).font(theme.ui_font(9.5, 500.0)).color(theme.text_muted())),
            );
        }
    }

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("HOSTED PLUGIN").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_secondary()))
                .child(text(cur_name).font(theme.ui_font(11.5, 600.0)).color(theme.accent()).truncate().grow(1.0).min_w(0.0))
                .child(skinned_button("hp/open", theme, &s.assets, ButtonLook::Primary, None, Some("Open Plugin Editor"), None, 26.0, 10.5, cur_id.is_empty(), move |s| {
                    s.proto.open_hosted_plugin_editor(&nid_open);
                }))
                .child(skinned_button("hp/clr", theme, &s.assets, ButtonLook::Edged, Some("ui-close"), None, Some(26.0), 26.0, 11.0, cur_id.is_empty(), move |s| {
                    s.proto.set_node_resource(&mut s.client, &nid_clr, "plugin", "", 0);
                })),
        )
        .child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(
                    rune::text_input(&s.hosted_plugin_search, theme.ui_font(11.5, 500.0))
                        .label("Filter hosted plugins…")
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.hosted_plugin_search),
                ),
        )
        .child(list);
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 10. NAM Blend Panel (`signalPathBlend.ts`, `BlendMix.cpp`) ─────────────────

const BLEND_PARAM_KEYS: &[(&str, &str)] = &[
    ("gain", "Gain"),
    ("drive", "Drive"),
    ("contour", "Contour"),
    ("bass", "Bass"),
    ("middle", "Middle"),
    ("treble", "Treble"),
    ("presence", "Presence"),
    ("tone", "Tone"),
    ("level", "Level"),
    ("custom_a", "Custom A"),
    ("custom_b", "Custom B"),
    ("custom_c", "Custom C"),
];

fn compute_blend_mix_readout(blend: &BlendDefinition, node: &GraphNode) -> String {
    if blend.model_mappings.is_empty() {
        return "No models in blend".to_string();
    }
    let effective_mode = node
        .config
        .get("blendModeOverride")
        .filter(|m| !m.is_empty())
        .map(|s| s.as_str())
        .unwrap_or(blend.mode.as_str());
    let snap = effective_mode == "snap";

    let has_params = blend.model_mappings.iter().any(|m| !m.parameters.is_empty());
    if has_params {
        let mut active_keys: Vec<String> = Vec::new();
        for m in &blend.model_mappings {
            for k in m.parameters.keys() {
                if !active_keys.contains(k) {
                    active_keys.push(k.clone());
                }
            }
        }
        let mut scored: Vec<(usize, f64)> = blend
            .model_mappings
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let mut dist2 = 0.0;
                let mut matched = 0usize;
                for k in &active_keys {
                    let cur = node.param(k, 0.5).clamp(0.0, 1.0);
                    if let Some(&mv) = m.parameters.get(k) {
                        let d = cur - mv.clamp(0.0, 1.0);
                        dist2 += d * d;
                        matched += 1;
                    } else {
                        dist2 += 4.0;
                    }
                }
                if matched == 0 {
                    dist2 += 9.0;
                }
                (i, dist2)
            })
            .collect();
        scored.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        if snap || scored.len() == 1 || scored[0].1 < 1e-6 {
            return format!("Playing: {}", blend.model_mappings[scored[0].0].name);
        }
        let w1 = 1.0 / scored[0].1.max(1e-6);
        let w2 = 1.0 / scored[1].1.max(1e-6);
        let sum = w1 + w2;
        let p1 = w1 / sum;
        let p2 = w2 / sum;
        if p2 < 0.02 {
            format!("Playing: {}", blend.model_mappings[scored[0].0].name)
        } else {
            format!(
                "Mix: {} {:.0}% / {} {:.0}%",
                blend.model_mappings[scored[0].0].name,
                p1 * 100.0,
                blend.model_mappings[scored[1].0].name,
                p2 * 100.0
            )
        }
    } else {
        let mut sorted: Vec<&BlendModelMapping> = blend.model_mappings.iter().collect();
        sorted.sort_by(|a, b| a.parameter_value.partial_cmp(&b.parameter_value).unwrap_or(std::cmp::Ordering::Equal));
        let bv = node.param("blend", 0.0).clamp(0.0, 1.0);
        if sorted.len() == 1 {
            return format!("Playing: {}", sorted[0].name);
        }
        let mut lo = sorted[0];
        let mut hi = sorted[sorted.len() - 1];
        for win in sorted.windows(2) {
            if bv >= win[0].parameter_value && bv <= win[1].parameter_value {
                lo = win[0];
                hi = win[1];
                break;
            }
        }
        let span = (hi.parameter_value - lo.parameter_value).abs();
        if snap || span < 1e-6 {
            let pick = if (bv - lo.parameter_value).abs() <= (bv - hi.parameter_value).abs() { lo } else { hi };
            format!("Playing: {}", pick.name)
        } else {
            let t = ((bv - lo.parameter_value) / span).clamp(0.0, 1.0);
            format!("Mix: {} {:.0}% / {} {:.0}%", lo.name, (1.0 - t) * 100.0, hi.name, t * 100.0)
        }
    }
}

fn build_nam_blend_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let blend_id = node.config.get("blendId").cloned().unwrap_or_default();
    let blend = s.client.ext.blends.iter().find(|b| b.id == blend_id).cloned();
    let override_mode = node.config.get("blendModeOverride").cloned().unwrap_or_default();
    let nid = node.id.clone();

    let readout = blend
        .as_ref()
        .map(|b| compute_blend_mix_readout(b, node))
        .unwrap_or_else(|| "Select or edit a NAM Blend".to_string());

    let mode_btn = |val: &'static str, lbl: &'static str| {
        let active = override_mode == val;
        let nid_c = nid.clone();
        skinned_button(
            &format!("nb/mode/{}/{val}", node.id),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(lbl),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.proto.set_node_config(&mut s.client, &nid_c, "blendModeOverride", val);
            },
        )
    };

    let blend_for_edit = blend.clone();
    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .wrap()
                .child(text("NAM BLEND").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.accent()))
                .child(
                    text(blend.as_ref().map(|b| b.name.as_str()).unwrap_or("Unassigned"))
                        .font(theme.ui_font(12.0, 600.0))
                        .color(theme.text()),
                )
                .child(
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(theme.accent_tint())
                        .child(
                            text(format!("{} models", blend.as_ref().map(|b| b.model_mappings.len()).unwrap_or(0)))
                                .font(theme.ui_font(9.0, 700.0))
                                .color(theme.accent()),
                        ),
                )
                .child(spacer())
                .child(mode_btn("", "Default"))
                .child(mode_btn("interpolate", "Interpolate"))
                .child(mode_btn("snap", "Snap"))
                .child(if s.client.ext.feature_enabled("blendTools") {
                    skinned_button("nb/edit", theme, &s.assets, ButtonLook::Primary, Some("ui-edit"), Some("Edit Blend"), None, 24.0, 10.0, false, move |s| {
                        let draft = blend_for_edit.clone().unwrap_or_else(|| BlendDefinition {
                            id: format!("blend-{}", s.client.ext.blends.len() + 1),
                            name: "New NAM Blend".to_string(),
                            mode: "interpolate".to_string(),
                            axis: "params".to_string(),
                            factory: false,
                            model_mappings: Vec::new(),
                        });
                        s.blend_editor_name = rune::TextEdit::new(&draft.name);
                        s.blend_editor_draft = draft;
                        s.blend_editor_open = true;
                    })
                } else {
                    el()
                }),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .radius(6.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(text(readout).font(theme.ui_font(11.0, 600.0)).color(theme.accent()).truncate()),
        );

    // Dynamic mapped parameter knobs (displayed 0..10, stored 0..1)
    if let Some(b) = &blend {
        let mut active_params: Vec<(&str, &str, Vec<f64>)> = Vec::new();
        for &(pk, plbl) in BLEND_PARAM_KEYS {
            let mut ticks: Vec<f64> = b
                .model_mappings
                .iter()
                .filter_map(|m| m.parameters.get(pk).copied())
                .collect();
            if !ticks.is_empty() {
                ticks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                ticks.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
                active_params.push((pk, plbl, ticks));
            }
        }
        if !active_params.is_empty() {
            let mut knobs = row().w_full().gap(14.0).wrap();
            for (pk, plbl, ticks) in active_params {
                let cur = node.param(pk, 0.5).clamp(0.0, 1.0);
                let nid_k = node.id.clone();
                let pk_s = pk.to_string();
                let tick_str = ticks
                    .iter()
                    .take(5)
                    .map(|t| format!("{:.1}", t * 10.0))
                    .collect::<Vec<_>>()
                    .join(" · ");
                knobs = knobs.child(
                    col()
                        .items_center()
                        .gap(3.0)
                        .child(rotary_knob(
                            &format!("nb-k/{}/{pk}", node.id),
                            theme,
                            &s.assets,
                            46.0,
                            cur as f32,
                            0.5,
                            plbl,
                            &format!("{:.1}", cur * 10.0),
                            None,
                            move |s, norm| {
                                s.proto.set_node_param(&mut s.client, &nid_k, &pk_s, norm as f64);
                            },
                        ))
                        .child(text(tick_str).font(theme.ui_font(8.5, 500.0)).color(theme.text_muted())),
                );
            }
            card = card.child(knobs);
        }
    }

    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 11. Pickup Match Panel (`pickupResponse.ts`, `PickupMatchEffect.h`) ───────

fn build_pickup_match_panel(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let pick_card = |param_key: &'static str, heading: &'static str| {
        let p = info.find_param(param_key);
        let cur_idx = p
            .map(|pr| {
                let v = node.param(param_key, pr.default_value);
                let step = if pr.step > 0.0 { pr.step } else { 1.0 };
                ((v - pr.min_value) / step).round().max(0.0) as usize
            })
            .unwrap_or(0);
        let cur_lbl = p
            .and_then(|pr| pr.labels.get(cur_idx))
            .cloned()
            .unwrap_or_else(|| "Select Pickup…".to_string());
        let cur_info = p.and_then(|pr| pr.label_info.get(cur_idx));
        let group = cur_info.map(|li| li.group.as_str()).unwrap_or("");
        let detail = cur_info.map(|li| li.detail.as_str()).unwrap_or("");
        let is_custom = group.eq_ignore_ascii_case("Custom");
        let nid = node.id.clone();

        (
            is_custom,
            col()
                .grow(1.0)
                .min_w(0.0)
                .padding(10.0)
                .gap(4.0)
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.close_all_popovers();
                    s.enum_picker_search = rune::TextEdit::new("");
                    s.enum_picker_group.clear();
                    s.enum_menu = Some(EnumMenuState {
                        node_id: nid.clone(),
                        param_key: param_key.to_string(),
                    });
                })
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(text(heading).font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
                        .child(spacer())
                        .child(if !group.is_empty() {
                            el().px(5.0).py(1.0).radius(4.0).fill(theme.accent_tint()).child(text(group).font(theme.ui_font(8.5, 700.0)).color(theme.accent()))
                        } else {
                            el()
                        }),
                )
                .child(text(cur_lbl).font(theme.ui_font(12.5, 600.0)).color(theme.text()).truncate())
                .child(if !detail.is_empty() {
                    text(detail).font(theme.ui_font(9.5, 400.0)).color(theme.text_muted()).truncate()
                } else {
                    text("Click to browse 250+ measured pickups…").font(theme.ui_font(9.5, 400.0)).color(theme.text_muted())
                }),
        )
    };

    let (src_custom, src_card) = pick_card("source", "YOUR PICKUP");
    let (tgt_custom, tgt_card) = pick_card("target", "SOUND LIKE");

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(row().w_full().gap(10.0).child(src_card).child(tgt_card));

    // Conditional Custom Pickup Design blocks + physical model summary from engine response
    let build_design = |side: &'static str, title: &'static str| {
        let mut knobs = row().w_full().gap(10.0).wrap();
        for suffix in ["Resistance", "CapacitanceTrim"] {
            let key = format!("{side}{suffix}");
            if let Some(p) = info.find_param(&key) {
                let v = node.param(&p.key, p.default_value);
                knobs = knobs.child(param_knob(s, &node.id, p, &p.name, v, theme));
            }
        }
        let mut enums = row().w_full().gap(6.0).wrap();
        for suffix in ["DesignType", "Gauge", "Magnet", "Cover", "Wiring"] {
            let key = format!("{side}{suffix}");
            if let Some(p) = info.find_param(&key) {
                let v = node.param(&p.key, p.default_value);
                let step = if p.step > 0.0 { p.step } else { 1.0 };
                let idx = ((v - p.min_value) / step).round().max(0.0) as usize;
                let lbl = p.labels.get(idx).map(|x| x.as_str()).unwrap_or("…");
                let nid_c = node.id.clone();
                let pk_c = p.key.clone();
                enums = enums.child(skinned_button(
                    &format!("pm-des/{}/{key}", node.id),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(&format!("{}: {lbl}", p.name)),
                    None,
                    24.0,
                    9.5,
                    false,
                    move |s| {
                        s.close_all_popovers();
                        s.enum_picker_search = rune::TextEdit::new("");
                        s.enum_picker_group.clear();
                        s.enum_menu = Some(EnumMenuState {
                            node_id: nid_c.clone(),
                            param_key: pk_c.clone(),
                        });
                    },
                ));
            }
        }

        // Physical summary predicted by C++ PickupMatchEffect
        let sum = &s.client.response_summary;
        let peak_hz = sum.get(&format!("{side}PeakHz")).copied();
        let ind_h = sum.get(&format!("{side}InductanceH")).copied();
        let q_val = sum.get(&format!("{side}Q")).copied();
        let cap_pf = sum.get(&format!("{side}CapacitancePf")).copied();
        let summary_line = if let (Some(pk), Some(ind), Some(q)) = (peak_hz, ind_h, q_val) {
            format!(
                "Predicted: {:.0} Hz peak · Q {:.2} · {:.2} H{}",
                pk,
                q,
                ind,
                cap_pf.map(|c| format!(" · {:.0} pF", c)).unwrap_or_default()
            )
        } else {
            String::new()
        };

        col()
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, set_alpha(theme.accent(), 0.35))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(text(title).font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.accent()))
                    .child(spacer())
                    .child(if !summary_line.is_empty() {
                        text(summary_line).font(theme.ui_font(10.0, 500.0)).color(theme.text_secondary())
                    } else {
                        el()
                    }),
            )
            .child(enums)
            .child(knobs)
    };

    if src_custom {
        card = card.child(build_design("source", "CUSTOM SOURCE PICKUP DESIGN"));
    }
    if tgt_custom {
        card = card.child(build_design("target", "CUSTOM TARGET PICKUP DESIGN"));
    }

    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 12. Pitch Shift Dynamic Range Reconciliation (`pitchShiftRange.ts`) ────────

fn build_pitch_shift_range_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let min_st = node.param("minSemitones", -12.0).round().clamp(-12.0, 11.0);
    let max_st = node.param("maxSemitones", 12.0).round().clamp(min_st + 1.0, 12.0);
    let snap = node.param("stepMode", 1.0) >= 0.5;
    let cur_st = node.param("semitones", 0.0).clamp(min_st, max_st);
    let span = (max_st - min_st).max(1.0);
    let norm = ((cur_st - min_st) / span) as f32;

    let nid_k = node.id.clone();
    let nid_snap = node.id.clone();
    let nid_min_d = node.id.clone();
    let nid_min_u = node.id.clone();
    let nid_max_d = node.id.clone();
    let nid_max_u = node.id.clone();

    let mut card = row()
        .w_full()
        .padding(12.0)
        .gap(14.0)
        .center_y()
        .wrap()
        .child(rotary_knob(
            &format!("ps/shift/{}", node.id),
            theme,
            &s.assets,
            54.0,
            norm,
            ((0.0 - min_st) / span).clamp(0.0, 1.0) as f32,
            "SEMITONES",
            &if snap { format!("{:+.0} st", cur_st.round()) } else { format!("{:+.2} st", cur_st) },
            None,
            move |s, n| {
                let raw = min_st + (n as f64) * span;
                let v = if snap { raw.round() } else { (raw * 100.0).round() / 100.0 };
                s.proto.set_node_param(&mut s.client, &nid_k, "semitones", v.clamp(min_st, max_st));
            },
        ))
        .child(
            col()
                .gap(6.0)
                .child(text("RANGE & QUANTISE").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text(format!("Min: {:+.0}", min_st)).font(theme.ui_font(11.0, 600.0)).color(theme.text()))
                        .child(skinned_button("ps/min-", theme, &s.assets, ButtonLook::Tool, None, Some("-"), Some(22.0), 22.0, 11.0, min_st <= -12.0, move |s| {
                            let nv = (min_st - 1.0).clamp(-12.0, 11.0);
                            s.proto.set_node_param(&mut s.client, &nid_min_d, "minSemitones", nv);
                        }))
                        .child(skinned_button("ps/min+", theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(22.0), 22.0, 11.0, min_st >= 11.0, move |s| {
                            let nv = (min_st + 1.0).clamp(-12.0, 11.0);
                            s.proto.set_node_param(&mut s.client, &nid_min_u, "minSemitones", nv);
                            if max_st <= nv {
                                s.proto.set_node_param(&mut s.client, &nid_min_u, "maxSemitones", (nv + 1.0).min(12.0));
                            }
                            if cur_st < nv {
                                s.proto.set_node_param(&mut s.client, &nid_min_u, "semitones", nv);
                            }
                        }))
                        .child(text(format!("Max: {:+.0}", max_st)).font(theme.ui_font(11.0, 600.0)).color(theme.text()).pl(8.0))
                        .child(skinned_button("ps/max-", theme, &s.assets, ButtonLook::Tool, None, Some("-"), Some(22.0), 22.0, 11.0, max_st <= -11.0, move |s| {
                            let nv = (max_st - 1.0).clamp(-11.0, 12.0);
                            s.proto.set_node_param(&mut s.client, &nid_max_d, "maxSemitones", nv);
                            if min_st >= nv {
                                s.proto.set_node_param(&mut s.client, &nid_max_d, "minSemitones", (nv - 1.0).max(-12.0));
                            }
                            if cur_st > nv {
                                s.proto.set_node_param(&mut s.client, &nid_max_d, "semitones", nv);
                            }
                        }))
                        .child(skinned_button("ps/max+", theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(22.0), 22.0, 11.0, max_st >= 12.0, move |s| {
                            let nv = (max_st + 1.0).clamp(-11.0, 12.0);
                            s.proto.set_node_param(&mut s.client, &nid_max_u, "maxSemitones", nv);
                        })),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(toggle_switch(&format!("ps/snap/{}", node.id), theme, snap, false, move |s| {
                            let next = !snap;
                            s.proto.set_node_param(&mut s.client, &nid_snap, "stepMode", if next { 1.0 } else { 0.0 });
                            if next {
                                s.proto.set_node_param(&mut s.client, &nid_snap, "semitones", cur_st.round().clamp(min_st, max_st));
                            }
                        }))
                        .child(text("Snap to Semitone").font(theme.ui_font(11.0, 500.0)).color(theme.text_secondary())),
                ),
        );
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 13. Custom WASM Effect Panel (`WasmEffect`) ────────────────────────────────

fn build_wasm_effect_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let wasm_ref = node.resource_at(0);
    let mod_name = wasm_ref
        .map(|r| {
            if !r.file_path.is_empty() {
                std::path::Path::new(&r.file_path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&r.file_path)
                    .to_string()
            } else if !r.resource_id.is_empty() {
                r.resource_id.clone()
            } else {
                "No .wasm module loaded".to_string()
            }
        })
        .unwrap_or_else(|| "No .wasm module loaded".to_string());
    let desc = node.config.get("wasmGuestDescriptor").cloned().unwrap_or_default();
    let nid_br = node.id.clone();
    let nid_save = node.id.clone();
    let disp = s.client.node_display_name(node);

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("CUSTOM WASM EFFECT").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.accent()))
                .child(text(mod_name).font(theme.ui_font(11.5, 600.0)).color(theme.text()).truncate().grow(1.0).min_w(0.0))
                .child(skinned_button("wasm/browse", theme, &s.assets, ButtonLook::Edged, Some("ui-folder"), Some("Load .wasm…"), None, 24.0, 10.0, false, move |s| {
                    s.proto.browse_node_resource(&nid_br, "wasm", 0);
                }))
                .child(skinned_button("wasm/save-lib", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save to Library…"), None, 24.0, 10.0, wasm_ref.is_none(), move |s| {
                    s.wasm_designer_node_id = nid_save.clone();
                    s.wasm_designer_name = rune::TextEdit::new(&disp);
                    s.wasm_designer_open = true;
                })),
        );
    if !desc.is_empty() {
        let preview: String = desc.lines().take(3).collect::<Vec<_>>().join(" · ");
        card = card.child(text(preview).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted()).truncate());
    }
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 14. Composite Effect Banner (`composite:*`) ────────────────────────────────

fn build_composite_effect_banner(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let comp_id = node.node_type.strip_prefix("composite:").unwrap_or("").to_string();
    let comp = s.client.ext.composites.iter().find(|c| c.id == comp_id);
    let cid_edit = comp_id.clone();

    let mut card = row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .center_y()
        .child(el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(text("COMPOSITE EFFECT").font(theme.ui_font(9.0, 700.0)).color(theme.accent())))
        .child(
            text(comp.map(|c| format!("{} · {} exposed params", c.name, c.exposed_params.len())).unwrap_or_else(|| comp_id.clone()))
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(if s.client.ext.feature_enabled("compositeEffects") {
            skinned_button("comp/edit-node", theme, &s.assets, ButtonLook::Primary, Some("ui-edit"), Some("Edit Composite"), None, 24.0, 10.0, false, move |s| {
                s.proto.open_composite_for_edit(&cid_edit);
                s.client.toast = Some("Opened composite effect for live chain editing".to_string());
            })
        } else {
            el()
        });
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

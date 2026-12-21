#![allow(dead_code)]

use crate::app_state::AppState;
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model::*;
use crate::model_ext::*;
use crate::theme::{Theme, apply_control_box, mix, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::widgets::{
    ButtonLook, fill_circle, icon_el, param_knob, rotary_knob_editable, skinned_button, toggle_switch, with_midi_learn,
};
use crate::ui_shared;
use rune::{
    Color, Cursor, Drag, El, LineCap, Path, Phase, Shape, SurfaceFit, Tx, canvas, col, el, row, spacer, text,
    text_input,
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
    let blend = node.param("irBlend", node.param("blend", 0.0));
    let lr_split = node.param("lrSplit", node.param("stereoSplit", 0.0)) >= 0.5;
    let mics_on = node.param("micEmulation", node.param("micsEnabled", 0.0)) >= 0.5;
    let inv_a = node.param("slotAPolarity", node.param("invertA", 0.0)) >= 0.5;
    let inv_b = node.param("slotBPolarity", node.param("invertB", 0.0)) >= 0.5;

    let ir_a_ref = node.resource_at(0);
    let ir_b_ref = node.resource_at(1);
    let ir_a = ir_a_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
    let ir_a_path = ir_a_ref.map(|r| r.file_path.clone()).unwrap_or_default();
    let ir_b = ir_b_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
    let ir_b_path = ir_b_ref.map(|r| r.file_path.clone()).unwrap_or_default();
    let has_a = !ir_a.is_empty() || !ir_a_path.is_empty();
    let has_b = !ir_b.is_empty() || !ir_b_path.is_empty();
    let mut ir_list: Vec<&LibraryResource> = s
        .client
        .resources
        .get("ir")
        .map(|v| {
            v.iter()
                .filter(|r| !crate::model_ext::in_resource_category(r, "reverb"))
                .collect()
        })
        .unwrap_or_default();
    ir_list.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name));

    let share_a = if !has_a {
        tr("common.empty").to_string()
    } else if !has_b {
        tr("common.alone").to_string()
    } else if lr_split {
        tr("common.left").to_string()
    } else {
        format!("{:.0}%", (1.0 - blend.clamp(0.0, 1.0)) * 100.0)
    };
    let share_b = if !has_b {
        tr("common.empty").to_string()
    } else if !has_a {
        tr("common.alone").to_string()
    } else if lr_split {
        tr("common.right").to_string()
    } else {
        format!("{:.0}%", blend.clamp(0.0, 1.0) * 100.0)
    };

    let build_slot_card = |idx: i32,
                           label: &str,
                           share: String,
                           res_id: String,
                           file_path: String,
                           inverted: bool,
                           inv_key: &'static str,
                           lvl_key: &'static str,
                           pan_key: &'static str,
                           rad_key: &'static str,
                           prox_key: &'static str| {
        let has_slot = !res_id.is_empty() || !file_path.is_empty();
        let nid_inv = node.id.clone();
        let cur_pos = ir_list.iter().position(|r| r.id == res_id);
        let prev_ir = if !ir_list.is_empty() {
            let i = cur_pos
                .map(|p| if p == 0 { ir_list.len() - 1 } else { p - 1 })
                .unwrap_or(0);
            Some(ir_list[i].id.clone())
        } else {
            None
        };
        let next_ir = if !ir_list.is_empty() {
            let i = cur_pos.map(|p| (p + 1) % ir_list.len()).unwrap_or(0);
            Some(ir_list[i].id.clone())
        } else {
            None
        };
        let cab_px = s
            .client
            .find_library_resource("ir", &res_id)
            .and_then(|lr| {
                let u = lr.image_url.trim();

                if u.is_empty() {
                    None
                } else if u.starts_with("http://") || u.starts_with("https://") {
                    s.assets.remote_image(u, 256.0)
                } else {
                    s.assets.image(u)
                }
            })
            .or_else(|| s.assets.image("images/equipment/cabs/cab-01.png"));

        let mut card = col()
            .grow(1.0)
            .min_w(0.0)
            .padding(12.0)
            .gap(10.0)
            .radius(10.0)
            .fill(theme.surface())
            .border(
                1.0,
                if has_slot {
                    set_alpha(theme.accent(), 0.4)
                } else {
                    theme.border()
                },
            );
        card = apply_control_box(card, &theme.skin.group, Some(10.0));

        let head = row()
            .w_full()
            .center_y()
            .gap(6.0)
            .child(
                el().w(3.0)
                    .h(14.0)
                    .radius(1.5)
                    .fill(if idx == 0 { theme.info_col() } else { theme.accent() }),
            )
            .child(
                text(label)
                    .font(theme.ui_font(11.0, 800.0).tracking(0.8))
                    .color(if idx == 0 { theme.info_col() } else { theme.accent() }),
            )
            .child(spacer())
            .child(
                text(share.to_uppercase())
                    .font(theme.ui_font(9.5, 700.0).tracking(0.5))
                    .color(theme.text_muted()),
            )
            .child(
                skinned_button(
                    &format!("ir/inv/{}/{idx}", node.id),
                    theme,
                    &s.assets,
                    if inverted {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some("Ø"),
                    Some(26.0),
                    24.0,
                    12.0,
                    !has_slot,
                    move |s| {
                        s.proto
                            .set_node_param(&mut s.client, &nid_inv, inv_key, if inverted { 0.0 } else { 1.0 });
                        s.request_response_if_needed();
                    },
                )
                .help(tr("customEffects.invertSlotPolarity180Phase")),
            );

        let picker_row = crate::ui::resource_rows::build_inline_resource_slot(
            s,
            theme,
            &node.id,
            "ir",
            idx,
            "cab".to_string(),
            res_id,
            file_path,
            idx == 1,
            prev_ir,
            next_ir,
        );

        let mut knobs = row().w_full().justify_around().center_y().gap(6.0);

        if let Some(p) = info.find_param(lvl_key) {
            knobs = knobs.child(param_knob(
                s,
                &node.id,
                p,
                tr("common.level"),
                node.param(&p.key, p.default_value),
                theme,
            ));
        }

        if let Some(p) = info.find_param(pan_key) {
            let mut pan_k = param_knob(
                s,
                &node.id,
                p,
                tr("common.pan"),
                node.param(&p.key, p.default_value),
                theme,
            );

            if lr_split {
                pan_k = pan_k.opacity(0.42);
            }

            knobs = knobs.child(pan_k);
        }

        let has_mics_params = info.find_param(rad_key).is_some() || info.find_param(prox_key).is_some();

        if has_mics_params {
            knobs = knobs.child(el().w(1.0).h(44.0).fill(set_alpha(theme.text(), 0.12)));
        }

        if let Some(p) = info.find_param(rad_key) {
            let mut rad_k = param_knob(
                s,
                &node.id,
                p,
                tr("customEffects.radial"),
                node.param(&p.key, p.default_value),
                theme,
            );

            if !mics_on {
                rad_k = rad_k.opacity(0.42);
            }

            knobs = knobs.child(rad_k);
        }

        if let Some(p) = info.find_param(prox_key) {
            let mut prox_k = param_knob(
                s,
                &node.id,
                p,
                tr("customEffects.proximity"),
                node.param(&p.key, p.default_value),
                theme,
            );

            if !mics_on {
                prox_k = prox_k.opacity(0.42);
            }

            knobs = knobs.child(prox_k);
        }

        if !has_slot {
            knobs = knobs.opacity(0.45);
        }

        // Top full-width landscape cab artwork banner (ir-ab.css:69-98), faded when empty
        if let Some(px) = cab_px {
            let mut art = el()
                .w_full()
                .h(72.0)
                .radius(6.0)
                .clip_rounded(6.0)
                .fill(theme.input())
                .center()
                .child(el().w_full().h(72.0).pixels_fit(&px, SurfaceFit::Fill));

            if !has_slot {
                art = art.opacity(0.32);
            }

            card = card.child(art);
        }

        card.child(head).child(picker_row).child(knobs)
    };

    let nid_lr = node.id.clone();
    let nid_mic = node.id.clone();
    let nid_bl = node.id.clone();
    let nid_bl_typed = node.id.clone();
    let blend_dim = lr_split || !(has_a && has_b);

    let blend_val_str = if blend <= 0.005 {
        "A".to_string()
    } else if blend >= 0.995 {
        "B".to_string()
    } else {
        format!("{:.0}/{:.0}", (1.0 - blend) * 100.0, blend * 100.0)
    };
    let mut blend_knob = with_midi_learn(
        rotary_knob_editable(
            s,
            &format!("ir/blend/{}", node.id),
            theme,
            34.0,
            blend.clamp(0.0, 1.0) as f32,
            0.0,
            tr_upper("common.blend"),
            &blend_val_str,
            format!("{:.0}", blend * 100.0),
            None,
            move |s, norm| {
                let v = norm as f64;
                s.proto.set_node_param(&mut s.client, &nid_bl, "irBlend", v);
                s.request_response_if_needed();
            },
            move |s, typed| {
                // The field shows IR B's share as a percent, so "1" is 1 %.
                let v = (typed / 100.0).clamp(0.0, 1.0);
                s.proto.set_node_param(&mut s.client, &nid_bl_typed, "irBlend", v);
                s.request_response_if_needed();
            },
        ),
        crate::ui::widgets::node_param_midi_target(s, &node.id, "irBlend"),
        tr("customEffects.irBlend").to_string(),
    );

    if blend_dim {
        blend_knob = blend_knob.opacity(0.45);
    }

    let lr_row = row()
        .center_y()
        .gap(6.0)
        .child(
            text(tr("effects.lRSplit"))
                .font(theme.ui_font(9.5, 700.0))
                .color(theme.text_secondary()),
        )
        .child(toggle_switch(
            &format!("ir/lr/{}", node.id),
            theme,
            lr_split,
            false,
            move |s| {
                s.proto
                    .set_node_param(&mut s.client, &nid_lr, "lrSplit", if lr_split { 0.0 } else { 1.0 });
            },
        ));
    let lr_row = if !(has_a && has_b) {
        lr_row.opacity(0.45)
    } else {
        lr_row
    };

    let center_card = col()
        .w(128.0)
        .padding(10.0)
        .gap(7.0)
        .items_center()
        .justify_center()
        .radius(10.0)
        .fill(theme.surface())
        .border(1.0, theme.border())
        .child(blend_knob)
        .child(lr_row)
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(
                    text(tr("common.mics"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.text_secondary()),
                )
                .child(toggle_switch(
                    &format!("ir/mics/{}", node.id),
                    theme,
                    mics_on,
                    false,
                    move |s| {
                        s.proto.set_node_param(
                            &mut s.client,
                            &nid_mic,
                            "micEmulation",
                            if mics_on { 0.0 } else { 1.0 },
                        );
                    },
                )),
        )
        .child(skinned_button(
            "ir/slot-drawer",
            theme,
            &s.assets,
            if s.ir_slot_drawer_open {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            None,
            Some(tr("customEffects.irList")),
            None,
            20.0,
            9.0,
            ir_list.is_empty(),
            |s| {
                s.ir_slot_drawer_open = !s.ir_slot_drawer_open;
            },
        ));

    let ab_row = row()
        .w_full()
        .gap(10.0)
        .items_stretch()
        .child(build_slot_card(
            0,
            tr("common.irA"),
            share_a,
            ir_a.clone(),
            ir_a_path.clone(),
            inv_a,
            "slotAPolarity",
            "slotAGain",
            "slotAPan",
            "micRadialA",
            "micProximityA",
        ))
        .child(center_card)
        .child(build_slot_card(
            1,
            tr("common.irB"),
            share_b,
            ir_b.clone(),
            ir_b_path.clone(),
            inv_b,
            "slotBPolarity",
            "slotBGain",
            "slotBPan",
            "micRadialB",
            "micProximityB",
        ));

    let mut out = col().w_full().gap(12.0);

    if has_full_rig_nam_in_path(s, node) {
        out = out.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .radius(6.0)
                .fill(set_alpha(theme.warning(), 0.12))
                .border(1.0, set_alpha(theme.warning(), 0.35))
                .child(
                    text(tr("effects.signalChainAlreadyIncludesA"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.warning()),
                ),
        );
    }

    out = out.child(ab_row);

    // Quick IR Slot List Drawer (assign any library IR directly to Slot A or Slot B, with search)
    if s.ir_slot_drawer_open && !ir_list.is_empty() {
        let ir_q = s.ir_drawer_search.text.trim().to_lowercase();
        let filtered_irs: Vec<_> = ir_list
            .iter()
            .filter(|ir| {
                ir_q.is_empty()
                    || ir.name.to_lowercase().contains(&ir_q)
                    || ir.category.to_lowercase().contains(&ir_q)
                    || ir.creator.to_lowercase().contains(&ir_q)
            })
            .collect();
        let mut rows = col().w_full().max_h(180.0).scroll(rune::ScrollSpec::default()).gap(3.0);

        for ir in &filtered_irs {
            let is_a = ir.id == ir_a;
            let is_b = ir.id == ir_b;
            let nid_a = node.id.clone();
            let nid_b = node.id.clone();
            let rid_a = ir.id.clone();
            let rid_b = ir.id.clone();
            rows = rows.child(
                row()
                    .key(format!("ir-dl/{}", ir.id))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(if is_a || is_b {
                        theme.accent_tint()
                    } else {
                        theme.input()
                    })
                    .child(
                        text(ir.name.as_str())
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(skinned_button(
                        &format!("ir-dl-a/{}", ir.id),
                        theme,
                        &s.assets,
                        if is_a { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some("A"),
                        Some(24.0),
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            s.proto.set_node_resource(&mut s.client, &nid_a, "ir", &rid_a, 0);
                            s.request_response_if_needed();
                        },
                    ))
                    .child(skinned_button(
                        &format!("ir-dl-b/{}", ir.id),
                        theme,
                        &s.assets,
                        if is_b { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some("B"),
                        Some(24.0),
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            s.proto.set_node_resource(&mut s.client, &nid_b, "ir", &rid_b, 1);
                            s.request_response_if_needed();
                        },
                    )),
            );
        }

        if filtered_irs.is_empty() {
            rows = rows.child(
                el().w_full().py(14.0).center().child(
                    text(tr("customEffects.noMatchingIrs"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted()),
                ),
            );
        }

        out = out.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(tr_args(
                                "customEffects.quickIrAssign",
                                &[("count", &filtered_irs.len()), ("total", &ir_list.len())],
                            ))
                            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                            .color(theme.text_secondary()),
                        )
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(120.0)
                                .max_w(260.0)
                                .h(24.0)
                                .px(7.0)
                                .gap(5.0)
                                .center_y()
                                .radius(5.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(icon_el(&s.assets, "ui-search", 11.0, theme.text_muted()))
                                .child(
                                    text_input(&s.ir_drawer_search, theme.ui_font(10.5, 400.0))
                                        .single_line()
                                        .label(tr("customEffects.filterIrs"))
                                        .placeholder(tr("customEffects.filterIrs2"), theme.text_muted())
                                        .color(theme.text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.ir_drawer_search),
                                ),
                        )
                        .child(spacer())
                        .child(skinned_button(
                            "ir-dl/close",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(20.0),
                            20.0,
                            10.0,
                            false,
                            |s| {
                                s.ir_slot_drawer_open = false;
                            },
                        )),
                )
                .child(rows),
        );
    }

    out
}

/// Post-parameter-groups IR Cabinet section: Dual-IR Alignment (with live offset match score +
/// advisory copy) when both IRs are loaded, or Single-IR Response plot when one IR is loaded.
pub fn build_ir_cab_post_params(s: &AppState, node: &GraphNode, theme: &Theme) -> Option<El> {
    let blend = node.param("irBlend", node.param("blend", 0.0));
    let lr_split = node.param("lrSplit", node.param("stereoSplit", 0.0)) >= 0.5;
    let inv_a = node.param("slotAPolarity", node.param("invertA", 0.0)) >= 0.5;
    let inv_b = node.param("slotBPolarity", node.param("invertB", 0.0)) >= 0.5;
    let offset_ms = node.param("slotBOffset", node.param("delayMs", 0.0));
    let ir_a_ref = node.resource_at(0);
    let ir_b_ref = node.resource_at(1);
    let has_a = ir_a_ref.is_some_and(|r| !r.resource_id.is_empty() || !r.file_path.is_empty());
    let has_b = ir_b_ref.is_some_and(|r| !r.resource_id.is_empty() || !r.file_path.is_empty());

    // Dual-IR Alignment Panel (when both IR A & IR B are loaded)
    if has_a && has_b {
        let ia = &s.client.ext.ir_alignment;
        let w = s.dynamic_widths.get("ir_align").copied().unwrap_or(680.0).max(260.0);
        let h = 112.0_f32;
        let mid = h * 0.5;
        let mut sh = Shape::new().view_box(w, h);
        sh = sh.line([0.0, mid], [w, mid], 1.0, LineCap::Butt, theme.plot_grid());

        // Zoom window anchored on both IR onsets, matching WebView `irAlignmentPanel.ts::waveViewFor`.
        let sr = if ia.sample_rate > 1000.0 {
            ia.sample_rate
        } else {
            48000.0
        };
        let start_b = ia.onset_b_ms + offset_ms;
        let start_ms = ia.onset_a_ms.min(start_b) - 0.5;
        let span_ms = ((start_b - ia.onset_a_ms).abs() + 3.5).max(4.0);
        let px_per_ms = w / (span_ms as f32);

        // 1 ms vertical gridlines across the zoomed window
        let mut grid_ms = start_ms.ceil();

        while grid_ms <= start_ms + span_ms {
            let gx = (((grid_ms - start_ms) / span_ms) as f32) * w;
            sh = sh.line([gx, 0.0], [gx, h], 1.0, LineCap::Butt, theme.plot_grid());
            grid_ms += 1.0;
        }

        // Distinct WebView IR A (blue) and IR B (orange) trace colors (`irAlignmentPanel.ts`)
        let col_ir_a = crate::theme::argb(0xF248A8E0);
        let col_ir_b = crate::theme::argb(0xF2F0A040);

        // Peak-normalized per-pixel linear interpolation across the zoomed onset window
        let draw_wave = |mut shape: Shape, samples: &[f32], col: Color, shift_ms: f64, invert: bool| -> Shape {
            if samples.len() >= 2 {
                let peak = samples.iter().fold(0.0_f32, |acc, &v| acc.max(v.abs()));

                if peak <= 1e-9 {
                    return shape;
                }

                let sign = if invert { -1.0_f32 } else { 1.0_f32 };
                let scale = sign * (h * 0.44) / peak;
                let ms_per_sample = 1000.0 / sr;
                let steps = (w.round() as usize).clamp(120, 960);
                let mut p = Path::new();
                let mut pen_down = false;

                for px in 0..=steps {
                    let frac = px as f64 / steps as f64;
                    let ms = start_ms + frac * span_ms - shift_ms;
                    let pos = ms / ms_per_sample;
                    let idx = pos.floor() as isize;

                    if idx < 0 || (idx as usize) + 1 >= samples.len() {
                        pen_down = false;
                        continue;
                    }

                    let i = idx as usize;
                    let t = (pos - idx as f64) as f32;
                    let v = samples[i] + t * (samples[i + 1] - samples[i]);
                    let x = (frac as f32) * w;
                    let y = mid - v * scale;

                    if pen_down {
                        p = p.line_to([x, y]);
                    } else {
                        p = p.move_to([x, y]);
                        pen_down = true;
                    }
                }

                shape = shape.stroke_path(&p, 1.6, LineCap::Round, col);
            }

            shape
        };
        sh = draw_wave(sh, &ia.waveform_a, col_ir_a, 0.0, inv_a);
        sh = draw_wave(sh, &ia.waveform_b, col_ir_b, offset_ms, inv_b);

        let nid_auto = node.id.clone();
        let nid_zero = node.id.clone();
        let nid_n1 = node.id.clone();
        let nid_n2 = node.id.clone();
        let nid_n3 = node.id.clone();
        let nid_n4 = node.id.clone();
        let nid_drag = node.id.clone();
        let aligned_ms = ia.aligned_offset_ms;
        let target_inv_b = inv_a != ia.invert_b;
        let failed = !ia.error.is_empty();
        let dist_cm = offset_ms * 34.3;

        // Live match at current offset (matches core/ui/ts/irAlignment.ts::matchAtOffset).
        let live_match = if ia.match_by_offset.len() >= 3 {
            let max_off = ((ia.match_by_offset.len() - 1) / 2) as f64;
            let pos = (offset_ms * sr / 1000.0 + max_off).clamp(0.0, (ia.match_by_offset.len() - 1) as f64);
            let lo = pos.floor() as usize;
            let hi = (lo + 1).min(ia.match_by_offset.len() - 1);
            let frac = (pos - lo as f64) as f32;
            let raw = (ia.match_by_offset[lo] + frac * (ia.match_by_offset[hi] - ia.match_by_offset[lo])) as f64;

            if inv_a != inv_b { -raw } else { raw }
        } else {
            ia.match_score
        };
        let match_pct = (live_match * 100.0).round() as i32;
        let match_sign = if match_pct > 0 { "+" } else { "" };
        let match_suffix = if match_pct < 0 { " (cancelling)" } else { "" };
        let match_text = tr_args(
            "effects.match",
            &[
                ("match", &match_sign),
                ("match2", &match_pct),
                ("match3", &match_suffix),
            ],
        );
        let match_col = if match_pct < 0 {
            theme.error()
        } else if live_match >= 0.7 {
            theme.success()
        } else {
            theme.warning()
        };
        let offset_ms_txt = format!("{offset_ms:+.2} ms");
        let dist_text = if offset_ms.abs() < 0.005 {
            let zero_ms = format!("{offset_ms:.2} ms");
            format!("{zero_ms} · {}", tr("effects.bWhereItWasCaptured"))
        } else if dist_cm < 0.0 {
            let cm = format!("{:.1}", dist_cm.abs());
            let rel = tr_args("effects.bCm", &[("value", &cm), ("value2", &tr("effects.closer"))]);
            format!("{offset_ms_txt} · {rel}")
        } else {
            let cm = format!("{:.1}", dist_cm.abs());
            let rel = tr_args("effects.bCm", &[("value", &cm), ("value2", &tr("effects.furtherAway"))]);
            format!("{offset_ms_txt} · {rel}")
        };
        let is_lined_up = (offset_ms - aligned_ms).abs() <= 0.03 && (inv_b == target_inv_b);
        let lines_up_hint = tr_args(
            "effects.linesUpAt",
            &[
                ("alignedOffsetMs", &format!("{aligned_ms:+.2} ms")),
                ("polarity", &(if ia.invert_b { " · Ø" } else { "" })),
            ],
        );
        let advisory = if lr_split {
            Some(tr("effects.lRSplitIsOn").to_string())
        } else if blend <= 0.005 {
            Some(tr_args("effects.irBlendIsAllSo", &[("blend", &"A")]))
        } else if blend >= 0.995 {
            Some(tr_args("effects.irBlendIsAllSo", &[("blend", &"B")]))
        } else {
            None
        };

        let wave_stage = el()
            .key(format!("ira/wave/{}", node.id))
            .w_full()
            .h(h)
            .radius(6.0)
            .fill(theme.input())
            .cursor(Cursor::ResizeEw)
            .help(tr("customEffects.dragHorizontallyToSlideIr"))
            .on_layout_tx(|s: &mut AppState, r, tx| {
                let mw = r[2].max(260.0);

                if (s.dynamic_widths.get("ir_align").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                    s.dynamic_widths.insert("ir_align".to_string(), mw);
                } else {
                    tx.live_only();
                }
            })
            .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                Phase::Down => {
                    if d.clicks >= 2 {
                        s.proto.set_node_param(&mut s.client, &nid_drag, "slotBOffset", 0.0);
                        s.request_response_if_needed();
                        d.data = f32::NAN;
                    } else {
                        d.data = offset_ms as f32;
                    }
                }
                Phase::Move => {
                    if d.data.is_nan() {
                        return;
                    }

                    let fine = tx.mods().shift || d.press_mods().shift;
                    let scale = if fine { px_per_ms * 6.0 } else { px_per_ms.max(8.0) };
                    let next = ((d.data as f64) + (d.dx as f64) / (scale as f64)).clamp(-10.0, 10.0);
                    let rounded = (next * 100.0).round() / 100.0;
                    s.proto.set_node_param(&mut s.client, &nid_drag, "slotBOffset", rounded);
                    s.request_response_if_needed();
                }
                Phase::Up => {}
            })
            .child(canvas(sh).w_full().h(h));

        let legend_item = |swatch: Color, label: &str| {
            row()
                .center_y()
                .gap(4.0)
                .child(el().w(10.0).h(2.5).radius(1.5).fill(swatch))
                .child(
                    text(label)
                        .font(theme.ui_font(9.5, 600.0))
                        .color(theme.text_secondary()),
                )
        };

        let mut align_card = col()
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .radius(theme.corner(10.0))
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(10.0)
                    .child(
                        text(tr_upper("effects.alignment"))
                            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                            .color(theme.text_secondary()),
                    )
                    .child(legend_item(col_ir_a, tr("common.irA")))
                    .child(legend_item(col_ir_b, tr("common.irB")))
                    .child(spacer())
                    .child(if !failed && !ia.waveform_a.is_empty() {
                        text(lines_up_hint)
                            .font(theme.ui_font(9.5, 500.0))
                            .color(theme.text_muted())
                    } else {
                        el()
                    }),
            );

        if failed {
            align_card = align_card.child(
                text(ia.error.as_str())
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.error())
                    .wrap(),
            );
        }

        align_card = align_card.child(wave_stage);

        // Cross-Correlation Match Strip (`ia.match_by_offset`) — signed correlation across -10..+10 ms,
        // filled envelope + 2 ms centerline ticks + aligned-peak & current-offset markers (`irAlignmentPanel.ts`).
        if ia.match_by_offset.len() >= 4 {
            let mh = 34.0_f32;
            let mid_y = mh * 0.5;
            let mut msh = Shape::new().view_box(w, mh);
            msh = msh.line([0.0, mid_y], [w, mid_y], 1.0, LineCap::Butt, theme.plot_grid());

            for tick_ms in (-10..=10).step_by(2) {
                let tx = ((tick_ms as f32 + 10.0) / 20.0) * w;
                msh = msh.line(
                    [tx, mid_y - 3.0],
                    [tx, mid_y + 3.0],
                    1.0,
                    LineCap::Butt,
                    theme.plot_grid(),
                );
            }

            let n = ia.match_by_offset.len();
            let pol_sign = if inv_a != inv_b { -1.0_f32 } else { 1.0_f32 };
            let steps = (w.round() as usize).clamp(120, 480);
            let mut poly = Vec::with_capacity(steps + 3);
            let mut outline = Path::new();
            poly.push([0.0, mid_y]);

            for px in 0..=steps {
                let frac = px as f32 / steps as f32;
                let pos = frac * (n - 1) as f32;
                let lo = pos.floor() as usize;
                let hi = (lo + 1).min(n - 1);
                let t = pos - lo as f32;
                let score = ia.match_by_offset[lo] + t * (ia.match_by_offset[hi] - ia.match_by_offset[lo]);
                let s_clamped = (score * pol_sign).clamp(-1.0, 1.0);
                let x = frac * w;
                let y = mid_y - s_clamped * (mid_y - 2.0);
                poly.push([x, y]);
                outline = if px == 0 {
                    outline.move_to([x, y])
                } else {
                    outline.line_to([x, y])
                };
            }

            poly.push([w, mid_y]);
            msh = msh.fill(poly, set_alpha(col_ir_a, 0.45));
            msh = msh.stroke_path(&outline, 1.2, LineCap::Round, set_alpha(col_ir_a, 0.9));

            let aligned_t = ((aligned_ms + 10.0) / 20.0).clamp(0.0, 1.0) as f32;
            let ax = aligned_t * w;
            let mut dash_y = 0.0_f32;

            while dash_y < mh {
                msh = msh.line(
                    [ax, dash_y],
                    [ax, (dash_y + 3.0).min(mh)],
                    1.2,
                    LineCap::Butt,
                    theme.text_secondary(),
                );
                dash_y += 6.0;
            }

            let cur_t = ((offset_ms + 10.0) / 20.0).clamp(0.0, 1.0) as f32;
            let cx = cur_t * w;
            msh = msh.line([cx, 0.0], [cx, mh], 2.2, LineCap::Butt, col_ir_b);
            let nid_ms = node.id.clone();
            let strip = el()
                .key("ira/match-strip")
                .w_full()
                .h(mh)
                .radius(theme.corner(4.0))
                .fill(theme.input())
                .border(1.0, set_alpha(theme.border(), 0.7))
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| {
                    let sw = s.dynamic_widths.get("ir_align").copied().unwrap_or(520.0).max(200.0);

                    let px = match drag.phase {
                        Phase::Down => {
                            drag.data = drag.x;
                            drag.x
                        }
                        Phase::Move => drag.data + drag.dx,
                        Phase::Up => return,
                    };

                    let t = (px / sw).clamp(0.0, 1.0) as f64;
                    let ms = ((t * 20.0 - 10.0) * 100.0).round() / 100.0;
                    s.proto
                        .set_node_param(&mut s.client, &nid_ms, "slotBOffset", ms.clamp(-10.0, 10.0));
                    s.request_response_if_needed();
                })
                .child(canvas(msh).w_full().h(mh));
            align_card = align_card.child(strip);
        }

        // Controls row: Offset input, nudge buttons, Auto Align, Zero, distance & live Match %
        align_card = align_card.child(fit_row(s, "ira/nudge", || {
            row()
                .center_y()
                .gap(6.0)
                .child({
                    let off_key = format!("ira/off/{}", node.id);
                    let is_ed = s.editing_knob.as_ref().is_some_and(|e| e.key == off_key);

                    if is_ed {
                        let ed = &s.editing_knob.as_ref().unwrap().edit;
                        let nid_sub = node.id.clone();
                        let nid_blur = node.id.clone();
                        el().key(format!("{off_key}/ed"))
                            .w(68.0)
                            .h(22.0)
                            .px(5.0)
                            .center_y()
                            .radius(4.0)
                            .fill(theme.input())
                            .border(1.0, theme.accent())
                            .child(
                                text_input(ed, theme.ui_font(10.5, 700.0))
                                    .single_line()
                                    .label(tr("customEffects.slotBOffsetMs"))
                                    .color(theme.accent())
                                    .w(58.0)
                                    .autofocus()
                                    .on_edit(|s: &mut AppState| {
                                        if let Some(k) = &mut s.editing_knob {
                                            &mut k.edit
                                        } else {
                                            &mut s.knob_edit_dummy
                                        }
                                    })
                                    .on_submit(move |s: &mut AppState, _tx| {
                                        if let Some(k) = s.editing_knob.take() {
                                            if let Ok(v) =
                                                k.edit.text.trim().trim_end_matches("ms").trim().parse::<f64>()
                                                && v.is_finite()
                                            {
                                                s.proto.set_node_param(
                                                    &mut s.client,
                                                    &nid_sub,
                                                    "slotBOffset",
                                                    v.clamp(-10.0, 10.0),
                                                );
                                                s.request_response_if_needed();
                                            }
                                        }
                                    })
                                    .on_focus_lost(move |s: &mut AppState, _tx| {
                                        if let Some(k) = s.editing_knob.take() {
                                            if let Ok(v) =
                                                k.edit.text.trim().trim_end_matches("ms").trim().parse::<f64>()
                                                && v.is_finite()
                                            {
                                                s.proto.set_node_param(
                                                    &mut s.client,
                                                    &nid_blur,
                                                    "slotBOffset",
                                                    v.clamp(-10.0, 10.0),
                                                );
                                                s.request_response_if_needed();
                                            }
                                        }
                                    }),
                            )
                    } else {
                        let raw = format!("{offset_ms:.2}");
                        el().key(off_key.clone())
                            .px(7.0)
                            .py(3.0)
                            .radius(4.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .hover_border(theme.accent())
                            .cursor(Cursor::Text)
                            .help(tr("customEffects.clickToTypeDelayOffset"))
                            .on_press(move |s: &mut AppState| {
                                s.editing_knob = Some(crate::app_state::KnobValueEdit {
                                    key: off_key.clone(),
                                    edit: crate::text_field::TextEdit::new(&raw),
                                });
                            })
                            .child(
                                text(format!("{offset_ms:+.2} ms"))
                                    .font(theme.ui_font(10.5, 700.0))
                                    .color(theme.text()),
                            )
                    }
                })
                .child(skinned_button(
                    "ira/n-10",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("−0.1"),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        s.proto.set_node_param(
                            &mut s.client,
                            &nid_n1,
                            "slotBOffset",
                            (offset_ms - 0.1).clamp(-10.0, 10.0),
                        );
                        s.request_response_if_needed();
                    },
                ))
                .child(skinned_button(
                    "ira/n-01",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("−.01"),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        s.proto.set_node_param(
                            &mut s.client,
                            &nid_n2,
                            "slotBOffset",
                            (offset_ms - 0.01).clamp(-10.0, 10.0),
                        );
                        s.request_response_if_needed();
                    },
                ))
                .child(skinned_button(
                    "ira/n+01",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("+.01"),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        s.proto.set_node_param(
                            &mut s.client,
                            &nid_n3,
                            "slotBOffset",
                            (offset_ms + 0.01).clamp(-10.0, 10.0),
                        );
                        s.request_response_if_needed();
                    },
                ))
                .child(skinned_button(
                    "ira/n+10",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("+0.1"),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        s.proto.set_node_param(
                            &mut s.client,
                            &nid_n4,
                            "slotBOffset",
                            (offset_ms + 0.1).clamp(-10.0, 10.0),
                        );
                        s.request_response_if_needed();
                    },
                ))
                .child(skinned_button(
                    "ira/auto",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.autoAlign")),
                    None,
                    24.0,
                    10.0,
                    failed || ia.waveform_a.is_empty() || ia.waveform_b.is_empty(),
                    move |s| {
                        s.proto
                            .set_node_param(&mut s.client, &nid_auto, "slotBOffset", aligned_ms);
                        s.proto.set_node_param(
                            &mut s.client,
                            &nid_auto,
                            "slotBPolarity",
                            if target_inv_b { 1.0 } else { 0.0 },
                        );
                        s.request_response_if_needed();
                    },
                ))
                .child(skinned_button(
                    "ira/zero",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.zero")),
                    None,
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto.set_node_param(&mut s.client, &nid_zero, "slotBOffset", 0.0);
                        s.request_response_if_needed();
                    },
                ))
                .child(spacer())
                .child(
                    text(dist_text)
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_muted()),
                )
                .child(if failed {
                    el()
                } else {
                    text(match_text).font(theme.ui_font(10.5, 700.0)).color(match_col)
                })
                .child(if !failed && is_lined_up {
                    text(tr("effects.linedUp"))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.success())
                } else {
                    el()
                })
        }));

        // A+B Summed vs Unrelated Frequency Response comparison (`ia.summed_freqs`/`summed_db`/`unrelated_db`)
        if ia.summed_freqs.len() >= 8 && ia.summed_db.len() == ia.summed_freqs.len() {
            let rh = 64.0_f32;
            let mut rsh = Shape::new().view_box(w, rh);
            let f2x = |f: f64| -> f32 {
                let t = (f.clamp(40.0, 16000.0).ln() - 40.0_f64.ln()) / (16000.0_f64.ln() - 40.0_f64.ln());
                (t as f32) * w
            };
            let db2y = |db: f64| -> f32 {
                let t = ((18.0 - db.clamp(-30.0, 18.0)) / 48.0).clamp(0.0, 1.0);
                (t as f32) * rh
            };
            rsh = rsh.line([0.0, db2y(0.0)], [w, db2y(0.0)], 1.0, LineCap::Butt, theme.plot_grid());

            if ia.unrelated_db.len() == ia.summed_freqs.len() {
                let mut up = Path::new();

                for (i, (&f, &db)) in ia.summed_freqs.iter().zip(ia.unrelated_db.iter()).enumerate() {
                    let pt = [f2x(f), db2y(db)];

                    if i == 0 {
                        up = up.move_to(pt);
                    } else {
                        up = up.line_to(pt);
                    }
                }

                rsh = rsh.stroke_path(&up, 1.2, LineCap::Round, set_alpha(theme.text_muted(), 0.65));
            }

            let mut sp = Path::new();

            for (i, (&f, &db)) in ia.summed_freqs.iter().zip(ia.summed_db.iter()).enumerate() {
                let pt = [f2x(f), db2y(db)];

                if i == 0 {
                    sp = sp.move_to(pt);
                } else {
                    sp = sp.line_to(pt);
                }
            }

            rsh = rsh.stroke_path(&sp, 1.8, LineCap::Round, theme.accent());
            align_card = align_card.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(tr_upper("effects.aBResponse"))
                                    .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                                    .color(theme.text_muted()),
                            )
                            .child(spacer())
                            .child(
                                text(tr("customEffects.accentSummedGreyIdeal"))
                                    .font(theme.ui_font(8.0, 500.0))
                                    .color(theme.text_muted()),
                            ),
                    )
                    .child(
                        el().w_full()
                            .h(rh)
                            .radius(4.0)
                            .fill(theme.input())
                            .child(canvas(rsh).w_full().h(rh)),
                    )
                    .children(advisory.map(|msg| {
                        text(msg)
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.text_muted())
                            .wrap()
                    })),
            );
        }

        return Some(align_card);
    } else if has_a || has_b {
        // Single-IR Frequency Response curve (reads engine irAlignmentResponse first, then response_curve fallback)
        let ia = &s.client.ext.ir_alignment;
        let single_data: Option<(&[f64], &[f64])> =
            if ia.summed_freqs.len() >= 8 && ia.summed_db.len() == ia.summed_freqs.len() {
                Some((&ia.summed_freqs, &ia.summed_db))
            } else {
                s.client
                    .response_curve
                    .as_ref()
                    .filter(|rc| rc.node_id == node.id && rc.freqs_hz.len() >= 8)
                    .map(|rc| (rc.freqs_hz.as_slice(), rc.mags_db.as_slice()))
            };

        if let Some((freqs, mags)) = single_data {
            let w = s.dynamic_widths.get("ir_align").copied().unwrap_or(680.0).max(260.0);
            let rh = 76.0_f32;
            let mut rsh = Shape::new().view_box(w, rh);
            let f2x = |f: f64| -> f32 {
                let t = (f.clamp(40.0, 16000.0).ln() - 40.0_f64.ln()) / (16000.0_f64.ln() - 40.0_f64.ln());
                (t as f32) * w
            };
            let db2y = |db: f64| -> f32 {
                let t = ((18.0 - db.clamp(-30.0, 18.0)) / 48.0).clamp(0.0, 1.0);
                (t as f32) * rh
            };

            for db in [-18.0, -6.0, 0.0, 6.0] {
                let y = db2y(db);
                rsh = rsh.line(
                    [0.0, y],
                    [w, y],
                    1.0,
                    LineCap::Butt,
                    if db == 0.0 {
                        set_alpha(theme.text_muted(), 0.35)
                    } else {
                        theme.plot_grid()
                    },
                );
            }

            let mut sp = Path::new();
            let mut first = true;

            for (&f, &db) in freqs.iter().zip(mags.iter()) {
                if !(40.0..=16000.0).contains(&f) {
                    continue;
                }

                let pt = [f2x(f), db2y(db)];

                if first {
                    sp = sp.move_to(pt);
                    first = false;
                } else {
                    sp = sp.line_to(pt);
                }
            }

            let curve_col = if has_a { theme.info_col() } else { theme.accent() };
            rsh = rsh.stroke_path(&sp, 1.8, LineCap::Round, curve_col);
            return Some(
                col()
                    .w_full()
                    .padding(12.0)
                    .gap(6.0)
                    .radius(10.0)
                    .fill(theme.surface())
                    .border(1.0, theme.border())
                    .on_layout_tx(|s: &mut AppState, r, tx| {
                        let mw = r[2].max(260.0);

                        if (s.dynamic_widths.get("ir_align").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                            s.dynamic_widths.insert("ir_align".to_string(), mw);
                        } else {
                            tx.live_only();
                        }
                    })
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(tr_upper("effects.irResponse2"))
                                    .font(theme.ui_font(9.0, 700.0).tracking(0.7))
                                    .color(theme.text_secondary()),
                            )
                            .child(spacer())
                            .child(
                                text(tr("customEffects.loadASecondIrFor"))
                                    .font(theme.ui_font(9.5, 400.0))
                                    .color(theme.text_muted()),
                            ),
                    )
                    .child(
                        el().w_full()
                            .h(rh)
                            .radius(6.0)
                            .fill(theme.input())
                            .child(canvas(rsh).w_full().h(rh)),
                    ),
            );
        }
    }

    None
}

fn has_full_rig_nam_in_path(s: &AppState, cab_node: &GraphNode) -> bool {
    let Some(preset) = &s.client.active_preset else {
        return false;
    };
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    visited.insert(cab_node.id.as_str());
    queue.push_back(cab_node.id.as_str());

    while let Some(cur) = queue.pop_front() {
        for edge in &preset.graph.edges {
            let next = if edge.from == cur {
                Some(edge.to.as_str())
            } else if edge.to == cur {
                Some(edge.from.as_str())
            } else {
                None
            };

            if let Some(nid) = next {
                if visited.insert(nid) {
                    if let Some(cand) = preset.graph.find_node(nid) {
                        let is_nam = cand.node_type.eq_ignore_ascii_case(GUID_NAM_AMP)
                            || cand.node_type.eq_ignore_ascii_case(GUID_NAM_PEDAL)
                            || cand.node_type.eq_ignore_ascii_case(GUID_AMP_NAM_BLEND);

                        if is_nam {
                            if let Some(res) = cand.resource_at(0) {
                                if let Some(lr) = s.client.find_library_resource(&res.resource_type, &res.resource_id) {
                                    let cat_lc = lr.category.to_lowercase();
                                    let gear_lc = lr.gear.to_lowercase();

                                    if cat_lc.contains("full") || gear_lc.contains("full") || cat_lc == "full-rig" {
                                        return true;
                                    }
                                }
                            }
                        }
                    }

                    queue.push_back(nid);
                }
            }
        }
    }

    false
}

// ── 2. Graphic EQ Vertical Slider Rack (`paramsPanel/panel.ts`, `eq.ts`) ───────

const GRAPHIC_EQ_DEFAULTS: [f64; 10] = [31.0, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

fn build_graphic_eq_rack(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let band_count = info
        .find_param("bandCount")
        .map(|p| node.param("bandCount", p.default_value).round().clamp(1.0, 10.0) as usize)
        .unwrap_or(10);

    // Collect active & enabled bands (matching WebView panel.ts lines 372-386)
    let mut active_bands: Vec<(usize, EffectParamInfo, f64, f64)> = Vec::new();

    for idx in 0..band_count {
        let num = idx + 1;
        let en_key = format!("band{num}Enabled");
        let enabled = info
            .find_param(&en_key)
            .map(|p| node.param(&p.key, p.default_value) >= 0.5)
            .unwrap_or(true);

        if !enabled {
            continue;
        }

        let gain_key = format!("band{num}Gain");
        let freq_key = format!("band{num}Freq");
        let Some(gain_param) = info.find_param(&gain_key).cloned() else {
            continue;
        };
        let default_freq = GRAPHIC_EQ_DEFAULTS.get(idx).copied().unwrap_or(1000.0);
        let freq = node.param(
            &freq_key,
            info.find_param(&freq_key)
                .map(|p| p.default_value)
                .unwrap_or(default_freq),
        );
        let gain = node.param(&gain_param.key, gain_param.default_value);
        active_bands.push((num, gain_param, freq, gain));
    }

    let nid_rst = node.id.clone();
    let reset_keys: Vec<String> = (1..=band_count).map(|n| format!("band{n}Gain")).collect();

    // Unified backdrop canvas behind the sliders (matching WebView .graphic-eq-curve-canvas):
    // draws subtle grid, live spectrum, and combined EQ response curve anchored to the slider columns.
    let card_w = s.dynamic_widths.get("geq_card").copied().unwrap_or(680.0).max(260.0);
    let card_h = 228.0_f32;
    let pad_x = 16.0_f32;
    let pad_y = 24.0_f32;
    let inner_w = (card_w - pad_x * 2.0).max(40.0);
    let inner_h = (card_h - pad_y * 2.0).max(40.0);
    let zero_y = pad_y + inner_h * 0.5;
    let db_to_y = |db: f64| -> f32 {
        let t = ((18.0 - db.clamp(-18.0, 18.0)) / 36.0).clamp(0.0, 1.0) as f32;
        pad_y + t * inner_h
    };

    let mut sh = Shape::new().view_box(card_w, card_h);

    for db in [-12.0, 0.0, 12.0] {
        let y = db_to_y(db);
        let col = if db == 0.0 {
            set_alpha(theme.text_muted(), 0.28)
        } else {
            set_alpha(theme.plot_grid(), 0.6)
        };
        sh = sh.line([0.0, y], [card_w, y], 1.0, LineCap::Butt, col);
    }

    // Anchor x-positions directly to the evenly spaced band columns
    let nb = active_bands.len().max(1);
    let col_step = inner_w / (nb as f32);
    let anchors: Vec<(f64, f32)> = active_bands
        .iter()
        .enumerate()
        .map(|(i, (_, _, f, _))| (*f, pad_x + (i as f32 + 0.5) * col_step))
        .collect();
    let freq_to_anchored_x = |freq: f64| -> f32 {
        if anchors.is_empty() {
            return pad_x;
        }

        if anchors.len() == 1 || freq <= anchors[0].0 {
            return anchors[0].1;
        }

        if freq >= anchors.last().unwrap().0 {
            return anchors.last().unwrap().1;
        }

        let lf = freq.max(1.0).ln();

        for win in anchors.windows(2) {
            if freq <= win[1].0 {
                let l0 = win[0].0.max(1.0).ln();
                let l1 = win[1].0.max(1.0).ln();
                let t = ((lf - l0) / (l1 - l0).max(1e-6)).clamp(0.0, 1.0) as f32;
                return win[0].1 + t * (win[1].1 - win[0].1);
            }
        }

        anchors.last().unwrap().1
    };

    // Subtle live spectrum behind the sliders
    if s.client.spectrum_bins.len() >= 8 {
        let n = s.client.spectrum_bins.len();
        let bottom = card_h - 8.0;
        let mut spec_top = Vec::with_capacity(n);

        for (i, &db) in s.client.spectrum_bins.iter().enumerate() {
            let x = if let Some(&f) = s.client.spectrum_freqs.get(i) {
                freq_to_anchored_x(f)
            } else {
                pad_x + (i as f32 / (n - 1) as f32) * inner_w
            };
            let norm = ((db + 90.0) / 84.0).clamp(0.0, 1.0) as f32;
            spec_top.push([x, bottom - norm * (card_h - 24.0)]);
        }

        if spec_top.len() >= 2 {
            let mut poly = Vec::with_capacity(spec_top.len() + 2);
            poly.push([spec_top[0][0], bottom]);
            poly.extend_from_slice(&spec_top);
            poly.push([spec_top.last().unwrap()[0], bottom]);
            sh = sh.fill(poly, set_alpha(theme.plot_spectrum_top(), 0.22));
            sh = sh.stroke(spec_top, 1.0, set_alpha(theme.plot_spectrum_line(), 0.45));
        }
    }

    // Response curve across the anchored slider axis
    let samples = 112usize;
    let mut curve_pts: Vec<[f32; 2]> = Vec::with_capacity(samples);

    if let Some(rc) = s
        .client
        .response_curve
        .as_ref()
        .filter(|rc| rc.node_id == node.id && rc.freqs_hz.len() >= 8)
    {
        for (&f, &db) in rc.freqs_hz.iter().zip(rc.mags_db.iter()) {
            if (20.0..=20000.0).contains(&f) {
                curve_pts.push([freq_to_anchored_x(f), db_to_y(db)]);
            }
        }
    } else if !anchors.is_empty() {
        let f_lo = anchors.first().map(|a| a.0).unwrap_or(31.0).max(20.0);
        let f_hi = anchors.last().map(|a| a.0).unwrap_or(16000.0).min(20000.0);

        for i in 0..samples {
            let t = i as f64 / (samples - 1) as f64;
            let f = (f_lo.ln() + t * (f_hi.ln() - f_lo.ln())).exp();
            let mut db = 0.0;

            for (_, _, fc, g) in &active_bands {
                if g.abs() < 0.01 {
                    continue;
                }

                let oct = (f / fc.max(10.0)).log2();
                db += g / (1.0 + (2.0 * oct / 0.72).powi(2));
            }

            curve_pts.push([freq_to_anchored_x(f), db_to_y(db)]);
        }
    }

    if curve_pts.len() >= 2 {
        let mut fill_poly = Vec::with_capacity(curve_pts.len() + 2);
        fill_poly.push([curve_pts[0][0], zero_y]);
        fill_poly.extend_from_slice(&curve_pts);
        fill_poly.push([curve_pts.last().unwrap()[0], zero_y]);
        sh = sh.fill(fill_poly, set_alpha(theme.plot_curve(), 0.14));
        sh = sh.stroke(curve_pts, 1.8, set_alpha(theme.plot_curve(), 0.65));
    }

    let mut sliders = row().w_full().gap(6.0);

    for (num, p, freq, val) in active_bands {
        let norm = norm_from_value(&p, val) as f32;
        let track_h = 132.0_f32;
        let fill_y = (1.0 - norm) * track_h;
        let mid_y = track_h * 0.5;
        let nid_drag = node.id.clone();
        let nid_dbl = node.id.clone();
        let p_drag = p.clone();
        let pk_dbl = p.key.clone();
        let def_dbl = p.default_value;
        let freq_key = format!("band{num}Freq");
        let freq_param_opt = info.find_param(&freq_key).cloned();

        let freq_lbl = if freq >= 1000.0 {
            let khz = freq / 1000.0;

            if (khz - khz.round()).abs() < 0.05 {
                format!("{:.0}k", khz)
            } else {
                format!("{:.1}k", khz)
            }
        } else {
            format!("{:.0}", freq.round())
        };

        let nid_w = node.id.clone();
        let p_w = p.clone();
        let fader_key = format!("geq/fader/{}/{}", node.id, p.key);
        let fader_key_w = fader_key.clone();
        let fader = with_midi_learn(
            el().key(fader_key)
                .w(28.0)
                .h(track_h)
                .cursor(Cursor::ResizeNs)
                .help(tr_args(
                    "customEffects.hzDbDragShiftFine",
                    &[("freq", &format!("{:.0}", freq)), ("val", &format!("{:+.1}", val))],
                ))
                .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        if d.clicks >= 2 {
                            s.proto.set_node_param(&mut s.client, &nid_dbl, &pk_dbl, def_dbl);
                            s.request_response_if_needed();
                            d.data = -1.0;
                        } else {
                            d.data = norm;
                        }
                    }
                    Phase::Move => {
                        if d.data < 0.0 {
                            return;
                        }

                        let fine = tx.mods().shift || d.press_mods().shift;
                        let denom = if fine { track_h * 5.0 } else { track_h };
                        let t = (d.data - d.dy / denom).clamp(0.0, 1.0) as f64;
                        let v = value_from_norm(&p_drag, t);
                        s.proto.set_node_param(&mut s.client, &nid_drag, &p_drag.key, v);
                        s.request_response_if_needed();
                    }
                    Phase::Up => {}
                })
                .on_wheel(move |s: &mut AppState, w: rune::WheelEvent, _tx: &mut Tx| {
                    let live_norm = s
                        .client
                        .active_preset
                        .as_ref()
                        .and_then(|pr| pr.graph.find_node(&nid_w))
                        .and_then(|n| n.params.get(&p_w.key).copied())
                        .map(|v| norm_from_value(&p_w, v) as f32)
                        .unwrap_or(norm);

                    if let Some(next_t) = crate::ui::widgets::wheel_target(s, &fader_key_w, live_norm, &w) {
                        let v = value_from_norm(&p_w, next_t as f64);
                        s.proto.set_node_param(&mut s.client, &nid_w, &p_w.key, v);
                        s.request_response_if_needed();
                        true
                    } else {
                        false
                    }
                })
                // Rail groove
                .child(
                    el().absolute(11.0, 0.0)
                        .w(6.0)
                        .h(track_h)
                        .radius(3.0)
                        .fill(theme.input())
                        .border(1.0, set_alpha(theme.text(), 0.14)),
                )
                // Center 0 dB tick
                .child(
                    el().absolute(4.0, mid_y - 0.5)
                        .w(20.0)
                        .h(1.0)
                        .fill(set_alpha(theme.text(), 0.25)),
                )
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
                    el().absolute(5.0, (fill_y - 6.0).clamp(0.0, track_h - 12.0))
                        .w(18.0)
                        .h(12.0)
                        .radius(3.0)
                        .fill(theme.elevated())
                        .border(1.5, theme.accent()),
                ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &p.key),
            tr_args("customEffects.graphicEqHz", &[("freq", &format!("{:.0}", freq))]),
        );

        let gain_edit_key = format!("geq/g/{}/{}", node.id, p.key);
        let gain_el = if s.editing_knob.as_ref().is_some_and(|e| e.key == gain_edit_key) {
            let ed = &s.editing_knob.as_ref().unwrap().edit;
            let nid_s = node.id.clone();
            let nid_b = node.id.clone();
            let pk_s = p.key.clone();
            let pk_b = p.key.clone();
            let (lo, hi) = (p.min_value, p.max_value);
            el().key(format!("{gain_edit_key}/ed"))
                .w(46.0)
                .h(18.0)
                .px(3.0)
                .center()
                .radius(3.0)
                .fill(theme.input())
                .border(1.0, theme.accent())
                .child(
                    text_input(ed, theme.ui_font(9.5, 700.0))
                        .single_line()
                        .label(tr("customEffects.bandGainDb"))
                        .color(theme.text())
                        .w(40.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| {
                            if let Some(k) = &mut s.editing_knob {
                                &mut k.edit
                            } else {
                                &mut s.knob_edit_dummy
                            }
                        })
                        .on_submit(move |s: &mut AppState, _tx| {
                            if let Some(k) = s.editing_knob.take() {
                                if let Ok(v) = k.edit.text.trim().trim_end_matches("dB").trim().parse::<f64>()
                                    && v.is_finite()
                                {
                                    s.proto.set_node_param(&mut s.client, &nid_s, &pk_s, v.clamp(lo, hi));
                                    s.request_response_if_needed();
                                }
                            }
                        })
                        .on_focus_lost(move |s: &mut AppState, _tx| {
                            if let Some(k) = s.editing_knob.take() {
                                if let Ok(v) = k.edit.text.trim().trim_end_matches("dB").trim().parse::<f64>()
                                    && v.is_finite()
                                {
                                    s.proto.set_node_param(&mut s.client, &nid_b, &pk_b, v.clamp(lo, hi));
                                    s.request_response_if_needed();
                                }
                            }
                        }),
                )
        } else {
            let raw_g = format!("{val:.1}");
            el().key(gain_edit_key.clone())
                .w(44.0)
                .h(16.0)
                .center()
                .radius(3.0)
                .hover_fill(set_alpha(theme.text(), 0.08))
                .cursor(Cursor::Text)
                .help(tr("customEffects.clickToTypeGainDb"))
                .on_press(move |s: &mut AppState| {
                    s.editing_knob = Some(crate::app_state::KnobValueEdit {
                        key: gain_edit_key.clone(),
                        edit: crate::text_field::TextEdit::new(&raw_g),
                    });
                })
                .child(
                    text(format!("{val:+.1}"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.text_secondary()),
                )
        };

        let freq_el = if let Some(fp) = freq_param_opt {
            let fk = format!("geq/f/{}/{}", node.id, fp.key);

            if s.editing_knob.as_ref().is_some_and(|e| e.key == fk) {
                let ed = &s.editing_knob.as_ref().unwrap().edit;
                let nid_s = node.id.clone();
                let nid_b = node.id.clone();
                let pk_s = fp.key.clone();
                let pk_b = fp.key.clone();
                let (lo, hi) = (fp.min_value, fp.max_value);
                let parse_hz = |txt: &str| -> Option<f64> {
                    let t = txt.trim().to_lowercase();
                    let t = t.trim_end_matches("hz").trim();

                    let parsed = if let Some(k) = t.strip_suffix('k') {
                        k.trim().parse::<f64>().ok().map(|v| v * 1000.0)
                    } else {
                        t.parse::<f64>().ok()
                    };
                    parsed.filter(|v| v.is_finite())
                };
                el().key(format!("{fk}/ed"))
                    .w(48.0)
                    .h(18.0)
                    .px(3.0)
                    .center()
                    .radius(3.0)
                    .fill(theme.input())
                    .border(1.0, theme.accent())
                    .child(
                        text_input(ed, theme.ui_font(9.5, 600.0))
                            .single_line()
                            .label(tr("customEffects.bandFrequencyHz"))
                            .color(theme.text())
                            .w(42.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| {
                                if let Some(k) = &mut s.editing_knob {
                                    &mut k.edit
                                } else {
                                    &mut s.knob_edit_dummy
                                }
                            })
                            .on_submit(move |s: &mut AppState, _tx| {
                                if let Some(k) = s.editing_knob.take() {
                                    if let Some(v) = parse_hz(&k.edit.text) {
                                        s.proto.set_node_param(&mut s.client, &nid_s, &pk_s, v.clamp(lo, hi));
                                        s.request_response_if_needed();
                                    }
                                }
                            })
                            .on_focus_lost(move |s: &mut AppState, _tx| {
                                if let Some(k) = s.editing_knob.take() {
                                    if let Some(v) = parse_hz(&k.edit.text) {
                                        s.proto.set_node_param(&mut s.client, &nid_b, &pk_b, v.clamp(lo, hi));
                                        s.request_response_if_needed();
                                    }
                                }
                            }),
                    )
            } else {
                let raw_f = format!("{:.0}", freq.round());
                el().key(fk.clone())
                    .px(3.0)
                    .py(1.0)
                    .radius(3.0)
                    .hover_fill(set_alpha(theme.text(), 0.08))
                    .cursor(Cursor::Text)
                    .help(tr("customEffects.clickToTypeBandFrequency"))
                    .on_press(move |s: &mut AppState| {
                        s.editing_knob = Some(crate::app_state::KnobValueEdit {
                            key: fk.clone(),
                            edit: crate::text_field::TextEdit::new(&raw_f),
                        });
                    })
                    .child(
                        text(tr_args("common.hz", &[("value", &freq_lbl)]))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(theme.text_secondary()),
                    )
            }
        } else {
            text(tr_args("common.hz", &[("value", &freq_lbl)]))
                .font(theme.ui_font(9.5, 600.0))
                .color(theme.text_secondary())
        };

        let band_col = col()
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .gap(6.0)
            .child(gain_el)
            .child(fader)
            .child(freq_el);
        sliders = sliders.child(band_col);
    }

    let content = col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .child(row().w_full().center_y().child(spacer()).child(skinned_button(
            "geq/reset",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.reset")),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                for k in &reset_keys {
                    s.proto.set_node_param(&mut s.client, &nid_rst, k, 0.0);
                }

                s.request_response_if_needed();
            },
        )))
        .child(sliders);

    let mut card = el()
        .key(format!("geq/card/{}", node.id))
        .w_full()
        .clip_rounded(8.0)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let mw = r[2].max(260.0);

            if (s.dynamic_widths.get("geq_card").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("geq_card".to_string(), mw);
            } else {
                tx.live_only();
            }
        })
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .child(canvas(sh).w_full().h(card_h)),
        )
        .child(content);

    card = apply_control_box(card, &theme.skin.group, None);
    card
}
// ── 3. Simple Cabinet Actions (`cabResponse.ts`) ───────────────────────────────

fn build_simple_cab_actions(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let nid = node.id.clone();
    let nt = node.node_type.clone();
    let params = json!(node.params);
    let disp = s.client.node_display_name(node);
    let low_cut = node.param("lowCut", 80.0);
    let high_cut = node.param("highCut", 7500.0);
    let export_name = tr_args(
        "customEffects.hzIr",
        &[
            ("disp", &disp),
            ("lowCut", &format!("{:.0}", low_cut)),
            ("highCut", &format!("{:.0}", high_cut)),
        ],
    );

    let mut bar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(skinned_button(
            "scab/match",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.matchAnIr2")),
            None,
            26.0,
            11.0,
            false,
            move |s| {
                s.close_all_popovers();
                s.client.simple_cab_match_node_id = nid.clone();
                s.resource_picker_for_cab_match = true;
                s.resource_picker_tab = 0;
                s.resource_search = crate::text_field::TextEdit::new("");
                s.resource_picker = Some(ResourcePickerState {
                    node_id: nid.clone(),
                    resource_type: "ir".to_string(),
                    resource_index: 0,
                    search: String::new(),
                    category: "cab".to_string(),
                    original_resource_id: String::new(),
                    original_file_path: String::new(),
                });
            },
        ))
        .child(skinned_button(
            "scab/export",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.exportAsIr")),
            None,
            26.0,
            11.0,
            false,
            move |s| {
                s.proto.export_effect_as_ir(&nt, params.clone(), &export_name);
            },
        ));

    if let Some(m) = &s.client.ext.simple_cab_match {
        if m.error.is_empty() && !m.params.is_empty() {
            bar = bar.child(
                el().px(8.0).py(3.0).radius(5.0).fill(theme.accent_tint()).child(
                    text(tr_args(
                        "customEffects.matchedDbRmsError",
                        &[("rmsErrorDb", &format!("{:.1}", m.rms_error_db))],
                    ))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.accent()),
                ),
            );
        }
    }

    bar
}

// ── 4. Noise Gate & Multi-band Gate Learn (`gateLearnPanel.ts`, `gateLearn.ts`) ─

fn build_gate_learn_panel(s: &AppState, node: &GraphNode, theme: &Theme, is_multiband: bool) -> El {
    let gl = &s.client.ext.gate_learn;
    let is_this = gl.node_id == node.id;
    let listening = is_this && gl.state == "listening";
    let nid1 = node.id.clone();
    let was_bypassed = !node.enabled;

    let min_db = if is_multiband { -96.0_f64 } else { -80.0_f64 };
    let max_db = 0.0_f64;
    let span = max_db - min_db;

    let status_text = if listening {
        tr_args(
            "app.listeningMuteStrings",
            &[("progress", &format!("{:.0}", gl.progress * 100.0))],
        )
    } else if is_this && gl.state == "done" {
        if is_multiband {
            tr("customEffects.thresholdsUpdatedForAll6").to_string()
        } else {
            tr_args(
                "app.noiseFloorDbThresholdDb",
                &[
                    ("noiseFloorDb", &format!("{:.0}", gl.noise_floor_db)),
                    ("thresholdDb", &format!("{:.0}", gl.threshold_db)),
                ],
            )
        }
    } else if is_this && gl.state == "failed" {
        match gl.reason.as_str() {
            "playing" | "too_loud" => tr("app.guitarSignalDetectedMuteStrings").to_string(),
            "too_variable" => tr("customEffects.levelUnstableMuteStringsAnd").to_string(),
            "silent" | "noSignal" | "no_signal" => tr("app.noInputSignalDetected").to_string(),
            r if !r.is_empty() => tr_args("common.learnFailed", &[("other", &r)]),
            _ => tr("customEffects.learnFailedMuteStringsAnd").to_string(),
        }
    } else {
        tr("app.muteStringsAndClickLearn").to_string()
    };

    let bar_total_w = s.dynamic_widths.get("gate_learn").copied().unwrap_or(560.0).max(200.0);
    let mut card = col().w_full().padding(12.0).gap(6.0).child(
        text(if is_multiband {
            tr_upper("effects.noiseFloorByBand")
        } else {
            tr_upper("common.noiseFloor")
        })
        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
        .color(theme.text_secondary()),
    );

    if is_multiband {
        let labels = ["< 150 Hz", "150–400", "400–1k", "1k–2.5k", "2.5k–6k", "> 6 kHz"];
        let offset = node.param("offset", 0.0);
        let meter_w = (bar_total_w - 72.0).max(120.0);
        let mut rows_col = col().w_full().gap(4.0).on_layout_tx(|s: &mut AppState, r, tx| {
            let mw = r[2].max(200.0);

            if (s.dynamic_widths.get("gate_learn").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("gate_learn".to_string(), mw);
            } else {
                tx.live_only();
            }
        });

        for (i, lbl) in labels.iter().enumerate() {
            let thr = node.param(&format!("threshold{}", i + 1), -65.0) + offset;
            let thr_x = (((thr - min_db) / span).clamp(0.0, 1.0) as f32) * meter_w;
            let floor_db = if is_this {
                gl.bands_floor_db.get(i).copied()
            } else {
                None
            };
            let mut meter = el()
                .grow(1.0)
                .min_w(0.0)
                .h(14.0)
                .radius(4.0)
                .fill(set_alpha(Color::BLACK, 0.28))
                .border(1.0, theme.border())
                .clip_rounded(4.0);

            if let Some(fdb) = floor_db {
                if fdb > min_db {
                    let fw = (((fdb - min_db) / span).clamp(0.0, 1.0) as f32) * meter_w;
                    meter = meter.child(
                        el().absolute(0.0, 0.0)
                            .w(fw)
                            .h(14.0)
                            .fill(crate::theme::argb(0x5AE8A050)),
                    );
                }
            }

            meter = meter.child(
                el().absolute((thr_x - 1.0).clamp(0.0, meter_w - 2.0), 0.0)
                    .w(2.0)
                    .h(14.0)
                    .fill(theme.accent()),
            );

            if listening {
                let prog_w = (gl.progress.clamp(0.0, 1.0) as f32) * meter_w;
                meter = meter.child(el().absolute(0.0, 12.0).w(prog_w).h(2.0).fill(theme.text()));
            }

            rows_col = rows_col.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        el().w(64.0)
                            .child(text(*lbl).font(theme.ui_font(9.5, 600.0)).color(theme.text_secondary())),
                    )
                    .child(meter),
            );
        }

        card = card.child(rows_col);
    } else {
        let has_floor = is_this && gl.noise_floor_db > -119.0 && (gl.state == "done" || gl.state == "listening");
        let floor_w = if has_floor {
            (((gl.noise_floor_db - min_db) / span).clamp(0.0, 1.0) as f32) * bar_total_w
        } else {
            0.0
        };
        let thresh = node.param("threshold", -60.0);
        let hyst = node.param("hysteresis", 4.0).abs();
        let thr_x = (((thresh - min_db) / span).clamp(0.0, 1.0) as f32) * bar_total_w;
        let close_x = (((thresh - hyst - min_db) / span).clamp(0.0, 1.0) as f32) * bar_total_w;
        let live_w = if listening {
            (((gl.level_db - min_db) / span).clamp(0.0, 1.0) as f32) * bar_total_w
        } else {
            0.0
        };
        let prog_w = if listening {
            (gl.progress.clamp(0.0, 1.0) as f32) * bar_total_w
        } else {
            0.0
        };

        let mut meter = el()
            .w_full()
            .h(18.0)
            .radius(6.0)
            .fill(set_alpha(Color::BLACK, 0.28))
            .border(1.0, theme.border())
            .clip_rounded(6.0)
            .on_layout_tx(|s: &mut AppState, r, tx| {
                let mw = r[2].max(200.0);

                if (s.dynamic_widths.get("gate_learn").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                    s.dynamic_widths.insert("gate_learn".to_string(), mw);
                } else {
                    tx.live_only();
                }
            });

        if has_floor && floor_w > 0.5 {
            meter = meter.child(
                el().absolute(0.0, 0.0)
                    .w(floor_w)
                    .h(18.0)
                    .fill(crate::theme::argb(0x5AE8A050)),
            );
        }

        if thr_x > close_x {
            meter = meter.child(
                el().absolute(close_x, 0.0)
                    .w((thr_x - close_x).max(1.0))
                    .h(18.0)
                    .fill(set_alpha(theme.accent(), 0.24)),
            );
        }

        meter = meter.child(
            el().absolute((thr_x - 1.0).clamp(0.0, bar_total_w - 2.0), 0.0)
                .w(2.0)
                .h(18.0)
                .fill(theme.accent()),
        );

        if listening {
            meter = meter
                .child(
                    el().absolute(0.0, 3.0)
                        .w(live_w)
                        .h(12.0)
                        .radius(2.0)
                        .fill(crate::theme::argb(0x80F0F0F8)),
                )
                .child(el().absolute(0.0, 16.0).w(prog_w).h(2.0).fill(theme.text()));
        }

        card = card.child(meter);
    }

    // Min/max dB scale + action row (Learn button on left, status text on right — matches gateLearn.ts)
    card = card
        .child(
            row()
                .w_full()
                .pl(if is_multiband { 72.0 } else { 0.0 })
                .child(
                    text(if is_multiband { "−96 dB" } else { "−80 dB" })
                        .font(theme.ui_font(9.0, 500.0))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(text("0 dB").font(theme.ui_font(9.0, 500.0)).color(theme.text_muted())),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .pt(2.0)
                .child(skinned_button(
                    &format!("gl/btn/{}", node.id),
                    theme,
                    &s.assets,
                    if listening {
                        ButtonLook::Unsaved
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(if listening {
                        tr("common.cancel")
                    } else {
                        tr("common.learn")
                    }),
                    None,
                    24.0,
                    10.5,
                    false,
                    move |s| {
                        if !listening && was_bypassed {
                            s.proto.set_node_bypassed(&mut s.client, &nid1, false);
                        }

                        s.gate_learn_preset_id = s
                            .client
                            .active_preset
                            .as_ref()
                            .map(|p| p.id.clone())
                            .unwrap_or_default();
                        s.proto
                            .gate_learn(if listening { "cancel" } else { "start" }, "preset", &nid1);
                    },
                ))
                .child(
                    text(status_text)
                        .font(theme.ui_font(10.5, 500.0))
                        .color(if is_this && gl.state == "failed" {
                            theme.warning()
                        } else {
                            theme.text_muted()
                        })
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );

    apply_control_box(card, &theme.skin.card, None)
}

// ── 5. Multi-band Compressor / Distortion 4-Band Crossover Plot ────────────────

fn build_multiband_plot(s: &AppState, node: &GraphNode, theme: &Theme, is_dist: bool) -> El {
    let w = s
        .dynamic_widths
        .get("multiband_plot")
        .copied()
        .unwrap_or(680.0)
        .max(280.0);
    let h = 156.0_f32;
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
    let band_names = [
        tr("common.low"),
        tr("common.lowMid2"),
        tr("common.highMid2"),
        tr("common.high"),
    ];
    let bounds = [0.0, f2x(x1_hz), f2x(x2_hz), f2x(x3_hz), w];
    let any_solo = (1..=4).any(|n| node.param(&format!("solo{n}"), 0.0) >= 0.5);

    for i in 0..4 {
        let bx0 = bounds[i];
        let bx1 = bounds[i + 1];
        let enabled = node.param(&format!("enable{}", i + 1), 1.0) >= 0.5;
        let solo = node.param(&format!("solo{}", i + 1), 0.0) >= 0.5;
        let active_band = enabled && (!any_solo || solo);
        let alpha_mul = if active_band { 1.0_f32 } else { 0.25_f32 };

        // Subtle band tint strip at top
        sh = sh.line(
            [bx0 + 2.0, 6.0],
            [bx1 - 2.0, 6.0],
            4.0,
            LineCap::Round,
            set_alpha(band_cols[i], 0.72 * alpha_mul),
        );

        // Live gain-reduction / saturation activity drop bar (engine reports positive gr_db)
        // Telemetry may not have arrived yet, or may carry fewer than four bands.
        let gr_db = s.client.ext.multiband_bands.get(i).map_or(0.0, |b| b.gr_db);
        let activity_db = gr_db.abs();

        if active_band && activity_db > 0.2 {
            let gr_h = (activity_db.clamp(0.0, 24.0) / 24.0) as f32 * (h * 0.62);
            let mid_x = (bx0 + bx1) * 0.5;
            sh = sh.line(
                [mid_x, 10.0],
                [mid_x, 10.0 + gr_h],
                ((bx1 - bx0) - 8.0).max(4.0),
                LineCap::Butt,
                set_alpha(band_cols[i], 0.28),
            );
        }

        // Threshold (Comp: -60..0 dB) or Drive (Dist: 0..36 dB or 0..1) guide line
        let key = if is_dist {
            format!("drive{}", i + 1)
        } else {
            format!("threshold{}", i + 1)
        };
        let val = node.param(&key, if is_dist { 12.0 } else { -24.0 });
        let ny = if is_dist {
            let norm_drv = (val / 36.0).clamp(0.0, 1.0);
            h * (1.0 - (norm_drv as f32) * 0.78 - 0.1)
        } else {
            h * (((-val).clamp(0.0, 60.0) / 60.0) as f32 * 0.78 + 0.1)
        };
        sh = sh.line(
            [bx0 + 4.0, ny],
            [bx1 - 4.0, ny],
            2.0,
            LineCap::Round,
            set_alpha(band_cols[i], alpha_mul),
        );
    }

    // Live input spectrum (log-frequency aligned when spectrum_freqs is populated)
    let spec_x = |i: usize, len: usize| -> f32 {
        if let Some(&f) = s.client.spectrum_freqs.get(i) {
            f2x(f)
        } else {
            (i as f32 / (len.saturating_sub(1).max(1)) as f32) * w
        }
    };

    if s.client.spectrum_bins.len() >= 2 {
        let mut p = Path::new();
        let len = s.client.spectrum_bins.len();

        for (i, &db) in s.client.spectrum_bins.iter().enumerate() {
            let x = spec_x(i, len);
            let y = h * (1.0 - ((db + 90.0) / 90.0).clamp(0.0, 1.0) as f32);

            if i == 0 {
                p = p.move_to([x, y]);
            } else {
                p = p.line_to([x, y]);
            }
        }

        sh = sh.stroke_path(&p, 1.4, LineCap::Round, theme.plot_spectrum_line());
    }

    if s.client.output_spectrum_bins.len() >= 2 {
        let mut p = Path::new();
        let len = s.client.output_spectrum_bins.len();

        for (i, &db) in s.client.output_spectrum_bins.iter().enumerate() {
            let x = spec_x(i, len);
            let y = h * (1.0 - ((db + 90.0) / 90.0).clamp(0.0, 1.0) as f32);

            if i == 0 {
                p = p.move_to([x, y]);
            } else {
                p = p.line_to([x, y]);
            }
        }

        sh = sh.stroke_path(&p, 1.4, LineCap::Round, set_alpha(theme.accent(), 0.85));
    }

    let mut stage = el()
        .w_full()
        .h(h)
        .radius(6.0)
        .fill(theme.input())
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let mw = r[2].max(280.0);

            if (s.dynamic_widths.get("multiband_plot").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("multiband_plot".to_string(), mw);
            } else {
                tx.live_only();
            }
        })
        .child(canvas(sh).w_full().h(h));

    // Band overlays (name + Solo/Off badge + live GR/drive readout)
    for i in 0..4 {
        let bx0 = bounds[i];
        let bx1 = bounds[i + 1];
        let bw = (bx1 - bx0).max(24.0);
        let gr_db = s.client.ext.multiband_bands.get(i).map_or(0.0, |b| b.gr_db);
        let enabled = node.param(&format!("enable{}", i + 1), 1.0) >= 0.5;
        let solo = node.param(&format!("solo{}", i + 1), 0.0) >= 0.5;
        let gr_str = if gr_db.abs() > 0.2 {
            if is_dist {
                format!("+{:.1} dB", gr_db.abs())
            } else {
                format!("-{:.1} dB", gr_db.abs())
            }
        } else {
            String::new()
        };
        let mut badge = row()
            .absolute(bx0 + 6.0, 12.0)
            .max_w((bw - 12.0).max(20.0))
            .gap(4.0)
            .center_y()
            .child(
                text(band_names[i])
                    .font(theme.ui_font(8.5, 700.0))
                    .color(band_cols[i])
                    .truncate(),
            );

        if solo {
            badge = badge.child(text("S").font(theme.ui_font(8.0, 800.0)).color(theme.warning()));
        } else if !enabled {
            badge = badge.child(
                text(tr("common.offCaps"))
                    .font(theme.ui_font(8.0, 700.0))
                    .color(theme.text_muted()),
            );
        } else if !gr_str.is_empty() {
            badge = badge.child(
                text(gr_str)
                    .font(theme.ui_font(8.0, 600.0))
                    .color(theme.text_secondary()),
            );
        }

        stage = stage.child(badge);
    }

    // Per-split crossover bounds & 1/3-octave minimum separation (1.26x)
    let split_specs: [(&str, f64, f64, f64); 3] = [
        ("crossover1", x1_hz, 40.0, (x2_hz / 1.26).min(1000.0).max(40.0)),
        (
            "crossover2",
            x2_hz,
            (x1_hz * 1.26).max(150.0),
            (x3_hz / 1.26).min(5000.0).max(150.0),
        ),
        ("crossover3", x3_hz, (x2_hz * 1.26).max(600.0), 12000.0),
    ];

    for (idx, (key, hz, lo_hz, hi_hz)) in split_specs.into_iter().enumerate() {
        let cx = f2x(hz);
        let nid = node.id.clone();
        stage = stage.child(
            el().key(format!("mb/xo/{}/{idx}", node.id))
                .absolute(cx - 5.0, 0.0)
                .w(10.0)
                .h(h)
                .center()
                .cursor(Cursor::ResizeEw)
                .help(tr_args(
                    "customEffects.dragCrossoverHz",
                    &[("idx", &(idx + 1)), ("value", &format!("{:.0}", hz))],
                ))
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        d.data = cx;
                    }
                    Phase::Move => {
                        let hi = hi_hz.max(lo_hz);
                        let new_hz = x2f(d.data + d.dx).clamp(lo_hz, hi).round();
                        s.proto.set_node_param(&mut s.client, &nid, key, new_hz);
                    }
                    Phase::Up => {}
                })
                .child(el().w(2.0).h(h).fill(set_alpha(theme.text(), 0.55))),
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
                .child(
                    text(if is_dist {
                        tr("customEffects.4BandDistortionCrossovers")
                    } else {
                        tr("customEffects.4BandCompressorCrossovers")
                    })
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_secondary()),
                )
                .child(spacer())
                .child(
                    text(tr_args(
                        "customEffects.hzHzHz",
                        &[
                            ("x1Hz", &format!("{:.0}", x1_hz)),
                            ("x2Hz", &format!("{:.0}", x2_hz)),
                            ("x3Hz", &format!("{:.0}", x3_hz)),
                        ],
                    ))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.text_muted()),
                ),
        )
        .child(stage);
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

// ── 6. Signal Analyzer (`paramsPanel/panel.ts`, `telemetry.ts`) ────────────────

fn spectrogram_heat_color(t: f32) -> Color {
    let v = t.clamp(0.0, 1.0);
    let (r, g, b) = if v < 0.25 {
        let u = v / 0.25;
        (0.05, 0.12 + u * 0.38, 0.35 + u * 0.55)
    } else if v < 0.5 {
        let u = (v - 0.25) / 0.25;
        (0.05 + u * 0.25, 0.50 + u * 0.42, 0.90 - u * 0.55)
    } else if v < 0.78 {
        let u = (v - 0.5) / 0.28;
        (0.30 + u * 0.68, 0.92 - u * 0.15, 0.35 - u * 0.30)
    } else {
        let u = (v - 0.78) / 0.22;
        (0.98, 0.77 - u * 0.55, 0.05 + u * 0.12)
    };
    Color::srgba_u8(
        (r * 255.0) as u8,
        (g * 255.0) as u8,
        (b * 255.0) as u8,
        ((0.18 + v * 0.82) * 255.0) as u8,
    )
}

fn build_signal_analyzer_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    // This analyzer's readings ("" from an engine that sends no id), and "—" until they come.
    let no_readings = AnalyzerState::default();
    let reading = s
        .client
        .ext
        .analyzers
        .get(&node.id)
        .or_else(|| s.client.ext.analyzers.get(""));
    let has = reading.is_some();
    let az = reading.unwrap_or(&no_readings);
    let ranges = &s.client.ext.analyzer;
    let num = |v: String| if has { v } else { "—".to_string() };
    let l = &s.dsp_perf().node_loudness;
    let mom_str = if az.loudness_valid && az.momentary_lufs > -119.0 {
        tr_args("common.lufs", &[("value", &format!("{:.1}", az.momentary_lufs))])
    } else {
        LoudnessReading::fmt_lufs(l.momentary)
    };
    let st_str = if az.loudness_valid && az.short_term_lufs > -119.0 {
        tr_args("common.lufs", &[("value", &format!("{:.1}", az.short_term_lufs))])
    } else {
        LoudnessReading::fmt_lufs(l.short_term)
    };
    let int_str = if az.loudness_valid && az.integrated_lufs > -119.0 {
        tr_args("common.lufs", &[("value", &format!("{:.1}", az.integrated_lufs))])
    } else {
        LoudnessReading::fmt_lufs(l.integrated)
    };
    let channels = az.active_channels.max(s.levels().input.channel_count).max(2);

    let tile = |lbl: &str, val: String| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .padding(8.0)
            .gap(2.0)
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(
                text(lbl)
                    .font(theme.ui_font(8.0, 700.0).tracking(0.5))
                    .color(theme.text_muted()),
            )
            .child(text(val).font(theme.ui_font(11.5, 700.0)).color(theme.text()))
    };

    let plot_w = s
        .dynamic_widths
        .get("analyzer_plot")
        .copied()
        .unwrap_or(640.0)
        .max(260.0);

    // Bark Perception bar chart honoring `ranges.bark_range` [minDb, maxDb, ..]
    let bark_min = if ranges.bark_range[1] > ranges.bark_range[0] {
        ranges.bark_range[0]
    } else {
        -90.0
    };
    let bark_max = if ranges.bark_range[1] > ranges.bark_range[0] {
        ranges.bark_range[1]
    } else {
        0.0
    };
    let bark_span = (bark_max - bark_min).max(12.0);
    let bh = 74.0_f32;
    let mut bsh = Shape::new().view_box(plot_w, bh);
    let bands = if az.bark_bands.is_empty() {
        vec![-80.0; 24]
    } else {
        az.bark_bands.clone()
    };
    let n = bands.len().max(1);
    let step = plot_w / n as f32;

    for (i, &db) in bands.iter().enumerate() {
        let norm = (((db as f64) - bark_min) / bark_span).clamp(0.03, 1.0) as f32;
        let x = i as f32 * step + step * 0.5;
        let col = mix(theme.info_col(), theme.accent(), norm);
        bsh = bsh.line(
            [x, bh],
            [x, bh * (1.0 - norm)],
            (step - 3.0).max(2.0),
            LineCap::Butt,
            col,
        );
    }

    // Live Spectrogram: Time left → right (oldest left, newest right), Frequency bottom → top
    let spec_min = if ranges.spectrogram_range[1] > ranges.spectrogram_range[0] {
        ranges.spectrogram_range[0]
    } else {
        -90.0
    };
    let spec_max = if ranges.spectrogram_range[1] > ranges.spectrogram_range[0] {
        ranges.spectrogram_range[1]
    } else {
        0.0
    };
    let spec_span = (spec_max - spec_min).max(12.0);
    let sh_h = 84.0_f32;
    let mut wsh = Shape::new().view_box(plot_w, sh_h);

    if !az.spectrogram_rows.is_empty() {
        let cols = az.spectrogram_rows.len();
        let col_w = (plot_w / cols.max(1) as f32).max(2.0);

        for (ci, frame) in az.spectrogram_rows.iter().enumerate() {
            if frame.is_empty() {
                continue;
            }

            let x = ci as f32 * col_w + col_w * 0.5;
            let bins = frame.len().min(32).max(1);
            let bin_h = sh_h / bins as f32;
            let stride = (frame.len() / bins).max(1);

            for bi in 0..bins {
                let db = frame[bi * stride] as f64;
                let norm = ((db - spec_min) / spec_span).clamp(0.0, 1.0) as f32;

                if norm > 0.06 {
                    let y_bottom = sh_h - (bi as f32 * bin_h);
                    let y_top = (y_bottom - bin_h - 0.4).max(0.0);
                    wsh = wsh.line(
                        [x, y_bottom],
                        [x, y_top],
                        col_w + 0.5,
                        LineCap::Butt,
                        spectrogram_heat_color(norm),
                    );
                }
            }
        }
    }

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(
            text(tr("customEffects.signalAnalyzerMetrics"))
                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                .color(theme.text_secondary()),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(tile(tr("customEffects.peakDbfs"), num(format!("{:.1}", az.peak_dbfs))))
                .child(tile(tr("customEffects.rmsDbfs"), num(format!("{:.1}", az.rms_dbfs))))
                .child(tile(
                    tr("customEffects.peakFs"),
                    num(format!("{:.1}%", az.peak_percent)),
                ))
                .child(tile(tr("customEffects.rmsFs"), num(format!("{:.1}%", az.rms_percent))))
                .child(tile(tr("customEffects.rmsDbu"), num(format!("{:.1}", az.rms_dbu))))
                .child(tile(tr("customEffects.rmsDbv"), num(format!("{:.1}", az.rms_dbv)))),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(tile(tr("customEffects.rmsVrms"), num(format!("{:.3} V", az.rms_volts))))
                .child(tile(tr_upper("common.momentary"), mom_str))
                .child(tile(tr_upper("common.shortTerm"), st_str))
                .child(tile(tr_upper("common.integrated"), int_str))
                .child(tile(
                    tr_upper("common.mode"),
                    num(if az.stereo {
                        tr("common.stereo").to_string()
                    } else {
                        tr("common.mono").to_string()
                    }),
                ))
                .child(tile(tr_upper("common.channels"), format!("{channels}"))),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("customEffects.spectrogramTimeFreq"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(
                    text(format!("{spec_min:.0}..{spec_max:.0} dB"))
                        .font(theme.ui_font(8.5, 500.0))
                        .color(theme.text_muted()),
                ),
        )
        .child(
            el().w_full()
                .h(sh_h)
                .radius(6.0)
                .fill(theme.input())
                .on_layout_tx(|s: &mut AppState, r, tx| {
                    let mw = r[2].max(260.0);

                    if (s.dynamic_widths.get("analyzer_plot").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                        s.dynamic_widths.insert("analyzer_plot".to_string(), mw);
                    } else {
                        tx.live_only();
                    }
                })
                .child(canvas(wsh).w_full().h(sh_h)),
        )
        .child(
            text(tr("customEffects.barkPerceptionSpectrum"))
                .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                .color(theme.text_muted()),
        )
        .child(
            el().w_full()
                .h(bh)
                .radius(6.0)
                .fill(theme.input())
                .child(canvas(bsh).w_full().h(bh)),
        );
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

// ── 7. 3D Spatializer Radar + Elevation Arc (`spatialPanner.ts`) ───────────────

fn build_spatial_3d_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let az_deg = node.param("azimuth", 0.0);
    let dist = node.param("distance", 1.5).clamp(0.2, 10.0);
    let elev_deg = node.param("elevation", 0.0).clamp(-90.0, 90.0);
    let speaker_mode = node.param("listenMode", 0.0) >= 0.5;
    let sp = &s.client.ext.spatial;

    let sz = 188.0_f32;
    let cx = sz * 0.5;
    let cy = sz * 0.5;
    let r_max = sz * 0.41;

    let dist_to_norm = |d: f64| -> f32 {
        let t = (d.clamp(0.2, 10.0).ln() - 0.2_f64.ln()) / (10.0_f64.ln() - 0.2_f64.ln());
        t.clamp(0.05, 1.0) as f32
    };
    let norm_to_dist = |n: f32| -> f64 {
        let t = n.clamp(0.05, 1.0) as f64;
        (0.2_f64.ln() + t * (10.0_f64.ln() - 0.2_f64.ln()))
            .exp()
            .clamp(0.2, 10.0)
    };

    let mut sh = Shape::new().view_box(sz, sz);

    // Speaker mode: shade rear hemisphere to indicate frontal speaker arc
    if speaker_mode {
        let mut rear = Vec::with_capacity(28);
        rear.push([cx, cy]);

        for i in 0..=24 {
            let a = (i as f32 / 24.0) * std::f32::consts::PI;
            rear.push([cx + a.cos() * r_max, cy + a.sin() * r_max]);
        }

        sh = sh.fill(rear, set_alpha(theme.text_muted(), 0.14));
    }

    for ring in [0.33_f32, 0.66, 1.0] {
        let rr = r_max * ring;
        let mut p = Path::new();

        for step in 0..=48 {
            let a = (step as f32 / 48.0) * std::f32::consts::TAU;
            let pt = [cx + a.cos() * rr, cy + a.sin() * rr];

            if step == 0 {
                p = p.move_to(pt);
            } else {
                p = p.line_to(pt);
            }
        }

        sh = sh.stroke_path(&p, 1.0, LineCap::Butt, theme.plot_grid());
    }

    sh = sh.line(
        [cx - r_max, cy],
        [cx + r_max, cy],
        1.0,
        LineCap::Butt,
        theme.plot_grid(),
    );
    sh = sh.line(
        [cx, cy - r_max],
        [cx, cy + r_max],
        1.0,
        LineCap::Butt,
        theme.plot_grid(),
    );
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
    let radar = el()
        .key(format!("sp3d/radar/{}", node.id))
        .size(sz, sz)
        .radius(sz * 0.5)
        .fill(theme.input())
        .border(1.0, theme.border())
        .cursor(Cursor::Grab)
        .help(tr("customEffects.clickOrDragToPlace"))
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            let apply_xy = |s: &mut AppState, px: f32, py: f32| {
                let dx = px - cx;
                let dy = cy - py;
                let az = dx.atan2(dy).to_degrees() as f64;
                let dist_n = ((dx * dx + dy * dy).sqrt() / r_max).clamp(0.05, 1.0);
                let dist_v = norm_to_dist(dist_n);
                s.proto
                    .set_node_param(&mut s.client, &nid, "azimuth", (az * 10.0).round() / 10.0);
                s.proto
                    .set_node_param(&mut s.client, &nid, "distance", (dist_v * 100.0).round() / 100.0);
            };

            match d.phase {
                Phase::Down => {
                    if d.clicks >= 2 {
                        s.proto.set_node_param(&mut s.client, &nid, "azimuth", 0.0);
                        s.proto.set_node_param(&mut s.client, &nid, "distance", 1.5);
                        s.spatial_drag_start = None;
                        d.data = -1.0;
                    } else {
                        // Click-to-place immediately jumps to pointer coords
                        let px = d.x.clamp(0.0, sz);
                        let py = d.y.clamp(0.0, sz);
                        s.spatial_drag_start = Some((px, py));
                        d.data = 1.0;
                        apply_xy(s, px, py);
                    }
                }
                Phase::Move => {
                    if d.data < 0.0 {
                        return;
                    }

                    let fine = tx.mods().shift || d.press_mods().shift;
                    let (start_x, start_y) = s.spatial_drag_start.unwrap_or((sx, sy));
                    let scale = if fine { 0.25 } else { 1.0 };
                    apply_xy(s, start_x + d.dx * scale, start_y + d.dy * scale);
                }
                Phase::Up => {
                    s.spatial_drag_start = None;
                }
            }
        })
        .child(canvas(sh).size(sz, sz))
        .child(
            text(tr("common.front"))
                .font(theme.ui_font(7.5, 700.0))
                .color(theme.text_muted())
                .absolute(cx - 14.0, 4.0),
        )
        .child(
            text(tr("common.behindCaps"))
                .font(theme.ui_font(7.5, 700.0))
                .color(theme.text_muted())
                .absolute(cx - 17.0, sz - 13.0),
        )
        .child(
            text("L")
                .font(theme.ui_font(8.0, 700.0))
                .color(theme.text_muted())
                .absolute(5.0, cy - 5.0),
        )
        .child(
            text("R")
                .font(theme.ui_font(8.0, 700.0))
                .color(theme.text_muted())
                .absolute(sz - 12.0, cy - 5.0),
        )
        .child(
            text("10m")
                .font(theme.ui_font(7.0, 500.0))
                .color(set_alpha(theme.text_muted(), 0.7))
                .absolute(cx + r_max * 0.72, cy - 11.0),
        );

    // Interactive side-on Elevation Arc (-90° below .. +90° overhead)
    let arc_w = 88.0_f32;
    let arc_h = sz;
    let arc_cx = 18.0_f32;
    let arc_cy = arc_h * 0.5;
    let arc_r = 62.0_f32;
    let mut esh = Shape::new().view_box(arc_w, arc_h);
    let mut ap = Path::new();

    for i in 0..=32 {
        let a = (-90.0 + (i as f32 / 32.0) * 180.0).to_radians();
        let pt = [arc_cx + a.cos() * arc_r, arc_cy - a.sin() * arc_r];

        if i == 0 {
            ap = ap.move_to(pt);
        } else {
            ap = ap.line_to(pt);
        }
    }

    esh = esh.stroke_path(&ap, 1.5, LineCap::Round, theme.plot_grid());
    esh = esh.line(
        [arc_cx, arc_cy],
        [arc_cx + arc_r, arc_cy],
        1.0,
        LineCap::Butt,
        theme.plot_grid(),
    );
    esh = fill_circle(esh, [arc_cx, arc_cy], 5.5, set_alpha(theme.text(), 0.35));
    let el_rad = (elev_deg as f32).to_radians();
    let ex = arc_cx + el_rad.cos() * arc_r;
    let ey = arc_cy - el_rad.sin() * arc_r;
    esh = esh.line(
        [arc_cx, arc_cy],
        [ex, ey],
        1.8,
        LineCap::Round,
        set_alpha(theme.accent(), 0.6),
    );
    esh = fill_circle(esh, [ex, ey], 7.0, theme.accent());
    esh = fill_circle(esh, [ex, ey], 2.5, Color::WHITE);

    let nid_elev = node.id.clone();
    let elev_arc = el()
        .key(format!("sp3d/elev-arc/{}", node.id))
        .size(arc_w, arc_h)
        .radius(8.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .cursor(Cursor::ResizeNs)
        .help(tr("customEffects.dragElevationArc90To"))
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {
                if d.clicks >= 2 {
                    s.proto.set_node_param(&mut s.client, &nid_elev, "elevation", 0.0);
                    d.data = f32::NAN;
                } else {
                    let dy = arc_cy - d.y;
                    let dx = (d.x - arc_cx).max(4.0);
                    let deg = dy.atan2(dx).to_degrees().clamp(-90.0, 90.0);
                    d.data = deg;
                    s.proto
                        .set_node_param(&mut s.client, &nid_elev, "elevation", deg.round() as f64);
                }
            }
            Phase::Move => {
                if d.data.is_nan() {
                    return;
                }

                let fine = tx.mods().shift || d.press_mods().shift;
                let deg = if fine {
                    (d.data - d.dy * 0.25).clamp(-90.0, 90.0)
                } else {
                    let dy = arc_cy - d.y;
                    let dx = (d.x - arc_cx).max(4.0);
                    dy.atan2(dx).to_degrees().clamp(-90.0, 90.0)
                };
                s.proto
                    .set_node_param(&mut s.client, &nid_elev, "elevation", deg.round() as f64);
            }
            Phase::Up => {}
        })
        .child(canvas(esh).size(arc_w, arc_h))
        .child(
            text("+90°")
                .font(theme.ui_font(7.5, 700.0))
                .color(theme.text_muted())
                .absolute(4.0, 5.0),
        )
        .child(
            text("0°")
                .font(theme.ui_font(7.5, 700.0))
                .color(theme.text_muted())
                .absolute(4.0, arc_cy - 5.0),
        )
        .child(
            text("-90°")
                .font(theme.ui_font(7.5, 700.0))
                .color(theme.text_muted())
                .absolute(4.0, arc_h - 14.0),
        );

    let mut card = row()
        .w_full()
        .padding(14.0)
        .gap(16.0)
        .center_y()
        .child(radar)
        .child(elev_arc)
        .child(
            col()
                .grow(1.0)
                .gap(8.0)
                .child(
                    text(if speaker_mode {
                        tr("customEffects.3dSpatialRadarSpeakers")
                    } else {
                        tr("customEffects.3dSpatialRadarHeadphones")
                    })
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_secondary()),
                )
                .child(
                    text(tr_args(
                        "customEffects.azimuthElevationDistanceM",
                        &[
                            ("azDeg", &format!("{:+.0}", az_deg)),
                            ("elevDeg", &format!("{:+.0}", elev_deg)),
                            ("dist", &format!("{:.2}", dist)),
                        ],
                    ))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.text()),
                )
                .child(
                    text(tr_args(
                        "customEffects.itdSIldDb",
                        &[
                            ("itdUs", &format!("{:.0}", sp.itd_us)),
                            ("ildDb", &format!("{:+.1}", sp.ild_db)),
                        ],
                    ))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_muted()),
                ),
        );
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

// ── 8. Mixer Dynamic Input Channel Strips (`mixerInput.ts`, `mixer-inputs.css`) ─

fn build_mixer_inputs_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let incoming: Vec<(usize, String)> = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            let mut list: Vec<(usize, String)> = p
                .graph
                .edges
                .iter()
                .filter(|e| e.to == node.id)
                .enumerate()
                .map(|(seq, e)| {
                    let port = if e.to_port >= 0 { e.to_port as usize } else { seq };
                    let name = p
                        .graph
                        .find_node(&e.from)
                        .map(|n| s.client.node_display_name(n))
                        .unwrap_or_else(|| tr_args("common.input3", &[("portIndex", &(port + 1))]));
                    (port, name)
                })
                .collect();
            list.sort_by_key(|(port, _)| *port);
            list.dedup_by_key(|(port, _)| *port);
            list
        })
        .unwrap_or_default();

    let mut card = col().w_full().padding(12.0).gap(10.0).child(
        col()
            .w_full()
            .gap(8.0)
            .child(
                text(tr_upper("common.inputChannels"))
                    .font(theme.ui_font(10.5, 600.0).tracking(0.5))
                    .color(theme.text_secondary()),
            )
            .child(el().w_full().h(1.0).fill(theme.border())),
    );

    if incoming.is_empty() {
        card = card.child(
            el().w_full().py(12.0).center().child(
                text(tr("common.noInputsConnectedConnectEffects"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_muted()),
            ),
        );
        return apply_control_box(card, &theme.skin.group, None);
    }

    let mut strips = col().w_full().gap(10.0);

    for (port, src_name) in incoming {
        let lvl_key = format!("level_{port}");
        let pan_key = format!("pan_{port}");
        let dly_key = format!("delay_{port}");
        let mute_key = format!("mute_{port}");
        let lvl = node.param(&lvl_key, 0.0);
        let pan = node.param(&pan_key, 0.0);
        let dly = node.param(&dly_key, 0.0);
        let muted = node.param(&mute_key, 0.0) >= 0.5;
        let pan_txt = crate::model::format_pan(pan);
        let nid1 = node.id.clone();
        let nid1_t = node.id.clone();
        let nid2 = node.id.clone();
        let nid2_t = node.id.clone();
        let nid3 = node.id.clone();
        let nid4 = node.id.clone();
        let nid4_t = node.id.clone();
        let lk = lvl_key.clone();
        let lk_t = lvl_key.clone();
        let pk = pan_key.clone();
        let pk_t = pan_key.clone();
        let dk = dly_key.clone();
        let dk_t = dly_key.clone();
        let mk = mute_key.clone();

        let lvl_knob = with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("mx/lvl/{}/{port}", node.id),
                theme,
                32.0,
                ((lvl + 60.0) / 72.0).clamp(0.0, 1.0) as f32,
                60.0 / 72.0,
                tr("common.level"),
                &format!("{lvl:.1}dB"),
                format!("{lvl:.1}"),
                None,
                move |s, norm| {
                    s.proto
                        .set_node_param(&mut s.client, &nid1, &lk, (norm as f64) * 72.0 - 60.0);
                },
                move |s, typed| {
                    s.proto
                        .set_node_param(&mut s.client, &nid1_t, &lk_t, typed.clamp(-60.0, 12.0));
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &lvl_key),
            tr_args("customEffects.mixerInLevel", &[("port", &(port + 1))]),
        );
        let pan_knob = with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("mx/pan/{}/{port}", node.id),
                theme,
                32.0,
                ((pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32,
                0.5,
                tr("common.pan"),
                &pan_txt,
                pan_txt.clone(),
                None,
                move |s, norm| {
                    s.proto
                        .set_node_param(&mut s.client, &nid2, &pk, (norm as f64) * 2.0 - 1.0);
                },
                move |s, typed| {
                    let p = if typed.abs() > 1.0 {
                        (typed / 100.0).clamp(-1.0, 1.0)
                    } else {
                        typed.clamp(-1.0, 1.0)
                    };
                    s.proto.set_node_param(&mut s.client, &nid2_t, &pk_t, p);
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &pan_key),
            tr_args("customEffects.mixerInPan", &[("port", &(port + 1))]),
        );
        let dly_knob = with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("mx/dly/{}/{port}", node.id),
                theme,
                32.0,
                (dly / 60.0).clamp(0.0, 1.0) as f32,
                0.0,
                tr("common.delay"),
                &format!("{dly:.1}ms"),
                format!("{dly:.1}"),
                None,
                move |s, norm| {
                    s.proto.set_node_param(&mut s.client, &nid4, &dk, (norm as f64) * 60.0);
                },
                move |s, typed| {
                    s.proto
                        .set_node_param(&mut s.client, &nid4_t, &dk_t, typed.clamp(0.0, 60.0));
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &dly_key),
            tr_args("customEffects.mixerInDelay", &[("port", &(port + 1))]),
        );

        let header = row()
            .w_full()
            .center_y()
            .gap(8.0)
            .pb(8.0)
            .child(
                text(src_name)
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(toggle_switch(
                &format!("mx/m/{}/{port}", node.id),
                theme,
                muted,
                false,
                move |s| {
                    s.proto
                        .set_node_param(&mut s.client, &nid3, &mk, if muted { 0.0 } else { 1.0 });
                },
            ))
            .child(
                el().w(44.0).child(
                    text(if muted { tr("common.muted") } else { tr("common.mute") })
                        .font(theme.ui_font(9.5, 500.0))
                        .color(if muted { theme.error() } else { theme.text_muted() }),
                ),
            );

        strips = strips.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(header)
                .child(el().w_full().h(1.0).fill(theme.border()))
                .child(
                    row()
                        .w_full()
                        .justify_around()
                        .gap(16.0)
                        .child(lvl_knob)
                        .child(pan_knob)
                        .child(dly_knob),
                ),
        );
    }

    card = card.child(strips);
    apply_control_box(card, &theme.skin.group, None)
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
                .or_else(|| {
                    if !r.resource_id.is_empty() {
                        Some(r.resource_id.clone())
                    } else {
                        None
                    }
                })
        })
        .unwrap_or_else(|| tr("effects.noPluginLoaded").to_string());

    let nid_open = node.id.clone();
    let nid_clr = node.id.clone();
    let nid_br = node.id.clone();
    let q = s.hosted_plugin_search.text.trim().to_lowercase();
    let favs_only = s.hosted_plugin_favs_only;
    let is_loading = s.client.ext.hosted_plugin_loading_node == node.id;
    let load_err = s.client.ext.hosted_plugin_errors.get(&node.id).cloned();
    let plugins: Vec<LibraryResource> = s
        .client
        .resources
        .get("plugin")
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| {
            let is_fav = p.favorite || s.client.ext.hosted_plugin_favorites.contains(&p.id);
            (!favs_only || is_fav)
                && (q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.category.to_lowercase().contains(&q)
                    || p.creator.to_lowercase().contains(&q))
        })
        .collect();

    let mut list = col().w_full().max_h(220.0).scroll(rune::ScrollSpec::default()).gap(3.0);

    if plugins.is_empty() {
        list = list.child(
            text(if favs_only {
                tr("customEffects.noFavouritePluginsYetStar")
            } else {
                tr("customEffects.noHostedVst3AuPlugins")
            })
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.text_muted()),
        );
    } else {
        for p in plugins {
            let active = p.id == cur_id;
            let nid = node.id.clone();
            let pid = p.id.clone();
            let pid_fav = p.id.clone();
            let pid_del = p.id.clone();
            let pname_chk = p.name.clone();
            let is_fav = p.favorite || s.client.ext.hosted_plugin_favorites.contains(&p.id);
            let fmt_badge = {
                let lower = p.file_path.to_lowercase();

                if lower.ends_with(".vst3") || p.category.eq_ignore_ascii_case("vst3") {
                    "VST3"
                } else if lower.ends_with(".component") || p.category.eq_ignore_ascii_case("au") {
                    "AU"
                } else if lower.ends_with(".clap") || p.category.eq_ignore_ascii_case("clap") {
                    "CLAP"
                } else {
                    ""
                }
            };
            let meta = if !p.creator.is_empty() && !p.category.is_empty() {
                format!("{} · {}", p.creator, p.category)
            } else if !p.category.is_empty() {
                p.category.clone()
            } else {
                p.creator.clone()
            };
            let pname_del = p.name.clone();
            let mut item_row = row()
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
                    if pname_chk.to_lowercase().contains("soundshed") {
                        s.client.set_toast(tr("customEffects.cannotHostSoundshedGuitarInside"));
                        return;
                    }

                    s.client.ext.hosted_plugin_errors.remove(&nid);
                    s.client.ext.hosted_plugin_loading_node = nid.clone();
                    s.proto.set_node_resource(&mut s.client, &nid, "plugin", &pid, 0);
                })
                .child(skinned_button(
                    &format!("hp/fav/{}", p.id),
                    theme,
                    &s.assets,
                    if is_fav { ButtonLook::Active } else { ButtonLook::Tool },
                    None,
                    Some(if is_fav { "★" } else { "☆" }),
                    Some(22.0),
                    20.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto.toggle_hosted_plugin_favorite(&mut s.client, &pid_fav);
                    },
                ))
                .child(
                    text(p.name)
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                );

            if !fmt_badge.is_empty() {
                item_row = item_row.child(
                    el().px(5.0)
                        .py(1.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.14))
                        .border(1.0, set_alpha(theme.accent(), 0.4))
                        .child(text(fmt_badge).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
                );
            }

            item_row = item_row
                .child(text(meta).font(theme.ui_font(9.5, 500.0)).color(theme.text_muted()))
                .child(skinned_button(
                    &format!("hp/del/{}", p.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(20.0),
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("tones.deleteLibraryResource"),
                            tr_args("tones.removeFromYourResourceLibrary", &[("rnameDel", &pname_del)]),
                            tr("common.delete"),
                            crate::app_state::ConfirmAction::DeleteLibraryResource(
                                "plugin".to_string(),
                                pid_del.clone(),
                            ),
                        );
                    },
                ));
            list = list.child(item_row);
        }
    }

    let mut card = col().w_full().padding(12.0).gap(10.0).child(fit_row(s, "hp/bar", || {
        row()
            .center_y()
            .gap(6.0)
            .child(
                text(tr("customEffects.hostedPlugin"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_secondary()),
            )
            .child(
                text(if is_loading {
                    tr_args("customEffects.loading", &[("curName", &cur_name)])
                } else {
                    cur_name
                })
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.accent())
                .truncate()
                .w(0.0)
                .grow(1.0)
                .min_w(90.0),
            )
            .child(skinned_button(
                "hp/browse",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-folder"),
                Some(tr("common.browse3")),
                None,
                26.0,
                10.5,
                is_loading,
                move |s| {
                    s.client.ext.hosted_plugin_errors.remove(&nid_br);
                    s.client.ext.hosted_plugin_loading_node = nid_br.clone();
                    s.proto.browse_node_resource(&nid_br, "plugin", 0);
                },
            ))
            .child(skinned_button(
                "hp/open",
                theme,
                &s.assets,
                ButtonLook::Primary,
                narrow_icon("ui-external"),
                Some(tr("customEffects.openPluginEditor")),
                None,
                26.0,
                10.5,
                cur_id.is_empty() || is_loading,
                move |s| {
                    s.proto.open_hosted_plugin_editor(&nid_open);
                },
            ))
            .child(skinned_button(
                "hp/clr",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-close"),
                None,
                Some(26.0),
                26.0,
                11.0,
                cur_id.is_empty(),
                move |s| {
                    s.client.ext.hosted_plugin_errors.remove(&nid_clr);
                    s.proto.set_node_resource(&mut s.client, &nid_clr, "plugin", "", 0);
                },
            ))
    }));

    if let Some(err_msg) = load_err {
        card = card.child(
            row()
                .w_full()
                .px(8.0)
                .py(5.0)
                .radius(5.0)
                .fill(set_alpha(theme.error(), 0.14))
                .border(1.0, set_alpha(theme.error(), 0.5))
                .child(
                    text(err_msg)
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.error())
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }

    card = card
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            rune::text_input(&s.hosted_plugin_search, theme.ui_font(11.5, 500.0))
                                .label(tr("customEffects.filterHostedPlugins"))
                                .placeholder(tr("customEffects.filterByPluginNameVendor"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.hosted_plugin_search),
                        ),
                )
                .child(skinned_button(
                    "hp/favs-only",
                    theme,
                    &s.assets,
                    if favs_only {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(&format!("★ {}", tr("common.favourites"))),
                    None,
                    28.0,
                    10.0,
                    false,
                    |s| {
                        s.hosted_plugin_favs_only = !s.hosted_plugin_favs_only;
                    },
                )),
        )
        .child(list);
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 10. NAM Blend Panel (`signalPathBlend.ts`, `BlendMix.cpp`) ─────────────────

fn build_nam_blend_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let blend_id = node.config.get("blendId").cloned().unwrap_or_default();
    let blend = s.client.ext.blends.iter().find(|b| b.id == blend_id).cloned();
    let override_mode = node.config.get("blendModeOverride").cloned().unwrap_or_default();
    let nid = node.id.clone();

    let readout = blend
        .as_ref()
        .map(|b| crate::blend_mix::blend_mix_readout(b, node))
        .unwrap_or_else(|| tr("customEffects.selectOrEditANam").to_string());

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
        .child(fit_row(s, "nb/bar", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("common.namBlend"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.accent()),
                )
                .child(
                    text(
                        blend
                            .as_ref()
                            .map(|b| b.name.as_str())
                            .unwrap_or(tr("common.unassigned")),
                    )
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.text()),
                )
                .child(
                    el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                        text(tr_args(
                            "library.modelCount",
                            &[("count", &(blend.as_ref().map(|b| b.model_mappings.len()).unwrap_or(0)))],
                        ))
                        .font(theme.ui_font(9.0, 700.0))
                        .color(theme.accent()),
                    ),
                )
                .child(spacer())
                .child(mode_btn("", tr("common.default")))
                .child(mode_btn("interpolate", tr("common.interpolate")))
                .child(mode_btn("snap", tr("common.snap")))
                .child(if s.client.ext.feature_enabled("blendTools") {
                    skinned_button(
                        "nb/edit",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-edit"),
                        Some(tr("common.editBlend")),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            let draft = blend_for_edit.clone().unwrap_or_else(|| {
                                let ts = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_millis())
                                    .unwrap_or(1);
                                BlendDefinition {
                                    id: format!("blend-{ts}"),
                                    name: tr("common.newNamBlend").to_string(),
                                    mode: "interpolate".to_string(),
                                    axis: "params".to_string(),
                                    ..Default::default()
                                }
                            });
                            crate::ui::designers::open_blend_editor(s, draft);
                        },
                    )
                } else {
                    el()
                })
        }))
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .radius(6.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    text(readout)
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.accent())
                        .truncate(),
                ),
        );

    // Dynamic mapped parameter knobs (respecting actual min/max + Snap-mode cross-knob snapping)
    if let Some(b) = &blend {
        let effective_mode = if !override_mode.is_empty() {
            override_mode.as_str()
        } else {
            b.mode.as_str()
        };
        let is_snap = effective_mode == "snap";

        // Calibration mismatch notice across blend models
        let mut cal_vals: Vec<f64> = Vec::new();

        for m in &b.model_mappings {
            if let Some(r) = s.client.find_library_resource("nam", &m.resource_id) {
                if let Some(cal) = r.input_level_dbu {
                    cal_vals.push(cal);
                }
            }
        }

        if cal_vals.len() >= 2 {
            let min_c = cal_vals.iter().copied().fold(f64::INFINITY, f64::min);
            let max_c = cal_vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);

            if (max_c - min_c).abs() > 1.5 {
                card = card.child(
                    text(tr_args(
                        "customEffects.mixedNamCalibrationLevelsTo",
                        &[("min", &format!("{:+.1}", min_c)), ("max", &format!("{:+.1}", max_c))],
                    ))
                    .font(theme.ui_font(9.5, 500.0))
                    .color(theme.warning()),
                );
            }
        }

        let mut active_params: Vec<(&str, &str, Vec<f64>)> = Vec::new();

        for spec in ui_shared::BLEND_PARAM_SPECS {
            let (pk, plbl) = (spec.id, tr_text(spec.label));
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
            let mut knobs = row().w_full().gap(14.0).flex_wrap();

            for (pk, plbl, ticks) in active_params {
                let pmin = ticks.first().copied().unwrap_or(0.0).min(0.0);
                let pmax = ticks.last().copied().unwrap_or(1.0).max(1.0);
                let span = (pmax - pmin).max(1e-4);
                let cur = node.param(pk, 0.5).clamp(pmin, pmax);
                let norm_cur = ((cur - pmin) / span).clamp(0.0, 1.0) as f32;
                let nid_k = node.id.clone();
                let nid_kt = node.id.clone();
                let pk_s = pk.to_string();
                let pk_st = pk.to_string();
                let mappings_snap = b.model_mappings.clone();
                let mappings_snap_t = b.model_mappings.clone();
                let tick_str = ticks
                    .iter()
                    .take(5)
                    .map(|t| format!("{:.1}", t * 10.0))
                    .collect::<Vec<_>>()
                    .join(" · ");

                let apply_blend_val =
                    move |s: &mut AppState, nid_ref: &str, key_ref: &str, v: f64, maps: &[BlendModelMapping]| {
                        if is_snap && !maps.is_empty() {
                            // Snap to nearest model mapping on this axis and sync all its other mapped axes
                            if let Some(best) = maps
                                .iter()
                                .filter_map(|m| m.parameters.get(key_ref).map(|&mv| (m, (mv - v).abs())))
                                .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                                .map(|(m, _)| m)
                            {
                                for (mk, &mv) in &best.parameters {
                                    s.proto.set_node_param(&mut s.client, nid_ref, mk, mv);
                                }

                                return;
                            }
                        }

                        s.proto.set_node_param(&mut s.client, nid_ref, key_ref, v);
                    };

                let apply_t = apply_blend_val;
                knobs = knobs.child(
                    col()
                        .items_center()
                        .gap(3.0)
                        .child(with_midi_learn(
                            rotary_knob_editable(
                                s,
                                &format!("nb-k/{}/{pk}", node.id),
                                theme,
                                46.0,
                                norm_cur,
                                0.5,
                                plbl,
                                &format!("{:.1}", cur * 10.0),
                                format!("{:.1}", cur * 10.0),
                                None,
                                move |s, norm| {
                                    let v = pmin + (norm as f64) * span;
                                    apply_blend_val(s, &nid_k, &pk_s, v, &mappings_snap);
                                },
                                move |s, typed| {
                                    let v = if pmax <= 1.0 {
                                        (typed / 10.0).clamp(pmin, pmax)
                                    } else {
                                        typed.clamp(pmin, pmax)
                                    };
                                    apply_t(s, &nid_kt, &pk_st, v, &mappings_snap_t);
                                },
                            ),
                            crate::ui::widgets::node_param_midi_target(s, &node.id, &pk),
                            tr_args("common.namBlend2", &[("category", &plbl)]),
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
            .unwrap_or_else(|| tr("customEffects.selectPickup").to_string());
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
                    s.enum_picker_search = crate::text_field::TextEdit::new("");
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
                        .child(
                            text(heading)
                                .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                                .color(theme.text_muted()),
                        )
                        .child(spacer())
                        .child(if !group.is_empty() {
                            el().px(5.0)
                                .py(1.0)
                                .radius(4.0)
                                .fill(theme.accent_tint())
                                .child(text(group).font(theme.ui_font(8.5, 700.0)).color(theme.accent()))
                        } else {
                            el()
                        }),
                )
                .child(
                    text(cur_lbl)
                        .font(theme.ui_font(12.5, 600.0))
                        .color(theme.text())
                        .truncate(),
                )
                .child(if !detail.is_empty() {
                    text(detail)
                        .font(theme.ui_font(9.5, 400.0))
                        .color(theme.text_muted())
                        .truncate()
                } else {
                    text(tr("customEffects.clickToBrowse250Measured"))
                        .font(theme.ui_font(9.5, 400.0))
                        .color(theme.text_muted())
                }),
        )
    };

    let (src_custom, src_card) = pick_card("source", tr("customEffects.yourPickup"));
    let (tgt_custom, tgt_card) = pick_card("target", tr("customEffects.soundLike"));

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(row().w_full().gap(10.0).child(src_card).child(tgt_card));

    // Conditional Custom Pickup Design blocks + physical model summary from engine response
    let build_design = |side: &'static str, title: &'static str| {
        let mut knobs = row().w_full().gap(10.0).flex_wrap();

        for suffix in ["Resistance", "CapacitanceTrim"] {
            let key = format!("{side}{suffix}");

            if let Some(p) = info.find_param(&key) {
                let v = node.param(&p.key, p.default_value);
                knobs = knobs.child(param_knob(s, &node.id, p, &p.name, v, theme));
            }
        }

        let mut enums = row().w_full().gap(6.0).flex_wrap();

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
                        s.enum_picker_search = crate::text_field::TextEdit::new("");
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
        let wire_m = sum.get(&format!("{side}WireLengthM")).copied();
        let res_kohm = sum.get(&format!("{side}ResistanceKohm")).copied();
        let lvl_db = sum.get(&format!("{side}LevelDb")).copied();
        let summary_line = if let (Some(pk), Some(ind), Some(q)) = (peak_hz, ind_h, q_val) {
            let mut parts = vec![
                tr_args("customEffects.hzPeak", &[("value", &format!("{:.0}", pk))]),
                format!("Q {q:.2}"),
                format!("{ind:.2} H"),
            ];

            if let Some(c) = cap_pf {
                parts.push(format!("{c:.0} pF"));
            }

            if let Some(rk) = res_kohm {
                parts.push(format!("{rk:.1} kΩ"));
            }

            if let Some(wm) = wire_m {
                parts.push(tr_args("customEffects.mWire", &[("value", &format!("{:.0}", wm))]));
            }

            if let Some(ld) = lvl_db {
                parts.push(format!("{ld:+.1} dB"));
            }

            tr_args("customEffects.predicted", &[("parts", &parts.join(" · "))])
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
                    .child(
                        text(title)
                            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                            .color(theme.accent()),
                    )
                    .child(spacer())
                    .child(if !summary_line.is_empty() {
                        text(summary_line)
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text_secondary())
                    } else {
                        el()
                    }),
            )
            .child(enums)
            .child(knobs)
    };

    if src_custom {
        card = card.child(build_design("source", tr("customEffects.customSourcePickupDesign")));
    }

    if tgt_custom {
        card = card.child(build_design("target", tr("customEffects.customTargetPickupDesign")));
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
    let nid_kt = node.id.clone();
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
        .flex_wrap()
        .child(with_midi_learn(
            rotary_knob_editable(
                s,
                &format!("ps/shift/{}", node.id),
                theme,
                54.0,
                norm,
                ((0.0 - min_st) / span).clamp(0.0, 1.0) as f32,
                tr("customEffects.semitones"),
                &if snap {
                    format!("{:+.0} st", cur_st.round())
                } else {
                    format!("{:+.2} st", cur_st)
                },
                if snap {
                    format!("{:.0}", cur_st.round())
                } else {
                    format!("{cur_st:.2}")
                },
                None,
                move |s, n| {
                    let raw = min_st + (n as f64) * span;
                    let v = if snap {
                        raw.round()
                    } else {
                        (raw * 100.0).round() / 100.0
                    };
                    s.proto
                        .set_node_param(&mut s.client, &nid_k, "semitones", v.clamp(min_st, max_st));
                },
                move |s, typed| {
                    let v = if snap {
                        typed.round()
                    } else {
                        (typed * 100.0).round() / 100.0
                    };
                    s.proto
                        .set_node_param(&mut s.client, &nid_kt, "semitones", v.clamp(min_st, max_st));
                },
            ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, "semitones"),
            tr("customEffects.pitchShiftSemitones").to_string(),
        ))
        .child(
            col()
                .gap(6.0)
                .child(
                    text(tr("customEffects.rangeQuantise"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(tr_args("customEffects.min", &[("minSt", &format!("{:+.0}", min_st))]))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text()),
                        )
                        .child(skinned_button(
                            "ps/min-",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("-"),
                            Some(22.0),
                            22.0,
                            11.0,
                            min_st <= -12.0,
                            move |s| {
                                let nv = (min_st - 1.0).clamp(-12.0, 11.0);
                                s.proto.set_node_param(&mut s.client, &nid_min_d, "minSemitones", nv);
                            },
                        ))
                        .child(skinned_button(
                            "ps/min+",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("+"),
                            Some(22.0),
                            22.0,
                            11.0,
                            min_st >= 11.0,
                            move |s| {
                                let nv = (min_st + 1.0).clamp(-12.0, 11.0);
                                s.proto.set_node_param(&mut s.client, &nid_min_u, "minSemitones", nv);

                                if max_st <= nv {
                                    s.proto.set_node_param(
                                        &mut s.client,
                                        &nid_min_u,
                                        "maxSemitones",
                                        (nv + 1.0).min(12.0),
                                    );
                                }

                                if cur_st < nv {
                                    s.proto.set_node_param(&mut s.client, &nid_min_u, "semitones", nv);
                                }
                            },
                        ))
                        .child(
                            text(tr_args("customEffects.max", &[("maxSt", &format!("{:+.0}", max_st))]))
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text())
                                .pl(8.0),
                        )
                        .child(skinned_button(
                            "ps/max-",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("-"),
                            Some(22.0),
                            22.0,
                            11.0,
                            max_st <= -11.0,
                            move |s| {
                                let nv = (max_st - 1.0).clamp(-11.0, 12.0);
                                s.proto.set_node_param(&mut s.client, &nid_max_d, "maxSemitones", nv);

                                if min_st >= nv {
                                    s.proto.set_node_param(
                                        &mut s.client,
                                        &nid_max_d,
                                        "minSemitones",
                                        (nv - 1.0).max(-12.0),
                                    );
                                }

                                if cur_st > nv {
                                    s.proto.set_node_param(&mut s.client, &nid_max_d, "semitones", nv);
                                }
                            },
                        ))
                        .child(skinned_button(
                            "ps/max+",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("+"),
                            Some(22.0),
                            22.0,
                            11.0,
                            max_st >= 12.0,
                            move |s| {
                                let nv = (max_st + 1.0).clamp(-11.0, 12.0);
                                s.proto.set_node_param(&mut s.client, &nid_max_u, "maxSemitones", nv);
                            },
                        )),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(toggle_switch(
                            &format!("ps/snap/{}", node.id),
                            theme,
                            snap,
                            false,
                            move |s| {
                                let next = !snap;
                                s.proto.set_node_param(
                                    &mut s.client,
                                    &nid_snap,
                                    "stepMode",
                                    if next { 1.0 } else { 0.0 },
                                );

                                if next {
                                    s.proto.set_node_param(
                                        &mut s.client,
                                        &nid_snap,
                                        "semitones",
                                        cur_st.round().clamp(min_st, max_st),
                                    );
                                }
                            },
                        ))
                        .child(
                            text(tr("customEffects.snapToSemitone"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.text_secondary()),
                        ),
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
                tr("customEffects.noWasmModuleLoaded").to_string()
            }
        })
        .unwrap_or_else(|| tr("customEffects.noWasmModuleLoaded").to_string());
    let desc = node.config.get("wasmGuestDescriptor").cloned().unwrap_or_default();
    let nid_br = node.id.clone();
    let nid_save = node.id.clone();
    let disp = s.client.node_display_name(node);

    let mut card = col().w_full().padding(12.0).gap(8.0).child(
        row()
            .w_full()
            .center_y()
            .gap(8.0)
            .child(
                text(tr_upper("app.customWasmEffect"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.accent()),
            )
            .child(
                text(mod_name)
                    .font(theme.ui_font(11.5, 600.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(skinned_button(
                "wasm/browse",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-folder"),
                Some(tr("customEffects.loadWasm")),
                None,
                24.0,
                10.0,
                false,
                move |s| {
                    s.proto.browse_node_resource(&nid_br, "wasm", 0);
                },
            ))
            .child(skinned_button(
                "wasm/save-lib",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-save"),
                Some(tr("customEffects.saveToLibrary")),
                None,
                24.0,
                10.0,
                wasm_ref.is_none(),
                move |s| {
                    s.wasm_designer_node_id = nid_save.clone();
                    s.wasm_designer_name = crate::text_field::TextEdit::new(&disp);
                    s.wasm_designer_open = true;
                },
            )),
    );

    if !desc.is_empty() {
        let preview: String = desc.lines().take(3).collect::<Vec<_>>().join(" · ");
        card = card.child(
            text(preview)
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_muted())
                .truncate(),
        );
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
        .child(
            el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                text(tr_upper("common.compositeEffect2"))
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.accent()),
            ),
        )
        .child(
            text(
                comp.map(|c| {
                    tr_args(
                        "customEffects.exposedParams",
                        &[("name", &c.name), ("count", &c.exposed_params.len())],
                    )
                })
                .unwrap_or_else(|| comp_id.clone()),
            )
            .font(theme.ui_font(11.5, 600.0))
            .color(theme.text())
            .truncate()
            .grow(1.0)
            .min_w(0.0),
        )
        .child(if s.client.ext.feature_enabled("compositeEffects") {
            skinned_button(
                "comp/edit-node",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-edit"),
                Some(tr("common.editComposite")),
                None,
                24.0,
                10.0,
                false,
                move |s| {
                    s.proto.open_composite_for_edit(&cid_edit);
                    s.client.set_toast(tr("customEffects.openedCompositeEffectForLive"));
                },
            )
        } else {
            el()
        });
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

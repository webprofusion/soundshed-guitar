//! An effect's standard parameter controls: which show, how they are grouped, and the panel's
//! packing of the groups into rows.

use crate::app_state::AppState;
use crate::i18n::tr;
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb};
use crate::ui::layout_controls::{Canvas, KNOB_SIZE, default_knob_art, default_toggle};
use crate::ui::widgets::{icon_el, param_knob_drawn, toggle_switch, wheel_target, with_midi_learn};
use rune::{Cursor, Drag, El, Phase, Tx, col, el, row, text};

/// The parameters shown on the Main or Advanced tab. An effect with no main ones has no tabs and
/// shows them all.
pub fn visible_params<'a>(
    s: &AppState,
    node: &GraphNode,
    info: &'a EffectTypeInfo,
    advanced: bool,
) -> Vec<&'a EffectParamInfo> {
    let is_ir_cab = node.node_type.eq_ignore_ascii_case(GUID_IR_CAB);
    let is_mixer = node.node_type.eq_ignore_ascii_case(GUID_MIXER);
    let is_pickup_match = node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PICKUP_MATCH);
    let is_pitch_shift = node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PITCH_SHIFT);
    let is_nam_blend = node
        .node_type
        .eq_ignore_ascii_case(crate::model_ext::GUID_AMP_NAM_BLEND);
    let is_splitter = is_splitter_type(&node.node_type);
    let split_branches = if is_splitter {
        s.client
            .active_preset
            .as_ref()
            .map(|p| p.graph.edges.iter().filter(|e| e.from == node.id).count().max(2))
            .unwrap_or(2)
    } else {
        2
    };
    let has_blend_def = is_nam_blend
        && node
            .config
            .get("blendId")
            .is_some_and(|bid| !bid.is_empty() && s.client.ext.blends.iter().any(|b| b.id == *bid));
    let has_main = info.parameters.iter().any(|p| !p.advanced);
    let ir_ab_excluded = |k: &str| {
        matches!(
            k,
            "slotAGain"
                | "slotAPan"
                | "micRadialA"
                | "micProximityA"
                | "slotAPolarity"
                | "slotBGain"
                | "slotBPan"
                | "micRadialB"
                | "micProximityB"
                | "slotBPolarity"
                | "irBlend"
                | "lrSplit"
                | "micEmulation"
                | "slotBOffset"
        )
    };
    let pickup_excluded = |k: &str| {
        matches!(
            k,
            "source"
                | "target"
                | "sourceDesignType"
                | "sourceResistance"
                | "sourceGauge"
                | "sourceMagnet"
                | "sourceCover"
                | "sourceWiring"
                | "sourceCapacitanceTrim"
                | "targetDesignType"
                | "targetResistance"
                | "targetGauge"
                | "targetMagnet"
                | "targetCover"
                | "targetWiring"
                | "targetCapacitanceTrim"
        )
    };
    let pitch_shift_excluded = |k: &str| matches!(k, "semitones" | "minSemitones" | "maxSemitones" | "stepMode");
    info.parameters
        .iter()
        .filter(|p| !has_main || p.advanced == advanced)
        .filter(|p| !(is_ir_cab && ir_ab_excluded(&p.key)))
        .filter(|p| !(is_pickup_match && pickup_excluded(&p.key)))
        .filter(|p| !(is_pitch_shift && pitch_shift_excluded(&p.key)))
        .filter(|p| !(has_blend_def && p.key == "blend"))
        .filter(|p| {
            !(is_splitter
                && ((p.key == "splitNote2" && split_branches < 3) || (p.key == "splitNote3" && split_branches < 4)))
        })
        .filter(|p| {
            !(is_mixer
                && (p.key.starts_with("level_")
                    || p.key.starts_with("pan_")
                    || p.key.starts_with("delay_")
                    || p.key.starts_with("mute_")))
        })
        .filter(|p| is_param_visible(p, node, Some(info)))
        .collect()
}

/// Parameters by group, in the order the effect first names each; ungrouped ones stay untitled,
/// never under a made-up "Other" (`panel.ts`).
pub fn group_params(params: Vec<&EffectParamInfo>) -> Vec<(String, Vec<&EffectParamInfo>)> {
    let mut groups: Vec<(String, Vec<&EffectParamInfo>)> = Vec::new();

    for p in params {
        let name = p.group.trim();

        match groups.iter_mut().find(|(g, _)| g == name) {
            Some((_, list)) => list.push(p),
            None => groups.push((name.to_string(), vec![p])),
        }
    }

    groups
}

/// The title a group is given, when it has one that says more than its only control does.
pub fn group_title(theme: &Theme, name: &str, params: &[&EffectParamInfo]) -> Option<El> {
    let redundant = params.len() == 1 && params[0].name.trim().eq_ignore_ascii_case(name);

    if name.is_empty() || redundant {
        return None;
    }

    let title = if theme.skin.group_title.upper {
        name.to_uppercase()
    } else {
        name.to_string()
    };
    Some(
        text(title)
            .font(theme.control_text_style(&theme.skin.group_title))
            .color(argb(theme.skin.group_title.colour)),
    )
}

/// Said where an effect has nothing to set.
pub fn no_params_note(s: &AppState, theme: &Theme) -> El {
    el().py(16.0).child(
        text(if s.effect_tab_advanced {
            tr("effects.noAdvancedParametersForThis")
        } else {
            tr("effects.noEditableParameters")
        })
        .font(theme.ui_font(12.0, 500.0))
        .color(theme.text_muted()),
    )
}

/// One parameter's label, control and value: a switch, a list, an A to B slider or a knob, drawn as
/// `canvas` draws its controls when it is inside a custom layout.
pub fn param_cell(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    p: &EffectParamInfo,
    canvas: Option<Canvas>,
    theme: &Theme,
) -> El {
    let val = node.param(&p.key, p.default_value);
    // Keep full parameter names (matching WebView panel.ts; avoids ambiguous "Gain / Freq / Q" in PEQ).
    let short_label = p.name.clone();

    let midi_target = crate::ui::widgets::node_param_midi_target(s, &node.id, &p.key);
    let midi_label = format!("{}: {}", info.name, short_label);

    if is_switch_param(p) {
        let on = val >= 0.5;
        let nid = node.id.clone();
        let pk = p.key.clone();

        let switch = match canvas {
            Some(cv) => default_toggle(s, theme, cv, &node.id, p, on),
            None => toggle_switch(
                &format!("sw/{}/{}", node.id, p.key),
                theme,
                on,
                false,
                move |s: &mut AppState| {
                    s.proto
                        .set_node_param(&mut s.client, &nid, &pk, if on { 0.0 } else { 1.0 });
                    s.request_response_if_needed();
                },
            ),
        };

        let lbl_str = if theme.skin.label.upper {
            short_label.to_uppercase()
        } else {
            short_label
        };
        let cell = col().items_center().gap(8.0);
        // In a layout the switch's label is in line with the knobs' labels beside it.
        let cell = if canvas.is_some() {
            cell
        } else {
            cell.justify_center().min_w(66.0).h(78.0)
        };
        with_midi_learn(
            cell.child(
                text(lbl_str)
                    .font(theme.control_text_style(&theme.skin.label))
                    .color(argb(theme.skin.label.colour)),
            )
            .child(switch)
            .child(
                text(format_param_value(p, val))
                    .font(theme.control_text_style(&theme.skin.value))
                    .color(argb(theme.skin.value.colour)),
            ),
            midi_target,
            midi_label,
        )
    } else if wants_picker(p) && !p.labels.is_empty() {
        let nid = node.id.clone();
        let pk = p.key.clone();
        let cur_text = format_param_value(p, val);
        let lbl_str = if theme.skin.label.upper {
            short_label.to_uppercase()
        } else {
            short_label
        };
        with_midi_learn(
            col()
                .min_w(168.0)
                .gap(6.0)
                .child(
                    text(lbl_str)
                        .font(theme.control_text_style(&theme.skin.label))
                        .color(argb(theme.skin.label.colour)),
                )
                .child(
                    row()
                        .key(format!("picker/{}/{}", node.id, p.key))
                        .w(180.0)
                        .h(30.0)
                        .px(10.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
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
                        .child(
                            text(cur_text)
                                .font(theme.ui_font(11.5, 500.0))
                                .color(theme.text())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted())),
                ),
            midi_target,
            midi_label,
        )
    } else if p.unit.eq_ignore_ascii_case("blend") {
        // Horizontal A–B blend slider (matching WebView unit === "blend" slider rendering)
        let norm = norm_from_value(p, val).clamp(0.0, 1.0) as f32;
        let track_w = 148.0_f32;
        let pct_b = (norm * 100.0).round() as i32;
        let pct_a = 100 - pct_b;
        let lbl_str = if theme.skin.label.upper {
            short_label.to_uppercase()
        } else {
            short_label
        };
        let nid_d = node.id.clone();
        let nid_w = node.id.clone();
        let p_d = (*p).clone();
        let p_w = (*p).clone();
        let thumb_x = (norm * (track_w - 14.0)).clamp(0.0, track_w - 14.0);
        with_midi_learn(
            col()
                .min_w(184.0)
                .h(78.0)
                .justify_center()
                .items_center()
                .gap(6.0)
                .child(
                    text(lbl_str)
                        .font(theme.control_text_style(&theme.skin.label))
                        .color(argb(theme.skin.label.colour)),
                )
                .child(
                    row()
                        .center_y()
                        .gap(6.0)
                        .child(text("A").font(theme.ui_font(9.5, 700.0)).color(theme.info_col()))
                        .child(
                            el().key(format!("blend-sl/{}/{}", node.id, p.key))
                                .w(track_w)
                                .h(20.0)
                                .cursor(Cursor::ResizeEw)
                                .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                                    Phase::Down => {
                                        if d.clicks >= 2 {
                                            s.proto
                                                .set_node_param(&mut s.client, &nid_d, &p_d.key, p_d.default_value);
                                            s.request_response_if_needed();
                                            d.data = f32::NAN;
                                        } else {
                                            let t = (d.x / track_w).clamp(0.0, 1.0);
                                            d.data = t;
                                            let v = value_from_norm(&p_d, t as f64);
                                            s.proto.set_node_param(&mut s.client, &nid_d, &p_d.key, v);
                                            s.request_response_if_needed();
                                        }
                                    }
                                    Phase::Move => {
                                        if d.data.is_nan() {
                                            return;
                                        }

                                        let fine = tx.mods().shift || d.press_mods().shift;
                                        let denom = if fine { track_w * 4.0 } else { track_w };
                                        let t = (d.data + d.dx / denom).clamp(0.0, 1.0);
                                        let v = value_from_norm(&p_d, t as f64);
                                        s.proto.set_node_param(&mut s.client, &nid_d, &p_d.key, v);
                                        s.request_response_if_needed();
                                    }
                                    Phase::Up => {}
                                })
                                .on_wheel(move |s: &mut AppState, w: rune::WheelEvent, _tx: &mut Tx| {
                                    let wkey = format!("blend-w/{}/{}", nid_w, p_w.key);
                                    let live_norm = s
                                        .client
                                        .active_preset
                                        .as_ref()
                                        .and_then(|p| p.graph.find_node(&nid_w))
                                        .and_then(|n| n.params.get(&p_w.key).copied())
                                        .map(|v| norm_from_value(&p_w, v) as f32)
                                        .unwrap_or(norm);

                                    if let Some(next_t) = wheel_target(s, &wkey, live_norm, &w) {
                                        let v = value_from_norm(&p_w, next_t as f64);
                                        s.proto.set_node_param(&mut s.client, &nid_w, &p_w.key, v);
                                        s.request_response_if_needed();
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .child(
                                    el().absolute(0.0, 7.0)
                                        .w(track_w)
                                        .h(6.0)
                                        .radius(3.0)
                                        .fill(theme.input())
                                        .border(1.0, theme.border()),
                                )
                                .child(
                                    el().absolute(0.0, 7.0)
                                        .w((norm * track_w).max(3.0))
                                        .h(6.0)
                                        .radius(3.0)
                                        .fill(theme.accent()),
                                )
                                .child(
                                    el().absolute(thumb_x, 3.0)
                                        .w(14.0)
                                        .h(14.0)
                                        .radius(7.0)
                                        .fill(theme.elevated())
                                        .border(1.5, theme.accent()),
                                ),
                        )
                        .child(text("B").font(theme.ui_font(9.5, 700.0)).color(theme.accent())),
                )
                .child(
                    text(if pct_b <= 0 {
                        "A".to_string()
                    } else if pct_b >= 100 {
                        "B".to_string()
                    } else {
                        format!("{pct_a}% / {pct_b}%")
                    })
                    .font(theme.control_text_style(&theme.skin.value))
                    .color(argb(theme.skin.value.colour)),
                ),
            midi_target,
            midi_label,
        )
    } else {
        let art = canvas.and_then(|cv| default_knob_art(s, theme, cv, norm_from_value(p, val) as f32));
        param_knob_drawn(s, &node.id, p, &short_label, val, KNOB_SIZE, art, theme)
    }
}

/// The effect's parameters in titled boxes, packed into rows that fit the panel.
pub fn build_parameter_groups(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    show_art: bool,
    theme: &Theme,
) -> El {
    let shown = visible_params(s, node, info, s.effect_tab_advanced);

    if shown.is_empty() {
        return no_params_note(s, theme);
    }

    let shell_inner_w = {
        let base = if s.is_wide() {
            (s.viewport[0] - 80.0).clamp(240.0, 1200.0)
        } else if s.is_portrait_stack() {
            (s.viewport[0] - 32.0).clamp(240.0, 1200.0)
        } else {
            (s.viewport[0] - 112.0).clamp(240.0, 1200.0)
        };
        (base - if show_art { 290.0 } else { 0.0 }).max(180.0)
    };

    let mut group_cards: Vec<(f32, El)> = Vec::new();

    for (gname, params) in group_params(shown) {
        let mut cell_els: Vec<(f32, El)> = Vec::with_capacity(params.len());

        for &p in &params {
            let val_len = format_param_value(p, node.param(&p.key, p.default_value)).len();
            let cell = param_cell(s, node, info, p, None, theme);

            let cell_w = if is_switch_param(p) {
                (p.name.len().max(val_len) as f32 * 6.5).clamp(76.0, 118.0)
            } else if wants_picker(p) && !p.labels.is_empty() {
                184.0
            } else if p.unit.eq_ignore_ascii_case("blend") {
                176.0
            } else {
                (p.name.len().max(val_len) as f32 * 6.5).clamp(78.0, 120.0)
            };
            cell_els.push((cell_w, cell));
        }

        let inner_row_budget = (shell_inner_w - 30.0).max(160.0);
        let mut cells_col = col().gap(10.0).items_center();
        let mut cur_cells = row().gap(12.0).items_center().justify_center();
        let mut cur_cells_w = 0.0_f32;
        let mut cur_cells_n = 0usize;
        let mut widest_row_w = 0.0_f32;

        for (cw, cell) in cell_els {
            if cur_cells_n > 0 && cur_cells_w + 12.0 + cw > inner_row_budget {
                widest_row_w = widest_row_w.max(cur_cells_w);
                cells_col = cells_col.child(cur_cells);
                cur_cells = row().gap(12.0).items_center().justify_center();
                cur_cells_w = 0.0;
                cur_cells_n = 0;
            }

            cur_cells = cur_cells.child(cell);
            cur_cells_w += if cur_cells_n > 0 { 12.0 } else { 0.0 } + cw;
            cur_cells_n += 1;
        }

        if cur_cells_n > 0 {
            widest_row_w = widest_row_w.max(cur_cells_w);
            cells_col = cells_col.child(cur_cells);
        }

        let est_w = widest_row_w + 30.0;

        let gbox = col()
            .px(14.0)
            .py(12.0)
            .gap(10.0)
            .items_center()
            .children(group_title(theme, &gname, &params))
            .child(cells_col);
        let gbox = apply_control_box(gbox, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)));
        group_cards.push((est_w, gbox));
    }

    // Pack group cards into explicit rows that stay within `shell_inner_w` (never overflowing horizontally).
    let mut rows_col = col().w_full().gap(12.0);
    let mut cur_row = row().w_full().gap(12.0).items_stretch();
    let mut cur_w = 0.0_f32;
    let mut cur_count = 0usize;

    for (est_w, card) in group_cards {
        if cur_count > 0 && cur_w + 12.0 + est_w > shell_inner_w {
            rows_col = rows_col.child(cur_row);
            cur_row = row().w_full().gap(12.0).items_stretch();
            cur_w = 0.0;
            cur_count = 0;
        }

        cur_row = cur_row.child(card);
        cur_w += if cur_count > 0 { 12.0 } else { 0.0 } + est_w;
        cur_count += 1;
    }

    if cur_count > 0 {
        rows_col = rows_col.child(cur_row);
    }

    rows_col
}

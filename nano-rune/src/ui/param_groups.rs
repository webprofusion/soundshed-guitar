//! An effect's standard parameter controls: which show, and how they are grouped.

use crate::app_state::{AppState, DropdownItem};
use crate::eq_bands::band_of_param;
use crate::i18n::tr;
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb};
use crate::ui::custom_effects::blend_knobs;
use crate::ui::enum_picker::enum_picker_trigger;
use crate::ui::eq_panel::picked_node_band;
use crate::ui::layout_controls::{Canvas, KNOB_SIZE, default_knob_art, default_toggle};
use crate::ui::pitch_range::{set_param, shown_param};
use crate::ui::widgets::{dropdown, param_knob_drawn, toggle_switch, wheel_target, with_midi_learn};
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
    // Without a parameter its models were captured at, the Blend sweep is what picks the model.
    let has_blend_knobs = !blend_knobs(s, node).is_empty();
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
            "sourceDesignType"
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
    info.parameters
        .iter()
        .filter(|p| !has_main || p.advanced == advanced)
        .filter(|p| !(is_ir_cab && ir_ab_excluded(&p.key)))
        .filter(|p| !(is_pickup_match && pickup_excluded(&p.key)))
        .filter(|p| !(has_blend_knobs && p.key == "blend"))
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

/// Said where an effect has nothing to set; a tab with nothing on it is just empty.
pub fn no_params_note(s: &AppState, theme: &Theme) -> El {
    if s.effect_tab_advanced {
        return el();
    }

    el().py(16.0).child(
        text(tr("effects.noEditableParameters"))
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
    let (p, val) = &shown_param(node, p);
    let val = *val;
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
                    set_param(s, &nid, &pk, if on { 0.0 } else { 1.0 });
                },
            )
            .help(p.name.as_str()),
        };

        let lbl_str = if theme.skin.label.upper {
            short_label.to_uppercase()
        } else {
            short_label
        };
        let cell = col().items_center().gap(8.0);
        // In a layout the switch's label is in line with the knobs' labels beside it.
        let cell = if canvas.is_some() { cell } else { cell.min_w(66.0) };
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
        let lbl_str = if theme.skin.label.upper {
            short_label.to_uppercase()
        } else {
            short_label
        };
        with_midi_learn(
            col()
                .min_w(180.0)
                .gap(8.0)
                .child(
                    text(lbl_str)
                        .font(theme.control_text_style(&theme.skin.label))
                        .color(argb(theme.skin.label.colour)),
                )
                .child(enum_picker_trigger(s, node, p, theme)),
            midi_target,
            midi_label,
        )
    } else if wants_dropdown(p) && !p.labels.is_empty() {
        with_midi_learn(
            col()
                .items_center()
                .gap(8.0)
                .child(
                    text(if theme.skin.label.upper {
                        short_label.to_uppercase()
                    } else {
                        short_label
                    })
                    .font(theme.control_text_style(&theme.skin.label))
                    .color(argb(theme.skin.label.colour)),
                )
                .child(param_dropdown(s, node, p, val, theme)),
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
        let p_d = p.clone();
        let p_w = p.clone();
        let thumb_x = (norm * (track_w - 14.0)).clamp(0.0, track_w - 14.0);
        with_midi_learn(
            col()
                .min_w(184.0)
                .items_center()
                .gap(8.0)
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
                                        let t = (d.data + d.dx / s.stage_zoom.drawn() / denom).clamp(0.0, 1.0);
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

/// An enum the engine asks to have as a plain dropdown (the parametric EQ's Bands).
fn param_dropdown(s: &AppState, node: &GraphNode, p: &EffectParamInfo, value: f64, theme: &Theme) -> El {
    let step = if p.step > 0.0 { p.step } else { 1.0 };
    let chosen = ((value - p.min_value) / step).round().max(0.0) as usize;
    let chosen = chosen.min(p.labels.len().saturating_sub(1));
    let items = p.labels.iter().enumerate();
    let (id, key, min) = (node.id.clone(), p.key.clone(), p.min_value);
    dropdown(
        &format!("param-dd/{}/{}", node.id, p.key),
        s,
        theme,
        &p.labels[chosen],
        Some(84.0),
        28.0,
        items
            .map(|(i, label)| DropdownItem::new(label.as_str(), i == chosen))
            .collect(),
        move |s, pick| set_param(s, &id, &key, min + pick as f64 * step),
    )
    .help(p.name.as_str())
}

/// The effect's parameters in boxes by group, as many to a line as fit; an untitled one takes the
/// rest of its line.
pub fn build_parameter_groups(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let advanced = s.effect_tab_advanced;
    let mut shown = visible_params(s, node, info, advanced);

    // With more than four bands the parametric EQ shows the picked one's.
    if let Some(picked) = picked_node_band(s, node) {
        shown.retain(|p| band_of_param(&p.key).is_none_or(|band| band == picked));
    }

    // A blend's knobs are its main controls, before those every blend has.
    let blend = if advanced && has_tabs(info) {
        Vec::new()
    } else {
        blend_knobs(s, node)
    };

    if shown.is_empty() && blend.is_empty() {
        return no_params_note(s, theme);
    }

    let mut groups = group_params(shown);

    if !blend.is_empty() && !groups.iter().any(|(name, _)| name.is_empty()) {
        groups.insert(0, (String::new(), Vec::new()));
    }

    let mut blend = blend
        .iter()
        .map(|k| k.knob(s, node, KNOB_SIZE, None, theme))
        .collect::<Vec<_>>();
    let cards: Vec<_> = groups
        .into_iter()
        .map(|(name, params)| {
            let mut cells = if name.is_empty() {
                std::mem::take(&mut blend)
            } else {
                Vec::new()
            };
            cells.extend(params.iter().map(|&p| param_cell(s, node, info, p, None, theme)));
            let title = group_title(theme, &name, &params);
            // A lone dropdown is as wide as its choices: its box stays round it.
            let fills = title.is_none() && !(cells.len() == 1 && params.iter().any(|&p| wants_dropdown(p)));
            (title, cells, fills)
        })
        .collect();
    param_group_cards(cards, theme)
}

/// Whether the effect's parameters are on two tabs.
pub fn has_tabs(info: &EffectTypeInfo) -> bool {
    info.parameters.iter().any(|p| p.advanced) && info.parameters.iter().any(|p| !p.advanced)
}

/// Boxes of controls with their titles, side by side.
pub fn param_group_boxes(groups: Vec<(Option<El>, Vec<El>)>, theme: &Theme) -> El {
    let cards = groups.into_iter().map(|(title, cells)| {
        let fills = title.is_none();
        (title, cells, fills)
    });
    param_group_cards(cards.collect(), theme)
}

/// The boxes, each saying whether it takes the rest of its line.
fn param_group_cards(groups: Vec<(Option<El>, Vec<El>, bool)>, theme: &Theme) -> El {
    let any_titled = groups.iter().any(|(title, ..)| title.is_some());
    let boxes = groups.into_iter().map(|(title, cells, fills)| {
        // As wide as its cells before it takes its share of what is left.
        let basis = cells.len() as f32 * 78.0 + 28.0;
        let line = title.map(|t| row().w_full().justify_center().child(t)).or_else(|| {
            // Beside titled groups an untitled one keeps a title's line, so the knobs are level.
            any_titled.then(|| text(" ").font(theme.control_text_style(&theme.skin.group_title)))
        });
        let card = col()
            .min_w(0.0)
            .max_w_frac(1.0)
            .px(14.0)
            .py(12.0)
            .gap(10.0)
            .children(line)
            .child(
                row()
                    .flex_wrap()
                    .gaps(10.0, 12.0)
                    .justify_center()
                    .items_start()
                    .children(cells),
            );
        let card = apply_control_box(card, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)));

        if fills { card.grow(1.0).flex_basis(basis) } else { card }
    });
    row().w_full().flex_wrap().gap(12.0).items_start().children(boxes)
}

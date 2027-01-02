use super::*;
use crate::blend_mix::blend_mappings;
use crate::ui::param_groups::{group_params, group_title, param_cell, param_group_boxes};
use std::collections::BTreeMap;

/// Takes the number typed under a knob.
type TypedCb = std::rc::Rc<dyn Fn(&mut AppState, f64)>;

/// A knob for one parameter a blend's models were captured at. It is stored as 0 to 1 (below 0 for
/// a boost past the scale's end) and shown on the parameter's own scale.
pub struct BlendKnob {
    pub key: String,
    pub label: String,
    pub value: f64,
    pub norm: f32,
    pub default_norm: f32,
    pub shown: String,
    /// Where on the dial the models were captured.
    pub marks: Vec<BlendMark>,
    pub set: FloatChangeCb,
    typed: TypedCb,
}

/// A setting some model was captured at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendMark {
    pub norm: f32,
    /// A model has it along with where the other knobs are.
    pub selectable: bool,
    pub selected: bool,
}

/// Two settings nearer than this are one (`BLEND_MAPPING_EPS`).
const SAME_SETTING: f64 = 1e-4;

/// The settings of `key` its models were captured at, in rising order, as stored: each with
/// whether a model has it with the other parameters' `target`, and whether the knob is on it.
fn captured_settings(
    key: &str,
    settings: &[BTreeMap<String, f64>],
    target: &BTreeMap<String, f64>,
) -> Vec<(f64, bool, bool)> {
    let same = |a: f64, b: f64| (a - b).abs() <= SAME_SETTING;
    let mut found: Vec<(f64, bool, bool)> = Vec::new();

    for params in settings {
        let Some(&v) = params.get(key) else {
            continue;
        };
        let fits = target
            .iter()
            .filter(|(k, _)| k.as_str() != key)
            .all(|(k, wanted)| params.get(k).is_some_and(|have| same(*have, *wanted)));

        match found.iter_mut().find(|(have, ..)| same(*have, v)) {
            Some(mark) => mark.1 |= fits,
            None => found.push((v, fits, target.get(key).is_some_and(|at| same(*at, v)))),
        }
    }

    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

/// The marks over a dial `size` across, as small dots inside its edge.
fn marks_shape(marks: &[BlendMark], size: f32, theme: &Theme) -> El {
    let scale = size / 38.0;
    let mut shape = Shape::new().view_box(size, size);

    for mark in marks {
        let angle = (mark.norm * 270.0 - 135.0).to_radians();
        let at = [
            size * 0.5 + angle.sin() * 13.0 * scale,
            size * 0.5 - angle.cos() * 13.0 * scale,
        ];

        if mark.selected {
            shape = fill_circle(shape, at, 2.3 * scale, argb(0xff50b878));
        } else if mark.selectable {
            shape = fill_circle(shape, at, 3.6 * scale, set_alpha(theme.accent(), 0.3));
            shape = fill_circle(shape, at, 2.0 * scale, theme.accent());
        } else {
            shape = fill_circle(shape, at, 2.0 * scale, set_alpha(argb(0xff6b6b7c), 0.7));
        }
    }

    canvas(shape).size(size, size).absolute(0.0, 0.0)
}

impl BlendKnob {
    /// The knob with its label and a value that can be typed; `art` replaces the theme's dial.
    pub fn knob(&self, s: &AppState, node: &GraphNode, size: f32, art: Option<El>, theme: &Theme) -> El {
        let dial = art.unwrap_or_else(|| rotary_knob_art(theme, &s.assets, size, self.norm, None));
        let art = el()
            .size(size, size)
            .child(dial)
            .child(marks_shape(&self.marks, size, theme));
        let knob = rotary_knob_editable_drawn(
            s,
            &format!("nb-k/{}/{}", node.id, self.key),
            theme,
            size,
            self.norm,
            self.default_norm,
            &self.label,
            &self.shown,
            self.shown.clone(),
            None,
            Some(art),
            self.set.clone(),
            self.typed.clone(),
        );
        with_midi_learn(
            knob,
            crate::midi_address::blend_param_address(&s.client, node, &self.key),
            tr_args("common.namBlend2", &[("category", &self.label)]),
        )
    }
}

/// A stored blend value on its parameter's scale (`denormalizeBlendValue`).
fn blend_shown_value(v: f64, min: f64, max: f64) -> f64 {
    if v < 0.0 { v * 10.0 } else { min + v * (max - min) }
}

/// The other way about (`normalizeBlendValue`).
fn blend_stored_value(shown: f64, min: f64, max: f64) -> f64 {
    if shown < 0.0 {
        shown / 10.0
    } else {
        (shown.clamp(min, max) - min) / (max - min).max(1e-6)
    }
}

/// The ends of a blend's knob and its middle setting, from the settings its models were captured at
/// in rising order (`computeBlendParamRange`): there is no model to play past the outer ones.
fn blend_knob_range(captured: &[f64]) -> Option<(f64, f64, f64)> {
    let (low, high) = (*captured.first()?, *captured.last()?);
    let mid = captured.len() / 2;
    let middle = if captured.len().is_multiple_of(2) {
        (captured[mid - 1] + captured[mid]) / 2.0
    } else {
        captured[mid]
    };

    if low == high {
        return Some((low - 0.5, high + 0.5, middle));
    }

    Some((low, high, middle))
}

/// Moves a blend's parameter; in Snap mode, to the nearest model with every parameter it has.
fn set_blend_param(s: &mut AppState, node_id: &str, key: &str, v: f64, snap_to: &[BlendModelMapping]) {
    let nearest = snap_to
        .iter()
        .filter_map(|m| m.parameters.get(key).map(|mv| (m, (mv - v).abs())))
        .min_by(|a, b| a.1.total_cmp(&b.1));

    match nearest {
        Some((m, _)) => {
            for (k, mv) in &m.parameters {
                s.proto.set_node_param(&mut s.client, node_id, k, *mv);
            }
        }
        None => s.proto.set_node_param(&mut s.client, node_id, key, v),
    }
}

/// The knobs of the blend this node plays: one for each parameter any of its models was captured
/// at, or none for another effect or a blend played by its sweep.
pub fn blend_knobs(s: &AppState, node: &GraphNode) -> Vec<BlendKnob> {
    let id = crate::layouts::node_blend_id(node);
    let Some(b) = s.client.ext.blends.iter().find(|b| !id.is_empty() && b.id == id) else {
        return Vec::new();
    };
    let mode = node.config.get("blendModeOverride").filter(|m| !m.is_empty());
    let snap = mode.unwrap_or(&b.mode) == "snap";
    let maps = blend_mappings(b, s.client.resources.get("nam").map(Vec::as_slice).unwrap_or_default());
    let snap_to = if snap { maps.to_vec() } else { Vec::new() };
    let settings: Vec<_> = maps.iter().map(crate::blend_mix::mapping_params).collect();
    let target = crate::blend_mix::blend_target(node, &maps);
    // In the order the blend lists them.
    let mut keys: Vec<&str> = b
        .parameters
        .iter()
        .map(String::as_str)
        .filter(|k| target.contains_key(*k))
        .collect();

    for k in settings.iter().flat_map(|m| m.keys()) {
        if !keys.contains(&k.as_str()) {
            keys.push(k);
        }
    }

    keys.into_iter()
        .filter_map(|key| {
            let mut captured: Vec<f64> = settings.iter().filter_map(|m| m.get(key).copied()).collect();
            captured.sort_by(f64::total_cmp);
            let spec = ui_shared::BLEND_PARAM_SPECS.iter().find(|spec| spec.id == key);
            let (min, max) = spec.map_or((0.0, 1.0), |spec| (spec.min, spec.max));
            let shown = |v: f64| blend_shown_value(v, min, max);
            let show = |v: f64| format!("{:.1}", shown(v));
            let (low, high, middle) = blend_knob_range(&captured.iter().map(|v| shown(*v)).collect::<Vec<_>>())?;
            let value = node.param(key, blend_stored_value(middle, min, max));
            let norm = move |at: f64| ((at - low) / (high - low)).clamp(0.0, 1.0) as f32;
            let (nid, k, maps) = (node.id.clone(), key.to_string(), snap_to.clone());
            let (nid_t, k_t, maps_t) = (node.id.clone(), key.to_string(), snap_to.clone());
            Some(BlendKnob {
                key: key.to_string(),
                label: spec.map_or(key, |spec| tr_text(spec.label)).to_string(),
                value,
                norm: norm(shown(value)),
                default_norm: norm(middle),
                shown: show(value),
                marks: captured_settings(key, &settings, &target)
                    .into_iter()
                    .map(|(v, selectable, selected)| BlendMark {
                        norm: norm(shown(v)),
                        selectable,
                        selected,
                    })
                    .collect(),
                set: std::rc::Rc::new(move |s, norm| {
                    let at = low + norm as f64 * (high - low);
                    set_blend_param(s, &nid, &k, blend_stored_value(at, min, max), &maps);
                }),
                typed: std::rc::Rc::new(move |s, typed| {
                    let v = blend_stored_value(typed.clamp(low, high), min, max);
                    set_blend_param(s, &nid_t, &k_t, v, &maps_t);
                }),
            })
        })
        .collect()
}

/// The blend a node plays, how its models are mixed, and what plays now
/// (`renderBlendInfoHtml`). Its knobs are with the effect's other controls.
pub(super) fn build_nam_blend_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let blend_id = crate::layouts::node_blend_id(node);
    let blend = s
        .client
        .ext
        .blends
        .iter()
        .find(|b| !blend_id.is_empty() && b.id == blend_id);
    let missing = blend.is_none() && !blend_id.is_empty();
    let models = s.client.resources.get("nam").map(Vec::as_slice).unwrap_or_default();
    let maps = blend.map(|b| blend_mappings(b, models));

    let name = match blend {
        Some(b) if !b.name.is_empty() => b.name.as_str(),
        Some(_) => tr("common.blend"),
        None if missing => tr("blends.blendNotFound"),
        None => tr("common.unassigned"),
    };

    let line = match (blend, &maps) {
        (Some(b), Some(maps)) => crate::blend_mix::blend_mix_readout(b, maps, node),
        _ if missing => tr("blends.thisNodePlaysItsInput").to_string(),
        _ => tr("customEffects.selectOrEditANam").to_string(),
    };

    let mode_label = |mode: &str| {
        tr(if mode == "snap" {
            "common.snap"
        } else {
            "common.interpolate"
        })
    };
    let own_mode = node
        .config
        .get("blendModeOverride")
        .map(String::as_str)
        .filter(|m| matches!(*m, "snap" | "interpolate"))
        .unwrap_or_default();
    let default_mode = mode_label(blend.map_or("", |b| b.mode.as_str()));
    let choices = ["", "interpolate", "snap"];
    let choice_label = |mode: &str| {
        if mode.is_empty() {
            tr_args("common.default2", &[("value", &default_mode)])
        } else {
            mode_label(mode).to_string()
        }
    };
    let items = choices
        .iter()
        .map(|&m| DropdownItem::new(choice_label(m), m == own_mode))
        .collect();
    let nid = node.id.clone();
    let mode = dropdown(
        &format!("nb/mode/{}", node.id),
        s,
        theme,
        &choice_label(own_mode),
        None,
        24.0,
        items,
        move |s, idx| {
            if let Some(mode) = choices.get(idx) {
                s.proto.set_node_config(&mut s.client, &nid, "blendModeOverride", mode);
            }
        },
    )
    .help(tr("blends.blendMode"));

    let edit = (!missing).then(|| {
        let (blend, node_edit) = (blend.cloned(), node.id.clone());
        skinned_button(
            "nb/edit",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-pencil"),
            None,
            Some(22.0),
            22.0,
            12.0,
            false,
            move |s| {
                let draft = blend.clone().unwrap_or_else(|| {
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(1);
                    BlendDefinition {
                        id: format!("blend-{ts}"),
                        name: tr("common.newNamBlend").to_string(),
                        mode: "interpolate".to_string(),
                        ..Default::default()
                    }
                });
                crate::ui::designers::open_blend_editor_for_node(s, draft, &node_edit);
            },
        )
        .help(tr("blends.editBlend"))
    });

    let count = maps.as_ref().map_or(0, |m| m.len());
    let title = if blend.is_some() {
        tr_args("blends.models", &[("name", &name), ("count", &count)])
    } else {
        name.to_string()
    };
    let card = col()
        .w_full()
        .min_w(280.0)
        .padding(14.0)
        .gap(5.0)
        .child(
            text(tr_upper("common.blend"))
                .font(theme.control_text_style(&theme.skin.group_title))
                .color(argb(theme.skin.group_title.colour)),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(name)
                        .font(theme.ui_font(13.0, 600.0))
                        .color(if missing { theme.error() } else { theme.text() })
                        .help(title)
                        .min_w(0.0)
                        .truncate(),
                )
                .children(edit)
                .child(spacer())
                .child(mode),
        )
        .child(
            text(line)
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
        .children(blend.and_then(|b| calibration_note(s, b, theme)));
    apply_control_box(card, &theme.skin.group, None)
}

/// Says when a blend's models were captured at input levels that differ enough to hear.
fn calibration_note(s: &AppState, blend: &BlendDefinition, theme: &Theme) -> Option<El> {
    let levels: Vec<f64> = blend
        .model_mappings
        .iter()
        .filter_map(|m| s.client.find_library_resource("nam", &m.resource_id)?.input_level_dbu)
        .collect();
    let min = levels.iter().copied().reduce(f64::min)?;
    let max = levels.iter().copied().reduce(f64::max)?;
    (max - min > 1.5).then(|| {
        text(tr_args(
            "customEffects.mixedNamCalibrationLevelsTo",
            &[("min", &format!("{min:+.1}")), ("max", &format!("{max:+.1}"))],
        ))
        .font(theme.ui_font(9.5, 500.0))
        .color(theme.warning())
    })
}

// ── 11. Pickup Match design blocks (`pickupResponse.ts`, `PickupMatchEffect.h`) ───────

/// What a pickup of the player's own design is described by, after "source" or "target".
const PICKUP_DESIGN_PARTS: [&str; 7] = [
    "DesignType",
    "Resistance",
    "Gauge",
    "Magnet",
    "Cover",
    "Wiring",
    "CapacitanceTrim",
];

/// Whether a parameter of Pickup Match is part of a side's design, which shows only for a custom one.
pub(crate) fn is_pickup_design_param(key: &str) -> bool {
    ["source", "target"]
        .iter()
        .filter_map(|side| key.strip_prefix(side))
        .any(|part| PICKUP_DESIGN_PARTS.contains(&part))
}

/// The parameters of a side's design.
pub(crate) fn pickup_design_params<'a>(info: &'a EffectTypeInfo, side: &str) -> Vec<&'a EffectParamInfo> {
    PICKUP_DESIGN_PARTS
        .iter()
        .filter_map(|part| info.find_param(&format!("{side}{part}")))
        .collect()
}

/// Whether a side of the match is a pickup built from its parts, not a measured one.
pub(crate) fn is_custom_side(node: &GraphNode, info: &EffectTypeInfo, side: &str) -> bool {
    info.find_param(side).is_some_and(|p| {
        let step = if p.step > 0.0 { p.step } else { 1.0 };
        let idx = ((node.param(side, p.default_value) - p.min_value) / step)
            .round()
            .max(0.0) as usize;
        p.label_info
            .get(idx)
            .is_some_and(|li| li.group.eq_ignore_ascii_case("Custom"))
    })
}

/// What the engine predicts a design is built as (`describeDesign`).
pub(crate) fn design_summary(summary: &BTreeMap<String, f64>, side: &str) -> Option<String> {
    let get = |name: &str| summary.get(&format!("{side}{name}")).copied();
    let level = get("LevelDb")?;
    let sign = if level >= 0.0 { "+" } else { "\u{2212}" };
    Some(tr_args(
        "pickup.mOfWireHK",
        &[
            ("length", &grouped(get("WireLengthM")?)),
            ("inductance", &format!("{:.2}", get("InductanceH")?)),
            ("resistance", &format!("{:.2}", get("ResistanceKohm")?)),
            ("capacitance", &grouped(get("CapacitancePf")?)),
            ("peak", &format!("{:.2}", get("PeakHz")? / 1000.0)),
            ("value", &format!("{:.2}", get("Q")?)),
            ("level", &format!("{sign}{:.1}", level.abs())),
        ],
    ))
}

/// A whole number with its thousands apart: "1,191".
fn grouped(v: f64) -> String {
    let digits = format!("{:.0}", v.max(0.0));
    let mut out = String::new();

    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }

        out.push(c);
    }

    out
}

/// The controls of each side that is a design of its own, with the engine's figures for it.
pub(super) fn build_pickup_design(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> Vec<El> {
    ["source", "target"]
        .into_iter()
        .filter(|side| is_custom_side(node, info, side))
        .map(|side| {
            let groups = group_params(pickup_design_params(info, side))
                .into_iter()
                .map(|(name, params)| {
                    let cells = params
                        .iter()
                        .map(|p| param_cell(s, node, info, p, None, theme))
                        .collect();
                    (group_title(theme, &name, &params), cells)
                })
                .collect();
            let note = |line: String, size: f32, ink: Color| {
                text(line).font(theme.ui_font(size, 400.0)).color(ink).w_full().wrap()
            };
            col()
                .w_full()
                .gap(6.0)
                .child(param_group_boxes(groups, theme))
                .children(
                    design_summary(&s.client.response_summary, side)
                        .map(|line| note(line, 11.5, theme.text_secondary())),
                )
                .child(note(
                    tr("pickup.predictedFromConstructionUsingFits").to_string(),
                    10.5,
                    theme.text_muted(),
                ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_captured_setting_is_open_when_the_other_knobs_are_on_the_same_model() {
        let model = |gain, treble| BTreeMap::from([("gain".to_string(), gain), ("treble".to_string(), treble)]);
        let models = [model(0.8, 0.5), model(0.2, 0.5), model(0.8, 0.9), model(0.5, 0.9)];
        let target = model(0.2, 0.5);
        assert_eq!(
            captured_settings("gain", &models, &target),
            [(0.2, true, true), (0.5, false, false), (0.8, true, false)]
        );
    }

    #[test]
    fn a_position_is_not_part_of_a_pickup_s_design() {
        assert!(is_pickup_design_param("sourceGauge") && is_pickup_design_param("targetCapacitanceTrim"));
        assert!(
            !["source", "target", "sourcePosition", "amount"]
                .iter()
                .any(|k| is_pickup_design_param(k))
        );
    }

    #[test]
    fn thousands_are_set_apart() {
        assert_eq!(grouped(1191.4), "1,191");
        assert_eq!(grouped(118.0), "118");
    }

    #[test]
    fn a_blend_value_goes_to_its_scale_and_back() {
        for (stored, shown) in [(0.0, 0.0), (0.45, 4.5), (1.0, 10.0), (-0.3, -3.0)] {
            assert!((blend_shown_value(stored, 0.0, 10.0) - shown).abs() < 1e-9);
            assert!((blend_stored_value(shown, 0.0, 10.0) - stored).abs() < 1e-9);
        }

        assert_eq!(blend_stored_value(25.0, 0.0, 10.0), 1.0);
    }

    #[test]
    fn a_blend_knob_spans_the_captured_settings() {
        assert_eq!(super::blend_knob_range(&[0.0, 1.0, 2.0, 3.0]), Some((0.0, 3.0, 1.5)));
        assert_eq!(super::blend_knob_range(&[2.0, 5.0, 10.0]), Some((2.0, 10.0, 5.0)));
        assert_eq!(super::blend_knob_range(&[4.0]), Some((3.5, 4.5, 4.0)));
        assert_eq!(super::blend_knob_range(&[]), None);
    }
}

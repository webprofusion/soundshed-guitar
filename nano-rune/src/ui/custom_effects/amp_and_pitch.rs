use super::*;

/// A knob for one parameter a blend's models were captured at. It is stored as 0 to 1 (below 0 for
/// a boost past the scale's end) and shown on the parameter's own scale.
pub struct BlendKnob {
    pub key: String,
    pub label: String,
    pub value: f64,
    pub norm: f32,
    pub default_norm: f32,
    pub shown: String,
    /// The captured settings, for a note under the knob.
    pub ticks: String,
    pub set: FloatChangeCb,
    typed: std::rc::Rc<dyn Fn(&mut AppState, f64)>,
}

impl BlendKnob {
    /// The knob with its label and a value that can be typed; `art` replaces the theme's dial.
    pub fn knob(&self, s: &AppState, node: &GraphNode, size: f32, art: Option<El>, theme: &Theme) -> El {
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
            art,
            self.set.clone(),
            self.typed.clone(),
        );
        with_midi_learn(
            knob,
            crate::ui::widgets::node_param_midi_target(s, &node.id, &self.key),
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
    let snap_to = if snap { b.model_mappings.clone() } else { Vec::new() };
    let mut keys: Vec<&str> = ui_shared::BLEND_PARAM_SPECS.iter().map(|spec| spec.id).collect();
    let mut others: Vec<&str> = b
        .model_mappings
        .iter()
        .flat_map(|m| m.parameters.keys().map(String::as_str))
        .filter(|k| !keys.contains(k))
        .collect();
    others.sort_unstable();
    others.dedup();
    keys.extend(others);
    keys.into_iter()
        .filter_map(|key| {
            let mut captured: Vec<f64> = b
                .model_mappings
                .iter()
                .filter_map(|m| m.parameters.get(key).copied())
                .collect();
            captured.sort_by(f64::total_cmp);
            let spec = ui_shared::BLEND_PARAM_SPECS.iter().find(|spec| spec.id == key);
            let (min, max) = spec.map_or((0.0, 1.0), |spec| (spec.min, spec.max));
            let shown = |v: f64| blend_shown_value(v, min, max);
            let show = |v: f64| format!("{:.1}", shown(v));
            let (low, high, middle) = blend_knob_range(&captured.iter().map(|v| shown(*v)).collect::<Vec<_>>())?;
            captured.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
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
                ticks: captured
                    .iter()
                    .take(5)
                    .map(|t| show(*t))
                    .collect::<Vec<_>>()
                    .join(" · "),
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

/// The blend a node plays, how its models are mixed, and (`with_knobs`) its knobs.
pub(super) fn build_nam_blend_panel(s: &AppState, node: &GraphNode, with_knobs: bool, theme: &Theme) -> El {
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
        // Calibration mismatch notice across blend models
        let mut cal_vals: Vec<f64> = Vec::new();

        for m in &b.model_mappings {
            if let Some(r) = s.client.find_library_resource("nam", &m.resource_id)
                && let Some(cal) = r.input_level_dbu
            {
                cal_vals.push(cal);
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

        let knobs = blend_knobs(s, node);

        if with_knobs && !knobs.is_empty() {
            card = card.child(
                row()
                    .w_full()
                    .gap(14.0)
                    .flex_wrap()
                    .children(knobs.into_iter().map(|k| {
                        let ticks = text(k.ticks.clone())
                            .font(theme.ui_font(8.5, 500.0))
                            .color(theme.text_muted());
                        col()
                            .items_center()
                            .gap(3.0)
                            .child(k.knob(s, node, 46.0, None, theme))
                            .child(ticks)
                    })),
            );
        }
    }

    card = apply_control_box(card, &theme.skin.group, None);
    card
}

// ── 11. Pickup Match Panel (`pickupResponse.ts`, `PickupMatchEffect.h`) ───────

pub(super) fn build_pickup_match_panel(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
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

#[cfg(test)]
mod tests {
    use super::{blend_shown_value, blend_stored_value};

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

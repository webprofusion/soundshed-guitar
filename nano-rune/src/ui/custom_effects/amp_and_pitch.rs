use super::*;

pub(super) fn build_nam_blend_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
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
                            crate::ui::widgets::node_param_midi_target(s, &node.id, pk),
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

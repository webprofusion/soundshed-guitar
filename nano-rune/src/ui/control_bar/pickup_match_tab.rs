use super::*;

pub(super) fn append_pickup_match_tab(
    s: &AppState,
    theme: &Theme,
    gc: &crate::model::GlobalChainConfig,
    mut card: El,
) -> El {
    let pm_info = s.client.find_effect_type(crate::model_ext::GUID_PICKUP_MATCH);
    let src_labels: Vec<String> = pm_info
        .and_then(|e| e.find_param("source"))
        .map(|p| p.labels.clone())
        .unwrap_or_default();
    let tgt_labels: Vec<String> = pm_info
        .and_then(|e| e.find_param("target"))
        .map(|p| p.labels.clone())
        .unwrap_or_default();
    let src_cur = gc.pickup_params.get("source").copied().unwrap_or(0.0).round() as i32;
    let tgt_cur = gc.pickup_params.get("target").copied().unwrap_or(0.0).round() as i32;
    let pm_mix = gc.pickup_params.get("mix").copied().unwrap_or(1.0);
    let pm_out = gc.pickup_params.get("outputGain").copied().unwrap_or(0.0);
    let src_name = src_labels
        .get(src_cur.max(0) as usize)
        .cloned()
        .unwrap_or_else(|| tr_args("app.pickup", &[("srcCur", &src_cur)]));
    let tgt_name = tgt_labels
        .get(tgt_cur.max(0) as usize)
        .cloned()
        .unwrap_or_else(|| tr_args("app.pickup", &[("srcCur", &tgt_cur)]));
    let src_len = src_labels.len().max(1);
    let tgt_len = tgt_labels.len().max(1);
    card = card
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("app.globalPickupMatch"))
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    toggle_switch("il/pm/on", theme, gc.pickup_enabled, true, |s| {
                        let next = !s.client.global_chain.pickup_enabled;
                        s.client.global_chain.pickup_enabled = next;
                        s.proto.set_global_chain_param("pickup.enabled", json!(next));
                    })
                    .help(tr("app.globalPickupMatch")),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(tr("common.source"))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.modal_text_muted())
                        .w(48.0),
                )
                .child(skinned_button(
                    "il/pm/src-prev",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some("<"),
                    Some(24.0),
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        let next = (src_cur - 1).rem_euclid(src_len as i32);
                        s.client
                            .global_chain
                            .pickup_params
                            .insert("source".to_string(), next as f64);
                        s.proto.set_global_chain_param("pickup.source", json!(next));
                    },
                ))
                .child(
                    text(src_name)
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    "il/pm/src-next",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(">"),
                    Some(24.0),
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        let next = (src_cur + 1).rem_euclid(src_len as i32);
                        s.client
                            .global_chain
                            .pickup_params
                            .insert("source".to_string(), next as f64);
                        s.proto.set_global_chain_param("pickup.source", json!(next));
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(tr("common.target"))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.modal_text_muted())
                        .w(48.0),
                )
                .child(skinned_button(
                    "il/pm/tgt-prev",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some("<"),
                    Some(24.0),
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        let next = (tgt_cur - 1).rem_euclid(tgt_len as i32);
                        s.client
                            .global_chain
                            .pickup_params
                            .insert("target".to_string(), next as f64);
                        s.proto.set_global_chain_param("pickup.target", json!(next));
                    },
                ))
                .child(
                    text(tgt_name)
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    "il/pm/tgt-next",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(">"),
                    Some(24.0),
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        let next = (tgt_cur + 1).rem_euclid(tgt_len as i32);
                        s.client
                            .global_chain
                            .pickup_params
                            .insert("target".to_string(), next as f64);
                        s.proto.set_global_chain_param("pickup.target", json!(next));
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .justify_around()
                .child(rotary_knob_editable(
                    s,
                    "il/pm/mix",
                    theme,
                    32.0,
                    pm_mix.clamp(0.0, 1.0) as f32,
                    1.0,
                    tr_upper("common.mix"),
                    &format!("{:.0}%", pm_mix * 100.0),
                    format!("{:.0}", pm_mix * 100.0),
                    None,
                    |s, n| {
                        s.client.global_chain.pickup_params.insert("mix".to_string(), n as f64);
                        s.proto.set_global_chain_param("pickup.mix", json!(n as f64));
                    },
                    |s, v| {
                        let m = (v / 100.0).clamp(0.0, 1.0);
                        s.client.global_chain.pickup_params.insert("mix".to_string(), m);
                        s.proto.set_global_chain_param("pickup.mix", json!(m));
                    },
                ))
                .child(rotary_knob_editable(
                    s,
                    "il/pm/out",
                    theme,
                    32.0,
                    ((pm_out + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    tr_upper("common.level"),
                    &format!("{:+.1}dB", pm_out),
                    format!("{:.1}", pm_out),
                    None,
                    |s, n| {
                        let db = (n as f64) * 24.0 - 12.0;
                        s.client.global_chain.pickup_params.insert("outputGain".to_string(), db);
                        s.proto.set_global_chain_param("pickup.outputGain", json!(db));
                    },
                    |s, v| {
                        let db = v.clamp(-12.0, 12.0);
                        s.client.global_chain.pickup_params.insert("outputGain".to_string(), db);
                        s.proto.set_global_chain_param("pickup.outputGain", json!(db));
                    },
                )),
        );

    // Conversion response curve preview (RLC resonant peak shift between source & target)
    {
        let cw = 316.0_f32;
        let ch = 54.0_f32;
        let mut sh = Shape::new().view_box(cw, ch);
        sh = sh.line([0.0, ch * 0.5], [cw, ch * 0.5], 1.0, LineCap::Butt, theme.plot_grid());
        let f_src = gc
            .pickup_params
            .get("sourceResonance")
            .copied()
            .unwrap_or(3200.0)
            .clamp(1000.0, 9000.0);
        let f_tgt = gc
            .pickup_params
            .get("targetResonance")
            .copied()
            .unwrap_or(4600.0)
            .clamp(1000.0, 9000.0);
        let q_src = gc.pickup_params.get("sourceQ").copied().unwrap_or(2.2).clamp(0.5, 8.0);
        let q_tgt = gc.pickup_params.get("targetQ").copied().unwrap_or(2.6).clamp(0.5, 8.0);
        let rlc_db = |f: f64, fc: f64, q: f64| -> f64 {
            let r = f / fc;
            let denom = ((1.0 - r * r).powi(2) + (r / q).powi(2)).sqrt().max(1e-4);
            20.0 * (1.0 / denom).log10()
        };
        let mut p = Path::new();

        for i in 0..=48 {
            let t = i as f64 / 48.0;
            let f = (80.0_f64.ln() + t * (12000.0_f64.ln() - 80.0_f64.ln())).exp();
            let diff = (rlc_db(f, f_tgt, q_tgt) - rlc_db(f, f_src, q_src)) * pm_mix + pm_out * 0.25;
            let x = (t as f32) * cw;
            let y = (((18.0 - diff.clamp(-18.0, 18.0)) / 36.0) as f32) * ch;

            if i == 0 {
                p = p.move_to([x, y]);
            } else {
                p = p.line_to([x, y]);
            }
        }

        sh = sh.stroke_path(&p, 1.8, LineCap::Round, theme.accent());
        card = card.child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    text(tr("app.conversionCurve80Hz12"))
                        .font(theme.ui_font(11.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    el().w_full()
                        .h(ch)
                        .radius(5.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(canvas(sh).w_full().h(ch)),
                ),
        );
    }

    // Custom pickup design controls (source/target resonance & Q)
    card = card.child(skinned_button(
        "il/pm/custom-tog",
        theme,
        &s.assets,
        if s.pickup_custom_open {
            ButtonLook::Active
        } else {
            ButtonLook::Tool
        },
        Some("ui-sliders"),
        Some(tr("app.customPickupDesign")),
        None,
        22.0,
        9.5,
        false,
        |s| s.pickup_custom_open = !s.pickup_custom_open,
    ));

    if s.pickup_custom_open {
        let f_src = gc.pickup_params.get("sourceResonance").copied().unwrap_or(3200.0);
        let f_tgt = gc.pickup_params.get("targetResonance").copied().unwrap_or(4600.0);
        let q_src = gc.pickup_params.get("sourceQ").copied().unwrap_or(2.2);
        let q_tgt = gc.pickup_params.get("targetQ").copied().unwrap_or(2.6);
        card = card.child(
            row()
                .w_full()
                .justify_around()
                .padding(6.0)
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(rotary_knob_editable(
                    s,
                    "il/pm/srcf",
                    theme,
                    26.0,
                    ((f_src - 1000.0) / 8000.0).clamp(0.0, 1.0) as f32,
                    0.275,
                    tr("app.srcHz"),
                    &format!("{f_src:.0}"),
                    format!("{f_src:.0}"),
                    None,
                    |s, n| {
                        let v = 1000.0 + (n as f64) * 8000.0;
                        s.client.global_chain.pickup_params.insert("sourceResonance".into(), v);
                        s.proto.set_global_chain_param("pickup.sourceResonance", json!(v));
                    },
                    |s, v| {
                        let c = v.clamp(1000.0, 9000.0);
                        s.client.global_chain.pickup_params.insert("sourceResonance".into(), c);
                        s.proto.set_global_chain_param("pickup.sourceResonance", json!(c));
                    },
                ))
                .child(rotary_knob_editable(
                    s,
                    "il/pm/srcq",
                    theme,
                    26.0,
                    ((q_src - 0.5) / 7.5).clamp(0.0, 1.0) as f32,
                    0.22,
                    tr("app.srcQ"),
                    &format!("{q_src:.1}"),
                    format!("{q_src:.2}"),
                    None,
                    |s, n| {
                        let v = 0.5 + (n as f64) * 7.5;
                        s.client.global_chain.pickup_params.insert("sourceQ".into(), v);
                        s.proto.set_global_chain_param("pickup.sourceQ", json!(v));
                    },
                    |s, v| {
                        let c = v.clamp(0.5, 8.0);
                        s.client.global_chain.pickup_params.insert("sourceQ".into(), c);
                        s.proto.set_global_chain_param("pickup.sourceQ", json!(c));
                    },
                ))
                .child(rotary_knob_editable(
                    s,
                    "il/pm/tgtf",
                    theme,
                    26.0,
                    ((f_tgt - 1000.0) / 8000.0).clamp(0.0, 1.0) as f32,
                    0.45,
                    tr("app.tgtHz"),
                    &format!("{f_tgt:.0}"),
                    format!("{f_tgt:.0}"),
                    None,
                    |s, n| {
                        let v = 1000.0 + (n as f64) * 8000.0;
                        s.client.global_chain.pickup_params.insert("targetResonance".into(), v);
                        s.proto.set_global_chain_param("pickup.targetResonance", json!(v));
                    },
                    |s, v| {
                        let c = v.clamp(1000.0, 9000.0);
                        s.client.global_chain.pickup_params.insert("targetResonance".into(), c);
                        s.proto.set_global_chain_param("pickup.targetResonance", json!(c));
                    },
                ))
                .child(rotary_knob_editable(
                    s,
                    "il/pm/tgtq",
                    theme,
                    26.0,
                    ((q_tgt - 0.5) / 7.5).clamp(0.0, 1.0) as f32,
                    0.28,
                    tr("app.tgtQ"),
                    &format!("{q_tgt:.1}"),
                    format!("{q_tgt:.2}"),
                    None,
                    |s, n| {
                        let v = 0.5 + (n as f64) * 7.5;
                        s.client.global_chain.pickup_params.insert("targetQ".into(), v);
                        s.proto.set_global_chain_param("pickup.targetQ", json!(v));
                    },
                    |s, v| {
                        let c = v.clamp(0.5, 8.0);
                        s.client.global_chain.pickup_params.insert("targetQ".into(), c);
                        s.proto.set_global_chain_param("pickup.targetQ", json!(c));
                    },
                )),
        );
    }

    // My Guitars (saved Pickup Match user effect presets — matches pickupMatchGlobal.ts)
    let saved_guitars: Vec<crate::model::EffectPresetInfo> = pm_info
        .map(|e| {
            e.presets
                .iter()
                .filter(|p| p.source == "user" || p.source == "custom")
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let mut guitar_sec = col()
        .w_full()
        .gap(5.0)
        .pt(4.0)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            text(tr_upper("common.myGuitars"))
                .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                .color(theme.modal_text_muted()),
        );

    for g in &saved_guitars {
        let g_params = g.parameters.clone();
        let g_id = g.id.clone();
        let g_name = g.name.clone();
        let g_name_del = g.name.clone();
        guitar_sec = guitar_sec.child(
            row()
                .key(format!("il/pm/g/{}", g.id))
                .w_full()
                .px(8.0)
                .py(4.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    for (k, v) in &g_params {
                        s.client.global_chain.pickup_params.insert(k.clone(), *v);
                        s.proto.set_global_chain_param(&format!("pickup.{k}"), json!(*v));
                    }

                    s.client.set_toast(tr_args("app.loadedGuitar", &[("gName", &g_name)]));
                })
                .child(
                    text(g.name.as_str())
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    &format!("il/pm/gdel/{}", g.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-trash"),
                    None,
                    Some(20.0),
                    20.0,
                    10.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("app.deleteSavedGuitar"),
                            tr_args("common.deleteLayoutThisCannotBe", &[("name", &g_name_del)]),
                            tr("common.delete"),
                            crate::app_state::ConfirmAction::DeleteEffectPreset(
                                crate::model_ext::GUID_PICKUP_MATCH.to_string(),
                                g_id.clone(),
                            ),
                        );
                    },
                )),
        );
    }

    guitar_sec = guitar_sec.child(
        row()
            .w_full()
            .gap(5.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(26.0)
                    .px(7.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.pickup_guitar_name, theme.ui_font(10.5, 400.0))
                            .single_line()
                            .label(tr("app.guitarName"))
                            .help(tr("app.guitarName"))
                            .placeholder(tr("pickup.guitarNameEGMy"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.pickup_guitar_name),
                    ),
            )
            .child(skinned_button(
                "il/pm/gsave",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.save")),
                None,
                26.0,
                10.0,
                s.pickup_guitar_name.text.trim().is_empty(),
                |s| {
                    let name = s.pickup_guitar_name.text.trim().to_string();

                    if !name.is_empty() {
                        s.proto.send(
                            "saveEffectPreset",
                            json!({
                                "effectType": crate::model_ext::GUID_PICKUP_MATCH,
                                "name": name,
                                "parameters": s.client.global_chain.pickup_params,
                            }),
                        );
                        s.pickup_guitar_name = crate::text_field::TextEdit::new("");
                        s.client.set_toast(tr_args("app.savedGuitar", &[("name", &name)]));
                    }
                },
            )),
    );
    card = card.child(guitar_sec);

    card
}

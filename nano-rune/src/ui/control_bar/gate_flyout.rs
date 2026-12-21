use super::*;

/// Global Gate Settings + Noise Floor Learn flyout (`gateSettings.ts`).
pub fn build_gate_settings_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let gl = &s.client.ext.gate_learn;
    let listening = gl.state == "listening" && gl.scope == "global";
    let meter_w = s.fit_w(340.0) - 28.0;
    let min_db = -80.0_f64;
    let max_db = 0.0_f64;
    let db_to_x = |db: f64| -> f32 { (((db - min_db) / (max_db - min_db)).clamp(0.0, 1.0) as f32) * meter_w };
    let has_floor =
        gl.scope == "global" && gl.noise_floor_db > -119.0 && (gl.state == "done" || gl.state == "listening");
    let floor_w = if has_floor { db_to_x(gl.noise_floor_db) } else { 0.0 };
    let thr_x = db_to_x(gc.gate_threshold_db);
    let close_x = db_to_x(gc.gate_threshold_db - gc.gate_hysteresis_db.abs());
    let live_w = if listening { db_to_x(gl.level_db) } else { 0.0 };
    let prog_w = if listening {
        (gl.progress.clamp(0.0, 1.0) as f32) * meter_w
    } else {
        0.0
    };

    let learn_status_msg = if listening {
        tr_args(
            "app.listeningMuteStrings",
            &[("progress", &format!("{:.0}", gl.progress * 100.0))],
        )
    } else if gl.state == "done" && gl.scope == "global" {
        tr_args(
            "app.noiseFloorDbThresholdDb",
            &[
                ("noiseFloorDb", &format!("{:.0}", gl.noise_floor_db)),
                ("thresholdDb", &format!("{:.0}", gl.threshold_db)),
            ],
        )
    } else if gl.state == "failed" && gl.scope == "global" {
        match gl.reason.as_str() {
            "playing" => tr("app.guitarSignalDetectedMuteStrings").to_string(),
            "noSignal" => tr("app.noInputSignalDetected").to_string(),
            "notFound" => tr("app.gateNodeNotFound").to_string(),
            other => tr_args("common.learnFailed", &[("other", &other)]),
        }
    } else {
        tr("app.muteStringsAndClickLearn").to_string()
    };

    let is_swell = gc.gate_mode >= 1;
    // Read Noise Gate parameter specs dynamically from the engine catalog (fallback to NoiseGateEffect.h).
    let gate_spec = |key: &str, fb_min: f64, fb_max: f64, fb_def: f64| -> (f64, f64, f64) {
        s.client
            .find_effect_type(crate::model_ext::GUID_DYNAMICS_GATE)
            .and_then(|e| e.parameters.iter().find(|p| p.key == key))
            .map(|p| (p.min_value, p.max_value, p.default_value))
            .unwrap_or((fb_min, fb_max, fb_def))
    };
    let (swell_min, swell_max, swell_def) = gate_spec("swell", 50.0, 4000.0, 800.0);
    let (thr_min, thr_max, thr_def) = gate_spec("threshold", -80.0, 0.0, -60.0);
    let (att_min, att_max, att_def) = gate_spec("attack", 0.1, 50.0, 1.0);
    let (hold_min, hold_max, hold_def) = gate_spec("hold", 0.0, 500.0, 50.0);
    let (rel_min, rel_max, rel_def) = gate_spec("release", 1.0, 500.0, 50.0);
    let (hyst_min, hyst_max, hyst_def) = gate_spec("hysteresis", 0.0, 24.0, 4.0);
    let (rng_min, rng_max, rng_def) = gate_spec("range", -90.0, 0.0, -90.0);
    let swell_to_norm = |ms: f64| -> f32 {
        let clamped = ms.clamp(swell_min, swell_max);
        ((clamped.ln() - swell_min.ln()) / (swell_max.ln() - swell_min.ln())).clamp(0.0, 1.0) as f32
    };
    let norm_to_swell = move |n: f32| -> f64 {
        (swell_min.ln() + (n.clamp(0.0, 1.0) as f64) * (swell_max.ln() - swell_min.ln()))
            .exp()
            .clamp(swell_min, swell_max)
    };

    let mut meter = el()
        .w(meter_w)
        .h(18.0)
        .radius(6.0)
        .fill(set_alpha(Color::BLACK, 0.28))
        .border(1.0, theme.border())
        .clip_rounded(6.0);

    if has_floor && floor_w > 0.5 {
        meter = meter.child(el().absolute(0.0, 0.0).w(floor_w).h(18.0).fill(argb(0x5AE8A050)));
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
        el().absolute((thr_x - 1.0).clamp(0.0, (meter_w - 2.0).max(0.0)), 0.0)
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
                    .fill(argb(0x80F0F0F8)),
            )
            .child(el().absolute(0.0, 16.0).w(prog_w).h(2.0).fill(theme.text()));
    }

    let card = col()
        .key("gate-fly/card")
        .w(s.fit_w(340.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("common.noiseGate"))
                        .font(theme.title_font(13.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(toggle_switch("gf/on", theme, gc.gate_enabled, true, |s| {
                    s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                    let on = s.client.global_chain.gate_enabled;
                    s.proto.set_global_chain_param("gate.enabled", json!(on));
                })),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(meter)
                .child(
                    row()
                        .w_full()
                        .child(
                            text("−80 dB")
                                .font(theme.ui_font(9.0, 500.0))
                                .color(theme.modal_text_muted()),
                        )
                        .child(spacer())
                        .child(
                            text("0 dB")
                                .font(theme.ui_font(9.0, 500.0))
                                .color(theme.modal_text_muted()),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .pt(2.0)
                        .child(skinned_button(
                            "gf/learn",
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
                                if listening {
                                    s.proto.gate_learn("cancel", "global", "global_gate");
                                } else {
                                    if !s.client.global_chain.gate_enabled {
                                        s.client.global_chain.gate_enabled = true;
                                        s.proto.set_global_chain_param("gate.enabled", json!(true));
                                    }

                                    s.proto.gate_learn("start", "global", "global_gate");
                                }
                            },
                        ))
                        .child(
                            text(learn_status_msg)
                                .font(theme.ui_font(10.5, 500.0))
                                .color(if gl.state == "failed" && gl.scope == "global" {
                                    theme.error()
                                } else {
                                    theme.modal_text_secondary()
                                })
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    col()
                        .gap(4.0)
                        .child(
                            text(tr_upper("common.mode"))
                                .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                                .color(theme.modal_text_muted()),
                        )
                        .child(segmented(
                            "gf/mode",
                            theme,
                            &[tr("common.gate2").to_string(), tr("app.swell").to_string()],
                            Some(if is_swell { 1 } else { 0 }),
                            26.0,
                            |s, idx| {
                                let m = if idx == 1 { 1 } else { 0 };
                                s.client.global_chain.gate_mode = m;
                                s.proto.set_global_chain_param("gate.mode", json!(m));
                            },
                        )),
                )
                .child(spacer())
                .child(
                    rotary_knob_editable(
                        s,
                        "gf/swell",
                        theme,
                        32.0,
                        swell_to_norm(gc.gate_swell_ms),
                        swell_to_norm(swell_def),
                        tr_upper("app.swell"),
                        &format!("{:.0}ms", gc.gate_swell_ms),
                        format!("{:.0}", gc.gate_swell_ms),
                        None,
                        move |s, norm| {
                            let ms = norm_to_swell(norm).round();
                            s.client.global_chain.gate_swell_ms = ms;
                            s.proto.set_global_chain_param("gate.swell", json!(ms));
                        },
                        move |s, v| {
                            let ms = v.clamp(swell_min, swell_max).round();
                            s.client.global_chain.gate_swell_ms = ms;
                            s.proto.set_global_chain_param("gate.swell", json!(ms));
                        },
                    )
                    .opacity(if is_swell { 1.0 } else { 0.45 }),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_around()
                .child(rotary_knob_editable(
                    s,
                    "gf/thresh",
                    theme,
                    34.0,
                    ((gc.gate_threshold_db - thr_min) / (thr_max - thr_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    ((thr_def - thr_min) / (thr_max - thr_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    tr_upper("app.threshold2"),
                    &format!("{:.0} dB", gc.gate_threshold_db),
                    format!("{:.0}", gc.gate_threshold_db),
                    None,
                    move |s, norm| {
                        let db = (thr_min + (norm as f64) * (thr_max - thr_min)).clamp(thr_min, thr_max);
                        s.client.global_chain.gate_threshold_db = db;
                        s.proto.set_global_chain_param("gate.threshold", json!(db));
                    },
                    move |s, v| {
                        let db = v.clamp(thr_min, thr_max);
                        s.client.global_chain.gate_threshold_db = db;
                        s.proto.set_global_chain_param("gate.threshold", json!(db));
                    },
                ))
                .child(
                    rotary_knob_editable(
                        s,
                        "gf/attack",
                        theme,
                        32.0,
                        ((gc.gate_attack_ms - att_min) / (att_max - att_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                        ((att_def - att_min) / (att_max - att_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                        tr("app.attack"),
                        &format!("{:.1}ms", gc.gate_attack_ms),
                        format!("{:.1}", gc.gate_attack_ms),
                        None,
                        move |s, norm| {
                            let ms = (att_min + (norm as f64) * (att_max - att_min)).clamp(att_min, att_max);
                            s.client.global_chain.gate_attack_ms = ms;
                            s.proto.set_global_chain_param("gate.attack", json!(ms));
                        },
                        move |s, v| {
                            let ms = v.clamp(att_min, att_max);
                            s.client.global_chain.gate_attack_ms = ms;
                            s.proto.set_global_chain_param("gate.attack", json!(ms));
                        },
                    )
                    .opacity(if is_swell { 0.45 } else { 1.0 }),
                )
                .child(rotary_knob_editable(
                    s,
                    "gf/hold",
                    theme,
                    32.0,
                    ((gc.gate_hold_ms - hold_min) / (hold_max - hold_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    ((hold_def - hold_min) / (hold_max - hold_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    tr("app.hold"),
                    &format!("{:.0}ms", gc.gate_hold_ms),
                    format!("{:.0}", gc.gate_hold_ms),
                    None,
                    move |s, norm| {
                        let ms = (hold_min + (norm as f64) * (hold_max - hold_min)).clamp(hold_min, hold_max);
                        s.client.global_chain.gate_hold_ms = ms;
                        s.proto.set_global_chain_param("gate.hold", json!(ms));
                    },
                    move |s, v| {
                        let ms = v.clamp(hold_min, hold_max);
                        s.client.global_chain.gate_hold_ms = ms;
                        s.proto.set_global_chain_param("gate.hold", json!(ms));
                    },
                ))
                .child(rotary_knob_editable(
                    s,
                    "gf/rel",
                    theme,
                    32.0,
                    ((gc.gate_release_ms - rel_min) / (rel_max - rel_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    ((rel_def - rel_min) / (rel_max - rel_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                    tr_upper("app.release"),
                    &format!("{:.0}ms", gc.gate_release_ms),
                    format!("{:.0}", gc.gate_release_ms),
                    None,
                    move |s, norm| {
                        let ms = (rel_min + (norm as f64) * (rel_max - rel_min)).clamp(rel_min, rel_max);
                        s.client.global_chain.gate_release_ms = ms;
                        s.proto.set_global_chain_param("gate.release", json!(ms));
                    },
                    move |s, v| {
                        let ms = v.clamp(rel_min, rel_max);
                        s.client.global_chain.gate_release_ms = ms;
                        s.proto.set_global_chain_param("gate.release", json!(ms));
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .pt(4.0)
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(
                    text(tr_upper("common.advanced"))
                        .font(theme.ui_font(8.5, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .justify_around()
                        .center_y()
                        .child(rotary_knob_editable(
                            s,
                            "gf/hyst",
                            theme,
                            30.0,
                            ((gc.gate_hysteresis_db - hyst_min) / (hyst_max - hyst_min).max(1e-6)).clamp(0.0, 1.0)
                                as f32,
                            ((hyst_def - hyst_min) / (hyst_max - hyst_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                            tr("app.hysteresis"),
                            &format!("{:.1}dB", gc.gate_hysteresis_db),
                            format!("{:.1}", gc.gate_hysteresis_db),
                            None,
                            move |s, norm| {
                                let db = (hyst_min + (norm as f64) * (hyst_max - hyst_min)).clamp(hyst_min, hyst_max);
                                s.client.global_chain.gate_hysteresis_db = db;
                                s.proto.set_global_chain_param("gate.hysteresis", json!(db));
                            },
                            move |s, v| {
                                let db = v.clamp(hyst_min, hyst_max);
                                s.client.global_chain.gate_hysteresis_db = db;
                                s.proto.set_global_chain_param("gate.hysteresis", json!(db));
                            },
                        ))
                        .child(rotary_knob_editable(
                            s,
                            "gf/range",
                            theme,
                            30.0,
                            ((gc.gate_range_db - rng_min) / (rng_max - rng_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                            ((rng_def - rng_min) / (rng_max - rng_min).max(1e-6)).clamp(0.0, 1.0) as f32,
                            tr("app.range"),
                            &format!("{:.0}dB", gc.gate_range_db),
                            format!("{:.0}", gc.gate_range_db),
                            None,
                            move |s, norm| {
                                let db = (rng_min + (norm as f64) * (rng_max - rng_min)).clamp(rng_min, rng_max);
                                s.client.global_chain.gate_range_db = db;
                                s.proto.set_global_chain_param("gate.range", json!(db));
                            },
                            move |s, v| {
                                let db = v.clamp(rng_min, rng_max);
                                s.client.global_chain.gate_range_db = db;
                                s.proto.set_global_chain_param("gate.range", json!(db));
                            },
                        ))
                        .child(
                            col()
                                .items_center()
                                .gap(4.0)
                                .child(
                                    text(tr("app.stereoLink"))
                                        .font(theme.ui_font(8.5, 700.0))
                                        .color(theme.modal_text_muted()),
                                )
                                .child(toggle_switch("gf/slink", theme, gc.gate_stereo_link, false, |s| {
                                    let next = !s.client.global_chain.gate_stereo_link;
                                    s.client.global_chain.gate_stereo_link = next;
                                    s.proto.set_global_chain_param("gate.stereoLink", json!(next));
                                })),
                        ),
                ),
        )
        .child(row().w_full().justify_end().pt(2.0).child(skinned_button(
            "gf/reset",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(tr("settings.resetToDefaults")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                let gc = &mut s.client.global_chain;
                gc.gate_threshold_db = -60.0;
                gc.gate_attack_ms = 1.0;
                gc.gate_hold_ms = 50.0;
                gc.gate_release_ms = 50.0;
                gc.gate_hysteresis_db = 4.0;
                gc.gate_range_db = -80.0;
                gc.gate_stereo_link = true;
                gc.gate_mode = 0;
                gc.gate_swell_ms = 800.0;
                s.proto.set_global_chain_param("gate.threshold", json!(-60.0));
                s.proto.set_global_chain_param("gate.attack", json!(1.0));
                s.proto.set_global_chain_param("gate.hold", json!(50.0));
                s.proto.set_global_chain_param("gate.release", json!(50.0));
                s.proto.set_global_chain_param("gate.hysteresis", json!(4.0));
                s.proto.set_global_chain_param("gate.range", json!(-80.0));
                s.proto.set_global_chain_param("gate.stereoLink", json!(true));
                s.proto.set_global_chain_param("gate.mode", json!(0));
                s.proto.set_global_chain_param("gate.swell", json!(800.0));
            },
        )));

    let (ax, ay) = anchored_popover_pos(s, "anchor/gate-cfg", 344.0, 380.0, false, 112.0, 152.0);
    el().key("gate-fly/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.gate_settings_flyout_open = false)
        .child(card.absolute(ax, ay))
}

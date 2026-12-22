use super::*;

pub(super) fn build_gate_learn_panel(s: &AppState, node: &GraphNode, theme: &Theme, is_multiband: bool) -> El {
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

            if let Some(fdb) = floor_db
                && fdb > min_db
            {
                let fw = (((fdb - min_db) / span).clamp(0.0, 1.0) as f32) * meter_w;
                meter = meter.child(
                    el().absolute(0.0, 0.0)
                        .w(fw)
                        .h(14.0)
                        .fill(crate::theme::argb(0x5AE8A050)),
                );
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

pub(super) fn build_multiband_plot(s: &AppState, node: &GraphNode, theme: &Theme, is_dist: bool) -> El {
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
        // Keep guide lines strictly below the top band-name strip (`y = 6..24`) so labels are never struck through.
        let top_guard = 28.0_f32;
        let plot_span = (h - top_guard - 10.0).max(20.0);
        let ny = if is_dist {
            let norm_drv = (val / 36.0).clamp(0.0, 1.0) as f32;
            top_guard + (1.0 - norm_drv) * plot_span
        } else {
            let norm_thr = ((-val).clamp(0.0, 60.0) / 60.0) as f32;
            top_guard + norm_thr * plot_span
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

        // Per-band bottom IN/OUT level strip (A3-24)
        let in_db: f64 = s.client.ext.multiband_bands.get(i).map_or(-60.0, |b| b.level_db);
        let gr_db: f64 = s.client.ext.multiband_bands.get(i).map_or(0.0, |b| b.gr_db.abs());
        let out_db: f64 = (in_db - gr_db).max(-60.0);
        let in_frac = ((in_db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
        let out_frac = ((out_db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
        let strip_w = (bw - 12.0).max(12.0);
        stage = stage.child(
            col()
                .absolute(bx0 + 6.0, h - 12.0)
                .w(strip_w)
                .gap(2.0)
                .child(
                    el().w(strip_w)
                        .h(3.0)
                        .radius(1.5)
                        .fill(set_alpha(theme.text(), 0.12))
                        .child(el().w(strip_w * in_frac).h(3.0).radius(1.5).fill(theme.info_col())),
                )
                .child(
                    el().w(strip_w)
                        .h(3.0)
                        .radius(1.5)
                        .fill(set_alpha(theme.text(), 0.12))
                        .child(el().w(strip_w * out_frac).h(3.0).radius(1.5).fill(band_cols[i])),
                ),
        );
    }

    // Per-split crossover bounds & 1/3-octave minimum separation (1.26x)
    let split_specs: [(&str, f64, f64, f64); 3] = [
        ("crossover1", x1_hz, 40.0, (x2_hz / 1.26).clamp(40.0, 1000.0)),
        (
            "crossover2",
            x2_hz,
            (x1_hz * 1.26).max(150.0),
            (x3_hz / 1.26).clamp(150.0, 5000.0),
        ),
        ("crossover3", x3_hz, (x2_hz * 1.26).max(600.0), 12000.0),
    ];

    let fmt_xo = |hz: f64| -> String {
        if hz >= 1000.0 {
            format!("{:.1}k", hz / 1000.0)
        } else {
            format!("{:.0}", hz.round())
        }
    };

    for (idx, (key, hz, lo_hz, hi_hz)) in split_specs.into_iter().enumerate() {
        let cx = f2x(hz);
        let nid = node.id.clone();
        let xo_lbl = fmt_xo(hz);
        stage = stage.child(
            el().key(format!("mb/xo/{}/{idx}", node.id))
                .absolute((cx - 18.0).clamp(0.0, (w - 36.0).max(0.0)), 0.0)
                .w(36.0)
                .h(h)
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
                .child(el().absolute(17.0, 0.0).w(2.0).h(h).fill(set_alpha(theme.text(), 0.55)))
                .child(
                    el().absolute(1.0, (h * 0.5 - 9.0).max(26.0))
                        .w(34.0)
                        .h(18.0)
                        .center()
                        .radius(4.0)
                        .fill(theme.elevated())
                        .border(1.0, theme.accent())
                        .child(text(xo_lbl).font(theme.ui_font(8.5, 700.0)).color(theme.text())),
                ),
        );
    }

    let legend_dot = |col_dot: Color, lbl: &str| {
        row()
            .gap(4.0)
            .center_y()
            .child(el().size(6.0, 6.0).radius(3.0).fill(col_dot))
            .child(text(lbl).font(theme.ui_font(8.5, 700.0)).color(theme.text_muted()))
    };
    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("effects.bands"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_secondary()),
                )
                .child(legend_dot(theme.info_col(), tr_upper("common.in")))
                .child(legend_dot(theme.accent(), tr_upper("common.out")))
                .child(legend_dot(
                    theme.warning(),
                    if is_dist {
                        tr_upper("effects.drive")
                    } else {
                        tr_upper("effects.reduction")
                    },
                ))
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

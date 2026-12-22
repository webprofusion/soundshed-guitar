use super::*;

pub(super) fn spectrogram_heat_color(t: f32) -> Color {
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

pub(super) fn build_signal_analyzer_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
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
            let bins = frame.len().clamp(1, 32);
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
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("customEffects.signalAnalyzerMetrics"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_secondary()),
                )
                .child(spacer())
                .children((!has).then(|| {
                    text(tr("effects.waitingForLiveAnalyzerData"))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_muted())
                })),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(tile(tr_upper("common.peakDbfs"), num(format!("{:.1}", az.peak_dbfs))))
                .child(tile(tr_upper("common.rmsDbfs"), num(format!("{:.1}", az.rms_dbfs))))
                .child(tile(
                    tr("customEffects.peakFs"),
                    num(format!("{:.1}%", az.peak_percent)),
                ))
                .child(tile(tr("customEffects.rmsFs"), num(format!("{:.1}%", az.rms_percent))))
                .child(tile(tr_upper("common.rmsDbu"), num(format!("{:.1}", az.rms_dbu))))
                .child(tile(tr_upper("common.rmsDbv"), num(format!("{:.1}", az.rms_dbv)))),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(tile(tr_upper("common.rmsVrms"), num(format!("{:.3} V", az.rms_volts))))
                .child(tile(tr_upper("common.momentaryLufs"), mom_str))
                .child(tile(tr_upper("effects.shortTermLufs"), st_str))
                .child(tile(tr_upper("common.integratedLufs"), int_str))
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

pub(super) fn build_spatial_3d_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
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
            let trad = taz.to_radians();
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
                .min_w(0.0)
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(tr_upper("effects.sourcePosition"))
                                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                                .color(theme.text_secondary()),
                        )
                        .child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(set_alpha(theme.text(), 0.08))
                                .child(
                                    text(if speaker_mode {
                                        tr("customEffects.3dSpatialRadarSpeakers")
                                    } else {
                                        tr("effects.bestOnHeadphones")
                                    })
                                    .font(theme.ui_font(9.0, 600.0))
                                    .color(theme.text_muted()),
                                ),
                        ),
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
                )
                .child(
                    text(tr("effects.dragTheRadarToPan"))
                        .font(theme.ui_font(10.0, 400.0))
                        .color(theme.text_muted())
                        .w_full()
                        .wrap(),
                ),
        );
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

// ── 8. Mixer Dynamic Input Channel Strips (`mixerInput.ts`, `mixer-inputs.css`) ─

use super::*;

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
        let match_suffix = if match_pct < 0 {
            tr("effects.cancellingSuffix")
        } else {
            ""
        };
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
                                        if let Some(k) = s.editing_knob.take()
                                            && let Ok(v) =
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
                                    })
                                    .on_focus_lost(move |s: &mut AppState, _tx| {
                                        if let Some(k) = s.editing_knob.take()
                                            && let Ok(v) =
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

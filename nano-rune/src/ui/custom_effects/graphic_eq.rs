use super::*;

pub(super) const GRAPHIC_EQ_DEFAULTS: [f64; 10] =
    [31.0, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

pub(super) fn build_graphic_eq_rack(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let band_count = info
        .find_param("bandCount")
        .map(|p| node.param("bandCount", p.default_value).round().clamp(1.0, 10.0) as usize)
        .unwrap_or(10);

    // Collect active & enabled bands (matching WebView panel.ts lines 372-386)
    let mut active_bands: Vec<(usize, EffectParamInfo, f64, f64)> = Vec::new();

    for idx in 0..band_count {
        let num = idx + 1;
        let en_key = format!("band{num}Enabled");
        let enabled = info
            .find_param(&en_key)
            .map(|p| node.param(&p.key, p.default_value) >= 0.5)
            .unwrap_or(true);

        if !enabled {
            continue;
        }

        let gain_key = format!("band{num}Gain");
        let freq_key = format!("band{num}Freq");
        let Some(gain_param) = info.find_param(&gain_key).cloned() else {
            continue;
        };
        let default_freq = GRAPHIC_EQ_DEFAULTS.get(idx).copied().unwrap_or(1000.0);
        let freq = node.param(
            &freq_key,
            info.find_param(&freq_key)
                .map(|p| p.default_value)
                .unwrap_or(default_freq),
        );
        let gain = node.param(&gain_param.key, gain_param.default_value);
        active_bands.push((num, gain_param, freq, gain));
    }

    let nid_rst = node.id.clone();
    let reset_keys: Vec<String> = (1..=band_count).map(|n| format!("band{n}Gain")).collect();

    // Unified backdrop canvas behind the sliders (matching WebView .graphic-eq-curve-canvas):
    // draws subtle grid, live spectrum, and combined EQ response curve anchored to the slider columns.
    let card_w = s.dynamic_widths.get("geq_card").copied().unwrap_or(680.0).max(260.0);
    let card_h = 228.0_f32;
    let pad_x = 16.0_f32;
    let pad_y = 24.0_f32;
    let inner_w = (card_w - pad_x * 2.0).max(40.0);
    let inner_h = (card_h - pad_y * 2.0).max(40.0);
    let zero_y = pad_y + inner_h * 0.5;
    let db_to_y = |db: f64| -> f32 {
        let t = ((18.0 - db.clamp(-18.0, 18.0)) / 36.0).clamp(0.0, 1.0) as f32;
        pad_y + t * inner_h
    };

    let mut sh = Shape::new().view_box(card_w, card_h);

    for db in [-12.0, 0.0, 12.0] {
        let y = db_to_y(db);
        let col = if db == 0.0 {
            set_alpha(theme.text_muted(), 0.28)
        } else {
            set_alpha(theme.plot_grid(), 0.6)
        };
        sh = sh.line([0.0, y], [card_w, y], 1.0, LineCap::Butt, col);
    }

    // Anchor x-positions directly to the evenly spaced band columns
    let nb = active_bands.len().max(1);
    let col_step = inner_w / (nb as f32);
    let anchors: Vec<(f64, f32)> = active_bands
        .iter()
        .enumerate()
        .map(|(i, (_, _, f, _))| (*f, pad_x + (i as f32 + 0.5) * col_step))
        .collect();
    let freq_to_anchored_x = |freq: f64| -> f32 {
        if anchors.is_empty() {
            return pad_x;
        }

        if anchors.len() == 1 || freq <= anchors[0].0 {
            return anchors[0].1;
        }

        if freq >= anchors.last().unwrap().0 {
            return anchors.last().unwrap().1;
        }

        let lf = freq.max(1.0).ln();

        for win in anchors.windows(2) {
            if freq <= win[1].0 {
                let l0 = win[0].0.max(1.0).ln();
                let l1 = win[1].0.max(1.0).ln();
                let t = ((lf - l0) / (l1 - l0).max(1e-6)).clamp(0.0, 1.0) as f32;
                return win[0].1 + t * (win[1].1 - win[0].1);
            }
        }

        anchors.last().unwrap().1
    };

    // Subtle live spectrum behind the sliders
    if s.client.spectrum_bins.len() >= 8 {
        let n = s.client.spectrum_bins.len();
        let bottom = card_h - 8.0;
        let mut spec_top = Vec::with_capacity(n);

        for (i, &db) in s.client.spectrum_bins.iter().enumerate() {
            let x = if let Some(&f) = s.client.spectrum_freqs.get(i) {
                freq_to_anchored_x(f)
            } else {
                pad_x + (i as f32 / (n - 1) as f32) * inner_w
            };
            let norm = ((db + 90.0) / 84.0).clamp(0.0, 1.0) as f32;
            spec_top.push([x, bottom - norm * (card_h - 24.0)]);
        }

        if spec_top.len() >= 2 {
            let mut poly = Vec::with_capacity(spec_top.len() + 2);
            poly.push([spec_top[0][0], bottom]);
            poly.extend_from_slice(&spec_top);
            poly.push([spec_top.last().unwrap()[0], bottom]);
            sh = sh.fill(poly, set_alpha(theme.plot_spectrum_top(), 0.22));
            sh = sh.stroke(spec_top, 1.0, set_alpha(theme.plot_spectrum_line(), 0.45));
        }
    }

    // Response curve across the anchored slider axis
    let samples = 112usize;
    let mut curve_pts: Vec<[f32; 2]> = Vec::with_capacity(samples);

    if let Some(rc) = s
        .client
        .response_curve
        .as_ref()
        .filter(|rc| rc.node_id == node.id && rc.freqs_hz.len() >= 8)
    {
        for (&f, &db) in rc.freqs_hz.iter().zip(rc.mags_db.iter()) {
            if (20.0..=20000.0).contains(&f) {
                curve_pts.push([freq_to_anchored_x(f), db_to_y(db)]);
            }
        }
    } else if !anchors.is_empty() {
        let f_lo = anchors.first().map(|a| a.0).unwrap_or(31.0).max(20.0);
        let f_hi = anchors.last().map(|a| a.0).unwrap_or(16000.0).min(20000.0);

        for i in 0..samples {
            let t = i as f64 / (samples - 1) as f64;
            let f = (f_lo.ln() + t * (f_hi.ln() - f_lo.ln())).exp();
            let mut db = 0.0;

            for (_, _, fc, g) in &active_bands {
                if g.abs() < 0.01 {
                    continue;
                }

                let oct = (f / fc.max(10.0)).log2();
                db += g / (1.0 + (2.0 * oct / 0.72).powi(2));
            }

            curve_pts.push([freq_to_anchored_x(f), db_to_y(db)]);
        }
    }

    if curve_pts.len() >= 2 {
        let mut fill_poly = Vec::with_capacity(curve_pts.len() + 2);
        fill_poly.push([curve_pts[0][0], zero_y]);
        fill_poly.extend_from_slice(&curve_pts);
        fill_poly.push([curve_pts.last().unwrap()[0], zero_y]);
        sh = sh.fill(fill_poly, set_alpha(theme.plot_curve(), 0.14));
        sh = sh.stroke(curve_pts, 1.8, set_alpha(theme.plot_curve(), 0.65));
    }

    let band_freqs: Vec<f64> = active_bands.iter().map(|(_, _, f, _)| *f).collect();
    let mut sliders = row().w_full().gap(6.0);

    for (bi, (num, p, freq, val)) in active_bands.into_iter().enumerate() {
        let norm = norm_from_value(&p, val) as f32;
        let track_h = 132.0_f32;
        let fill_y = (1.0 - norm) * track_h;
        let mid_y = track_h * 0.5;
        let nid_drag = node.id.clone();
        let nid_dbl = node.id.clone();
        let p_drag = p.clone();
        let pk_dbl = p.key.clone();
        let def_dbl = p.default_value;
        let freq_key = format!("band{num}Freq");
        let freq_param_opt = info.find_param(&freq_key).cloned();

        let freq_lbl = if freq >= 1000.0 {
            let khz = freq / 1000.0;

            if (khz - khz.round()).abs() < 0.05 {
                format!("{:.0}k", khz)
            } else {
                format!("{:.1}k", khz)
            }
        } else {
            format!("{:.0}", freq.round())
        };

        let nid_w = node.id.clone();
        let p_w = p.clone();
        let fader_key = format!("geq/fader/{}/{}", node.id, p.key);
        let fader_key_w = fader_key.clone();
        let fader = with_midi_learn(
            el().key(fader_key)
                .w(28.0)
                .h(track_h)
                .cursor(Cursor::ResizeNs)
                .help(tr_args(
                    "customEffects.hzDbDragShiftFine",
                    &[("freq", &format!("{:.0}", freq)), ("val", &format!("{:+.1}", val))],
                ))
                .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        if d.clicks >= 2 {
                            s.proto.set_node_param(&mut s.client, &nid_dbl, &pk_dbl, def_dbl);
                            s.request_response_if_needed();
                            d.data = -1.0;
                        } else {
                            d.data = norm;
                        }
                    }
                    Phase::Move => {
                        if d.data < 0.0 {
                            return;
                        }

                        let fine = tx.mods().shift || d.press_mods().shift;
                        let denom = if fine { track_h * 5.0 } else { track_h };
                        let t = (d.data - d.dy / denom).clamp(0.0, 1.0) as f64;
                        let v = value_from_norm(&p_drag, t);
                        s.proto.set_node_param(&mut s.client, &nid_drag, &p_drag.key, v);
                        s.request_response_if_needed();
                    }
                    Phase::Up => {}
                })
                .on_wheel(move |s: &mut AppState, w: rune::WheelEvent, _tx: &mut Tx| {
                    let live_norm = s
                        .client
                        .active_preset
                        .as_ref()
                        .and_then(|pr| pr.graph.find_node(&nid_w))
                        .and_then(|n| n.params.get(&p_w.key).copied())
                        .map(|v| norm_from_value(&p_w, v) as f32)
                        .unwrap_or(norm);

                    if let Some(next_t) = crate::ui::widgets::wheel_target(s, &fader_key_w, live_norm, &w) {
                        let v = value_from_norm(&p_w, next_t as f64);
                        s.proto.set_node_param(&mut s.client, &nid_w, &p_w.key, v);
                        s.request_response_if_needed();
                        true
                    } else {
                        false
                    }
                })
                // Rail groove
                .child(
                    el().absolute(11.0, 0.0)
                        .w(6.0)
                        .h(track_h)
                        .radius(3.0)
                        .fill(theme.input())
                        .border(1.0, set_alpha(theme.text(), 0.14)),
                )
                // Center 0 dB tick
                .child(
                    el().absolute(4.0, mid_y - 0.5)
                        .w(20.0)
                        .h(1.0)
                        .fill(set_alpha(theme.text(), 0.25)),
                )
                // Active fill from center
                .child(
                    el().absolute(12.0, fill_y.min(mid_y))
                        .w(4.0)
                        .h((fill_y - mid_y).abs().max(2.0))
                        .radius(2.0)
                        .fill(theme.accent()),
                )
                // Thumb cap
                .child(
                    el().absolute(5.0, (fill_y - 6.0).clamp(0.0, track_h - 12.0))
                        .w(18.0)
                        .h(12.0)
                        .radius(3.0)
                        .fill(theme.elevated())
                        .border(1.5, theme.accent()),
                ),
            crate::ui::widgets::node_param_midi_target(s, &node.id, &p.key),
            tr_args("customEffects.graphicEqHz", &[("freq", &format!("{:.0}", freq))]),
        );

        let gain_edit_key = format!("geq/g/{}/{}", node.id, p.key);
        let gain_el = if s.editing_knob.as_ref().is_some_and(|e| e.key == gain_edit_key) {
            let ed = &s.editing_knob.as_ref().unwrap().edit;
            let nid_s = node.id.clone();
            let nid_b = node.id.clone();
            let pk_s = p.key.clone();
            let pk_b = p.key.clone();
            let (lo, hi) = (p.min_value, p.max_value);
            el().key(format!("{gain_edit_key}/ed"))
                .w(46.0)
                .h(18.0)
                .px(3.0)
                .center()
                .radius(3.0)
                .fill(theme.input())
                .border(1.0, theme.accent())
                .child(
                    text_input(ed, theme.ui_font(9.5, 700.0))
                        .single_line()
                        .label(tr("customEffects.bandGainDb"))
                        .color(theme.text())
                        .w(40.0)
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
                                && let Ok(v) = k.edit.text.trim().trim_end_matches("dB").trim().parse::<f64>()
                                && v.is_finite()
                            {
                                s.proto.set_node_param(&mut s.client, &nid_s, &pk_s, v.clamp(lo, hi));
                                s.request_response_if_needed();
                            }
                        })
                        .on_focus_lost(move |s: &mut AppState, _tx| {
                            if let Some(k) = s.editing_knob.take()
                                && let Ok(v) = k.edit.text.trim().trim_end_matches("dB").trim().parse::<f64>()
                                && v.is_finite()
                            {
                                s.proto.set_node_param(&mut s.client, &nid_b, &pk_b, v.clamp(lo, hi));
                                s.request_response_if_needed();
                            }
                        }),
                )
        } else {
            let raw_g = format!("{val:.1}");
            el().key(gain_edit_key.clone())
                .w(44.0)
                .h(16.0)
                .center()
                .radius(3.0)
                .hover_fill(set_alpha(theme.text(), 0.08))
                .cursor(Cursor::Text)
                .help(tr("customEffects.clickToTypeGainDb"))
                .on_press(move |s: &mut AppState| {
                    s.editing_knob = Some(crate::app_state::KnobValueEdit {
                        key: gain_edit_key.clone(),
                        edit: crate::text_field::TextEdit::new(&raw_g),
                    });
                })
                .child(
                    text(format!("{val:+.1}"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.text_secondary()),
                )
        };

        let freq_el = if let Some(fp) = freq_param_opt {
            let fk = format!("geq/f/{}/{}", node.id, fp.key);

            if s.editing_knob.as_ref().is_some_and(|e| e.key == fk) {
                let ed = &s.editing_knob.as_ref().unwrap().edit;
                let nid_s = node.id.clone();
                let nid_b = node.id.clone();
                let pk_s = fp.key.clone();
                let pk_b = fp.key.clone();
                let prev_lo = if bi > 0 {
                    (band_freqs[bi - 1] + 1.0).max(fp.min_value)
                } else {
                    fp.min_value
                };
                let next_hi = if bi + 1 < band_freqs.len() {
                    (band_freqs[bi + 1] - 1.0).min(fp.max_value)
                } else {
                    fp.max_value
                };
                let (lo, hi) = (prev_lo, next_hi.max(prev_lo));
                let parse_hz = |txt: &str| -> Option<f64> {
                    let t = txt.trim().to_lowercase();
                    let t = t.trim_end_matches("hz").trim();

                    let parsed = if let Some(k) = t.strip_suffix('k') {
                        k.trim().parse::<f64>().ok().map(|v| v * 1000.0)
                    } else {
                        t.parse::<f64>().ok()
                    };
                    parsed.filter(|v| v.is_finite())
                };
                el().key(format!("{fk}/ed"))
                    .w(48.0)
                    .h(18.0)
                    .px(3.0)
                    .center()
                    .radius(3.0)
                    .fill(theme.input())
                    .border(1.0, theme.accent())
                    .child(
                        text_input(ed, theme.ui_font(9.5, 600.0))
                            .single_line()
                            .label(tr("customEffects.bandFrequencyHz"))
                            .color(theme.text())
                            .w(42.0)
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
                                    && let Some(v) = parse_hz(&k.edit.text)
                                {
                                    s.proto.set_node_param(&mut s.client, &nid_s, &pk_s, v.clamp(lo, hi));
                                    s.request_response_if_needed();
                                }
                            })
                            .on_focus_lost(move |s: &mut AppState, _tx| {
                                if let Some(k) = s.editing_knob.take()
                                    && let Some(v) = parse_hz(&k.edit.text)
                                {
                                    s.proto.set_node_param(&mut s.client, &nid_b, &pk_b, v.clamp(lo, hi));
                                    s.request_response_if_needed();
                                }
                            }),
                    )
            } else {
                let raw_f = format!("{:.0}", freq.round());
                el().key(fk.clone())
                    .px(3.0)
                    .py(1.0)
                    .radius(3.0)
                    .hover_fill(set_alpha(theme.text(), 0.08))
                    .cursor(Cursor::Text)
                    .help(tr("customEffects.clickToTypeBandFrequency"))
                    .on_press(move |s: &mut AppState| {
                        s.editing_knob = Some(crate::app_state::KnobValueEdit {
                            key: fk.clone(),
                            edit: crate::text_field::TextEdit::new(&raw_f),
                        });
                    })
                    .child(
                        text(tr_args("common.hz", &[("value", &freq_lbl)]))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(theme.text_secondary()),
                    )
            }
        } else {
            text(tr_args("common.hz", &[("value", &freq_lbl)]))
                .font(theme.ui_font(9.5, 600.0))
                .color(theme.text_secondary())
        };

        let band_col = col()
            .grow(1.0)
            .min_w(0.0)
            .items_center()
            .gap(6.0)
            .child(gain_el)
            .child(fader)
            .child(freq_el);
        sliders = sliders.child(band_col);
    }

    let content = col()
        .w_full()
        .padding(16.0)
        .gap(10.0)
        .child(row().w_full().center_y().child(spacer()).child(skinned_button(
            "geq/reset",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.reset")),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                for k in &reset_keys {
                    s.proto.set_node_param(&mut s.client, &nid_rst, k, 0.0);
                }

                s.request_response_if_needed();
            },
        )))
        .child(sliders);

    let mut card = el()
        .key(format!("geq/card/{}", node.id))
        .w_full()
        .clip_rounded(8.0)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let mw = r[2].max(260.0);

            if (s.dynamic_widths.get("geq_card").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("geq_card".to_string(), mw);
            } else {
                tx.live_only();
            }
        })
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .child(canvas(sh).w_full().h(card_h)),
        )
        .child(content);

    card = apply_control_box(card, &theme.skin.group, None);
    card
}
// ── 3. Simple Cabinet Actions (`cabResponse.ts`) ───────────────────────────────

pub(super) fn build_simple_cab_actions(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let nid = node.id.clone();
    let nt = node.node_type.clone();
    let params = json!(node.params);
    let disp = s.client.node_display_name(node);
    let low_cut = node.param("lowCut", 80.0);
    let high_cut = node.param("highCut", 7500.0);
    let export_name = tr_args(
        "customEffects.hzIr",
        &[
            ("disp", &disp),
            ("lowCut", &format!("{:.0}", low_cut)),
            ("highCut", &format!("{:.0}", high_cut)),
        ],
    );

    let mut bar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(skinned_button(
            "scab/match",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.matchAnIr2")),
            None,
            26.0,
            11.0,
            false,
            move |s| {
                s.close_all_popovers();
                s.client.simple_cab_match_node_id = nid.clone();
                s.resource_picker_for_cab_match = true;
                s.resource_picker_tab = crate::app_state::ResourcePickerTab::Library;
                s.resource_search = crate::text_field::TextEdit::new("");
                s.resource_picker = Some(ResourcePickerState {
                    node_id: nid.clone(),
                    resource_type: "ir".to_string(),
                    resource_index: 0,
                    search: String::new(),
                    category: "cab".to_string(),
                    original_resource_id: String::new(),
                    original_file_path: String::new(),
                });
            },
        ))
        .child(skinned_button(
            "scab/export",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.exportAsIr")),
            None,
            26.0,
            11.0,
            false,
            move |s| {
                s.proto.export_effect_as_ir(&nt, params.clone(), &export_name);
            },
        ));

    if let Some(m) = &s.client.ext.simple_cab_match
        && m.error.is_empty()
        && !m.params.is_empty()
    {
        bar = bar.child(
            el().px(8.0).py(3.0).radius(5.0).fill(theme.accent_tint()).child(
                text(tr_args(
                    "customEffects.matchedDbRmsError",
                    &[("rmsErrorDb", &format!("{:.1}", m.rms_error_db))],
                ))
                .font(theme.ui_font(10.0, 600.0))
                .color(theme.accent()),
            ),
        );
    }

    bar
}

// ── 4. Noise Gate & Multi-band Gate Learn (`gateLearnPanel.ts`, `gateLearn.ts`) ─

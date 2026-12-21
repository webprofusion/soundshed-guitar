use super::*;

pub(super) fn build_practice_stems_tab(s: &AppState, theme: &Theme, pt: &crate::model_ext::PracticeToolState) -> El {
    // Stems & Beat (Smart Metronome + Quick Mix Macros + 6 Horizontal Stem Rows with Waveforms)
    let sm = &pt.smart_metro;
    let any_solo = pt.stems.iter().any(|x| x.solo);
    let stem_wave_w = s
        .dynamic_widths
        .get("pt_stem_wave")
        .copied()
        .unwrap_or(560.0)
        .max(200.0);
    let stem_wave_h = 30.0_f32;
    let dur = pt.duration_sec;

    // Detect active quick mix preset (matching core/ui/ts/practiceTool/stems.ts)
    let active_preset = {
        let by_name = |nm: &str| pt.stems.iter().find(|x| x.name.eq_ignore_ascii_case(nm));
        let all_unmuted = pt.stems.iter().all(|x| !x.muted);

        if !any_solo && all_unmuted && pt.stems.iter().all(|x| (x.gain - 1.0).abs() < 0.02) {
            Some("full")
        } else if by_name("guitar").is_some_and(|g| g.solo)
            && pt
                .stems
                .iter()
                .all(|x| x.name.eq_ignore_ascii_case("guitar") || !x.solo)
        {
            Some("guitar-only")
        } else if !any_solo
            && by_name("guitar").is_some_and(|g| g.muted)
            && pt
                .stems
                .iter()
                .all(|x| x.name.eq_ignore_ascii_case("guitar") || !x.muted)
        {
            Some("no-guitar")
        } else if !any_solo
            && by_name("drums").is_some_and(|d| !d.muted)
            && by_name("bass").is_some_and(|b| !b.muted)
            && pt
                .stems
                .iter()
                .all(|x| x.name.eq_ignore_ascii_case("drums") || x.name.eq_ignore_ascii_case("bass") || x.muted)
        {
            Some("rhythm")
        } else {
            None
        }
    };

    let stems_ready = pt.stems_status == "ready";
    let mut stems_rows = col().w_full().gap(4.0);

    for (idx, st) in pt.stems.iter().enumerate() {
        let name = st.name.clone();
        let key = name.to_lowercase();
        let muted = st.muted;
        let solo = st.solo;
        let gain = st.gain;
        let audible = !muted && (!any_solo || solo);
        let k1 = key.clone();
        let k2 = key.clone();
        let k3 = key.clone();

        // Distinct per-stem accent tint (matching WebView stems.css)
        let stem_col = match key.as_str() {
            "guitar" => theme.accent(),
            "drums" => argb(0xFFE06C75),
            "bass" => argb(0xFF61AFEF),
            "vocals" => argb(0xFFC678DD),
            "piano" => argb(0xFF98C379),
            _ => argb(0xFF56B6C2),
        };

        // Build horizontal stem waveform canvas (stem peaks when ready, loop highlight, live playhead)
        let peaks: &[f32] = if !st.waveform_peaks.is_empty() {
            &st.waveform_peaks
        } else if !pt.waveform_peaks.is_empty() && stems_ready {
            &pt.waveform_peaks
        } else {
            &[]
        };
        let mut wsh = Shape::new().view_box(stem_wave_w, stem_wave_h);
        let mid = stem_wave_h * 0.5;
        // Center axis
        wsh = wsh.line(
            [0.0, mid],
            [stem_wave_w, mid],
            1.0,
            LineCap::Butt,
            set_alpha(theme.text_muted(), 0.22),
        );

        // Loop region tint
        if dur > 0.01 && pt.loop_end_sec > pt.loop_start_sec + 0.05 {
            let lx = ((pt.loop_start_sec / dur).clamp(0.0, 1.0) as f32) * stem_wave_w;
            let rx = ((pt.loop_end_sec / dur).clamp(0.0, 1.0) as f32) * stem_wave_w;
            wsh = wsh.rect(
                [lx, 0.0, (rx - lx).max(2.0), stem_wave_h],
                set_alpha(theme.accent(), 0.16),
            );
        }

        if !peaks.is_empty() {
            let bar_col = set_alpha(stem_col, if audible { 0.85 } else { 0.25 });
            let gain_scale = (gain as f32).clamp(0.1, 1.5);
            let bars = (stem_wave_w / 3.0).floor().clamp(32.0, 260.0) as usize;
            let step = stem_wave_w / bars as f32;

            for b in 0..bars {
                let pi = (b * peaks.len()) / bars;
                let amp = (peaks[pi].abs() * gain_scale).clamp(0.03, 1.0);
                let half_h = (amp * (mid - 3.0)).max(1.0);
                let x = (b as f32 + 0.5) * step;
                wsh = wsh.line(
                    [x, mid - half_h],
                    [x, mid + half_h],
                    (step * 0.62).clamp(1.2, 2.4),
                    LineCap::Round,
                    bar_col,
                );
            }
        }

        // Live playhead
        if dur > 0.01 {
            let px = ((pt.position_sec / dur).clamp(0.0, 1.0) as f32) * stem_wave_w;
            wsh = wsh.line([px, 0.0], [px, stem_wave_h], 1.5, LineCap::Butt, Color::WHITE);
        }

        let mut wave_box = el()
            .key(format!("pt/sw/{key}"))
            .grow(1.0)
            .min_w(0.0)
            .h(stem_wave_h)
            .radius(5.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .cursor(if dur > 0.01 { Cursor::Pointer } else { Cursor::Default })
            .help(tr("jam.clickToSeek"))
            .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                if dur <= 0.01 {
                    return;
                }

                if matches!(d.phase, Phase::Down | Phase::Move) {
                    let t = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                    let sec = t * dur;
                    s.client.ext.practice.position_sec = sec;
                    s.proto.practice_cmd("seekPracticeToolFile", json!({ "seconds": sec }));
                }
            })
            .child(canvas(wsh).w_full().h(stem_wave_h));

        if idx == 0 {
            wave_box = wave_box.on_layout_tx(|s: &mut AppState, r, tx| {
                let mw = r[2].max(200.0);

                if (s.dynamic_widths.get("pt_stem_wave").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                    s.dynamic_widths.insert("pt_stem_wave".to_string(), mw);
                } else {
                    tx.live_only();
                }
            });
        }

        if peaks.is_empty() {
            wave_box = wave_box.child(
                el().absolute(0.0, 0.0).w_full().h(stem_wave_h).center().child(
                    text(if pt.file_path.is_empty() {
                        tr("jam.loadATrackSplitStems")
                    } else {
                        tr("jam.splitInto6StemsTo")
                    })
                    .font(theme.ui_font(9.5, 400.0))
                    .color(set_alpha(theme.text_muted(), 0.7)),
                ),
            );
        }

        stems_rows = stems_rows.child(
            row()
                .key(format!("pt/stem/{key}"))
                .w_full()
                .h(40.0)
                .px(10.0)
                .gap(10.0)
                .center_y()
                .radius(7.0)
                .fill(theme.surface())
                .border(
                    1.0,
                    if solo {
                        set_alpha(theme.accent(), 0.65)
                    } else {
                        theme.border()
                    },
                )
                .child(el().w(3.0).h(22.0).radius(2.0).fill(if audible {
                    stem_col
                } else {
                    set_alpha(theme.text_muted(), 0.35)
                }))
                .child(text(name).w(54.0).font(theme.ui_font(11.0, 700.0)).color(if audible {
                    theme.text()
                } else {
                    theme.text_muted()
                }))
                .child(skinned_button(
                    &format!("pt/sm/{key}"),
                    theme,
                    &s.assets,
                    if muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
                    None,
                    Some("M"),
                    Some(24.0),
                    22.0,
                    9.5,
                    !stems_ready,
                    move |s| {
                        s.proto
                            .practice_cmd("setPracticeToolStem", json!({ "stem": k1, "muted": !muted }));
                    },
                ))
                .child(skinned_button(
                    &format!("pt/ss/{key}"),
                    theme,
                    &s.assets,
                    if solo { ButtonLook::Active } else { ButtonLook::Tool },
                    None,
                    Some("S"),
                    Some(24.0),
                    22.0,
                    9.5,
                    !stems_ready,
                    move |s| {
                        s.proto
                            .practice_cmd("setPracticeToolStem", json!({ "stem": k2, "solo": !solo }));
                    },
                ))
                .child(h_slider(
                    &format!("pt/sg/{key}"),
                    theme,
                    84.0,
                    (gain / 2.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    move |s, norm| {
                        let next = ((norm as f64) * 2.0).clamp(0.0, 2.0);

                        if let Some(st) = s
                            .client
                            .ext
                            .practice
                            .stems
                            .iter_mut()
                            .find(|x| x.name.eq_ignore_ascii_case(&k3))
                        {
                            st.gain = next;
                        }

                        s.proto
                            .practice_cmd("setPracticeToolStem", json!({ "stem": k3, "gain": next }));
                    },
                ))
                .child(
                    el().w(36.0).justify_end().child(
                        text(format!("{:.0}%", gain * 100.0))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(if audible { theme.accent() } else { theme.text_muted() }),
                    ),
                )
                .child(wave_box),
        );
    }

    let stems_busy = matches!(pt.stems_status.as_str(), "separating" | "downloading" | "running");
    let bpm_readout = if !sm.valid {
        if pt.file_path.is_empty() {
            tr("practice.loadABackingTrackTo").to_string()
        } else {
            tr("practice.couldNotDetectASteady").to_string()
        }
    } else {
        let speed_diff = (pt.speed - 1.0).abs() > 0.005;
        let bpm_part = if speed_diff {
            tr_args(
                "common.bpmBpm",
                &[
                    ("bpm", &format!("{:.0}", sm.bpm.round())),
                    ("effectiveBpm", &format!("{:.0}", sm.effective_bpm.round())),
                ],
            )
        } else {
            tr_args("common.bpm", &[("tempo", &format!("{:.0}", sm.bpm.round()))])
        };
        let src_tag = if sm.from_drums { tr("common.drumsStem") } else { "" };
        format!("{bpm_part} · {}/{}{src_tag}", sm.time_sig_num, sm.time_sig_den)
    };

    let mut stems_col = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .key("pt/metro-bar")
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    text(tr_upper("common.smartMetronome"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_secondary()),
                )
                .child(skinned_button(
                    "pt/sm-on",
                    theme,
                    &s.assets,
                    if sm.enabled {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-metronome"),
                    Some(if sm.enabled {
                        tr("practice.syncedToTrack")
                    } else {
                        tr("practice.syncMetronomeFx")
                    }),
                    None,
                    24.0,
                    9.5,
                    pt.file_path.is_empty() || !sm.valid,
                    |s| {
                        if !s.client.ext.practice.smart_metro.valid {
                            return;
                        }

                        let en = !s.client.ext.practice.smart_metro.enabled;
                        s.proto
                            .practice_cmd("setPracticeToolSmartMetronome", json!({ "enabled": en }));
                    },
                ))
                .child(text(bpm_readout).font(theme.ui_font(11.0, 600.0)).color(if sm.valid {
                    theme.accent()
                } else {
                    theme.text_muted()
                }))
                .child(skinned_button(
                    "pt/sm-half",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("½×"),
                    None,
                    22.0,
                    9.5,
                    !sm.valid,
                    |s| {
                        s.proto
                            .practice_cmd("setPracticeToolSmartMetronome", json!({ "halfTime": true }));
                    },
                ))
                .child(skinned_button(
                    "pt/sm-dbl",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("2×"),
                    None,
                    22.0,
                    9.5,
                    !sm.valid,
                    |s| {
                        s.proto
                            .practice_cmd("setPracticeToolSmartMetronome", json!({ "doubleTime": true }));
                    },
                ))
                .child(skinned_button(
                    "pt/sm-n-",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("jam.1Beat")),
                    None,
                    22.0,
                    9.5,
                    !sm.valid,
                    |s| {
                        s.proto
                            .practice_cmd("setPracticeToolSmartMetronome", json!({ "nudgeBeats": -1 }));
                    },
                ))
                .child(skinned_button(
                    "pt/sm-n+",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.1Beat")),
                    None,
                    22.0,
                    9.5,
                    !sm.valid,
                    |s| {
                        s.proto
                            .practice_cmd("setPracticeToolSmartMetronome", json!({ "nudgeBeats": 1 }));
                    },
                ))
                .child(skinned_button(
                    "pt/sm-ts",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(&format!("{}/{}", sm.time_sig_num, sm.time_sig_den)),
                    None,
                    22.0,
                    9.5,
                    !sm.valid,
                    |s| {
                        let cur = (
                            s.client.ext.practice.smart_metro.time_sig_num,
                            s.client.ext.practice.smart_metro.time_sig_den,
                        );

                        let (nn, nd) = match cur {
                            (4, 4) => (3, 4),
                            (3, 4) => (6, 8),
                            (6, 8) => (5, 4),
                            (5, 4) => (7, 8),
                            _ => (4, 4),
                        };

                        s.client.ext.practice.smart_metro.time_sig_num = nn;
                        s.client.ext.practice.smart_metro.time_sig_den = nd;
                        s.proto.practice_cmd(
                            "setPracticeToolSmartMetronome",
                            json!({ "timeSigNum": nn, "timeSigDen": nd }),
                        );
                    },
                ))
                .child(skinned_button(
                    "pt/sm-re",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.reDetect")),
                    None,
                    22.0,
                    9.5,
                    pt.file_path.is_empty(),
                    |s| {
                        s.proto
                            .practice_cmd("setPracticeToolSmartMetronome", json!({ "reanalyze": true }));
                    },
                ))
                .child(spacer())
                .child(if stems_busy {
                    skinned_button(
                        "pt/cancel-stems",
                        theme,
                        &s.assets,
                        ButtonLook::Unsaved,
                        None,
                        Some(tr("common.cancel")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            s.proto.practice_cmd("cancelPracticeToolStems", json!({}));
                        },
                    )
                } else if !stems_ready {
                    let split_lbl = if pt.stems_cached_available {
                        tr("practice.loadCachedStems")
                    } else if !pt.stems_model_downloaded {
                        tr("practice.downloadModelSplit55Mb")
                    } else {
                        tr("jam.splitInto6Stems")
                    };
                    skinned_button(
                        "pt/split-stems",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(split_lbl),
                        None,
                        26.0,
                        10.5,
                        pt.file_path.is_empty(),
                        |s| {
                            s.proto.practice_cmd("separatePracticeToolStems", json!({}));
                        },
                    )
                } else {
                    el()
                })
                .child(if stems_ready {
                    skinned_button(
                        "pt/reset-stems",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.resetMix")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                        },
                    )
                } else {
                    el()
                }),
        )
        .child(if !pt.stems_error.is_empty() {
            text(tr_args("jam.stemsError", &[("stemsError", &pt.stems_error)]))
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.error())
        } else {
            el()
        })
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .flex_wrap()
                .child(
                    text(tr("jam.quickMix"))
                        .font(theme.ui_font(9.0, 700.0))
                        .color(theme.text_muted()),
                )
                .child(skinned_button(
                    "pt/qm-nogtr",
                    theme,
                    &s.assets,
                    if active_preset == Some("no-guitar") && stems_ready {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("jam.playAlongNoGuitar")),
                    None,
                    22.0,
                    9.5,
                    !stems_ready,
                    |s| {
                        s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                        s.proto
                            .practice_cmd("setPracticeToolStem", json!({ "stem": "guitar", "muted": true }));
                    },
                ))
                .child(skinned_button(
                    "pt/qm-gtr",
                    theme,
                    &s.assets,
                    if active_preset == Some("guitar-only") && stems_ready {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.isolateGuitar")),
                    None,
                    22.0,
                    9.5,
                    !stems_ready,
                    |s| {
                        s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                        s.proto
                            .practice_cmd("setPracticeToolStem", json!({ "stem": "guitar", "solo": true }));
                    },
                ))
                .child(skinned_button(
                    "pt/qm-rhy",
                    theme,
                    &s.assets,
                    if active_preset == Some("rhythm") && stems_ready {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("jam.drumsBass")),
                    None,
                    22.0,
                    9.5,
                    !stems_ready,
                    |s| {
                        for st in ["guitar", "vocals", "piano", "other"] {
                            s.proto.practice_cmd(
                                "setPracticeToolStem",
                                json!({ "stem": st, "muted": true, "solo": false }),
                            );
                        }

                        for st in ["drums", "bass"] {
                            s.proto.practice_cmd(
                                "setPracticeToolStem",
                                json!({ "stem": st, "muted": false, "solo": false }),
                            );
                        }
                    },
                ))
                .child(skinned_button(
                    "pt/qm-full",
                    theme,
                    &s.assets,
                    if active_preset == Some("full") && stems_ready {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.fullMix")),
                    None,
                    22.0,
                    9.5,
                    !stems_ready,
                    |s| {
                        s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                    },
                )),
        );

    if stems_busy {
        let pct = (pt.stems_progress.clamp(0.0, 1.0) * 100.0) as i32;
        stems_col = stems_col.child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    text(if pt.stems_stage.is_empty() {
                        tr_args("jam.separatingStems", &[("pct", &pct)])
                    } else {
                        format!("{} ({pct}%)", pt.stems_stage)
                    })
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.accent()),
                )
                .child({
                    let bar_w = s.dynamic_widths.get("pt_stems_bar").copied().unwrap_or(280.0).max(80.0);
                    el().grow(1.0)
                        .h(6.0)
                        .radius(3.0)
                        .fill(theme.input())
                        .on_layout_tx(|s: &mut AppState, r, tx| {
                            let mw = r[2].max(80.0);

                            if (s.dynamic_widths.get("pt_stems_bar").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                                s.dynamic_widths.insert("pt_stems_bar".to_string(), mw);
                            } else {
                                tx.live_only();
                            }
                        })
                        .child(
                            el().w((pt.stems_progress.clamp(0.0, 1.0) as f32) * bar_w)
                                .h(6.0)
                                .radius(3.0)
                                .fill(theme.accent()),
                        )
                }),
        );
    }

    stems_col.child(stems_rows)
}

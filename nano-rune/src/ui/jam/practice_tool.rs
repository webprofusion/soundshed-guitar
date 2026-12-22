use super::*;

pub(super) fn build_practice_tool_section(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;
    let playing = pt.transport == "playing";

    // Waveform canvas (responsive width + continuous seek + drag-to-select loop A/B)
    let ww = s.dynamic_widths.get("pt_wave").copied().unwrap_or(780.0).max(320.0);
    let wh = 92.0_f32;
    let mid = wh * 0.5;
    let mut sh = Shape::new().view_box(ww, wh);
    sh = sh.line([0.0, mid], [ww, mid], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.14));

    if !pt.waveform_peaks.is_empty() {
        let n = pt.waveform_peaks.len().max(1);

        for (i, &pk) in pt.waveform_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * ww;
            let amp = pk.clamp(0.0, 1.0) * (wh * 0.44);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.6, LineCap::Butt, theme.accent());
        }
    }

    if pt.duration_sec > 0.01 {
        if pt.loop_end_sec > pt.loop_start_sec {
            let ax = ((pt.loop_start_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
            let bx = ((pt.loop_end_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
            sh = sh.fill(
                vec![[ax, 0.0], [bx, 0.0], [bx, wh], [ax, wh]],
                set_alpha(theme.accent(), 0.20),
            );
            sh = sh.line([ax, 0.0], [ax, wh], 2.0, LineCap::Butt, theme.accent());
            sh = sh.line([bx, 0.0], [bx, wh], 2.0, LineCap::Butt, theme.accent());
        }

        let px = ((pt.position_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
        sh = sh.line([px, 0.0], [px, wh], 2.0, LineCap::Butt, Color::WHITE);
    }

    let speed_chip = |ratio: f64, lbl: &'static str| {
        let active = (pt.speed - ratio).abs() < 0.02;
        skinned_button(
            &format!("pt/spd/{lbl}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(lbl),
            None,
            24.0,
            10.0,
            false,
            move |s| {
                s.client.ext.practice.speed = ratio;
                s.proto.practice_cmd("setPracticeToolSpeed", json!({ "ratio": ratio }));
            },
        )
    };

    use crate::app_state::PracticeTab;
    let sub_tab = |tab: PracticeTab, icon: &'static str, lbl: String| {
        let active = s.jam_practice_tab == tab;
        row()
            .key(format!("pt/sub/{}", tab.as_usize()))
            .role("tab")
            .focusable(true)
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { theme.input() })
            .border(1.0, if active { theme.accent() } else { theme.border() })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.jam_practice_tab = tab;
                s.sync_practice_tab_bounds();
            })
            .child(icon_el(
                &s.assets,
                icon,
                12.0,
                if active { theme.accent() } else { theme.text_muted() },
            ))
            .child(
                text(lbl)
                    .font(theme.ui_font(11.0, if active { 700.0 } else { 500.0 }))
                    .color(if active { theme.text() } else { theme.text_secondary() }),
            )
    };

    let sub_body = match s.jam_practice_tab {
        PracticeTab::Loops => practice_loops::build_practice_loops_tab(s, theme, pt),
        PracticeTab::Tablature => practice_tabs::build_practice_tablature_tab(s, theme, pt),
        PracticeTab::StemsAndBeat => practice_stems::build_practice_stems_tab(s, theme, pt),
        PracticeTab::Links => practice_tabs::build_practice_links_tab(s, theme),
    };

    col()
        .key("pt/scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            s.practice_tab_sync.scroll_viewport = Some(r);
            s.sync_practice_tab_bounds();
            tx.live_only();
        })
        .child(practice_project_bar(s, theme))
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .radius(10.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            el().px(8.0)
                                .py(3.0)
                                .radius(6.0)
                                .fill(set_alpha(theme.text(), 0.06))
                                .child(
                                    text(if pt.title.is_empty() {
                                        tr("jam.noFileLoaded")
                                    } else {
                                        pt.title.as_str()
                                    })
                                    .font(theme.ui_font(11.0, 500.0))
                                    .color(theme.text_secondary())
                                    .truncate(),
                                ),
                        )
                        .child(spacer())
                        .child(skinned_button(
                            "pt/browse",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(tr("common.browseFile")),
                            None,
                            28.0,
                            11.0,
                            false,
                            |s| {
                                if !s.client.ext.practice.file_path.is_empty()
                                    && !s.client.ext.practice.saved_loops.is_empty()
                                {
                                    s.ask_confirm(
                                        tr("practice.loadNewFile"),
                                        tr("practice.loadingANewFileWill"),
                                        tr("practice.loadNewFile"),
                                        ConfirmAction::BrowsePracticeFile,
                                    );
                                } else {
                                    s.proto.practice_cmd("browsePracticeToolFile", json!({}));
                                }
                            },
                        )),
                )
                .child({
                    let dur = pt.duration_sec;
                    let mut wf = el()
                        .key("pt/waveform")
                        .w_full()
                        .h(wh)
                        .radius(8.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .cursor(if dur > 0.01 { Cursor::Pointer } else { Cursor::Default })
                        .help(tr("jam.clickToSeekDragAcross"))
                        .on_layout_tx(|s: &mut AppState, r, tx| {
                            let mw = r[2].max(320.0);

                            if (s.dynamic_widths.get("pt_wave").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                                s.dynamic_widths.insert("pt_wave".to_string(), mw);
                            } else {
                                tx.live_only();
                            }
                        })
                        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                            if dur <= 0.01 {
                                return;
                            }

                            let w_now = d.w.max(1.0);

                            match d.phase {
                                Phase::Down => {
                                    let t = (d.x / w_now).clamp(0.0, 1.0) as f64;
                                    let sec = t * dur;
                                    d.data = d.x;
                                    s.pt_last_click_sec = Some(sec);
                                    s.client.ext.practice.position_sec = sec;
                                    s.proto.practice_cmd("seekPracticeToolFile", json!({ "seconds": sec }));
                                }
                                Phase::Move => {
                                    if (d.x - d.data).abs() > 8.0 {
                                        let t0 = (d.data.min(d.x) / w_now).clamp(0.0, 1.0) as f64;
                                        let t1 = (d.data.max(d.x) / w_now).clamp(0.0, 1.0) as f64;
                                        s.client.ext.practice.loop_start_sec = t0 * dur;
                                        s.client.ext.practice.loop_end_sec = t1 * dur;
                                    }
                                }
                                Phase::Up => {
                                    if (d.x - d.data).abs() > 8.0 {
                                        let a = s.client.ext.practice.loop_start_sec;
                                        let b = s.client.ext.practice.loop_end_sec;

                                        if b > a + 0.25 {
                                            s.client.ext.practice.looping = true;
                                            s.proto.practice_cmd(
                                                "setPracticeToolLoopRegion",
                                                json!({ "startSec": a, "endSec": b, "restart": false }),
                                            );
                                            s.proto
                                                .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                                        }
                                    }
                                }
                            }
                        })
                        .child(canvas(sh).w_full().h(wh));

                    if dur <= 0.01 {
                        wf = wf.child(
                            el().absolute(0.0, 0.0).w_full().h(wh).center().child(
                                text(tr("practice.dropAWavAiffOr"))
                                    .font(theme.ui_font(11.5, 400.0))
                                    .color(theme.text_muted()),
                            ),
                        );
                    }

                    if dur > 0.01
                        && let Some(mark_sec) = s.pt_last_click_sec
                    {
                        let mx = ((mark_sec / dur).clamp(0.0, 1.0) as f32) * ww;
                        wf = wf.child(
                            el().absolute((mx - 1.0).clamp(0.0, ww - 2.0), 0.0)
                                .w(2.0)
                                .h(wh)
                                .fill(set_alpha(theme.warning(), 0.75)),
                        );
                    }

                    if dur > 0.01 && pt.loop_end_sec > pt.loop_start_sec + 0.25 {
                        let ax = ((pt.loop_start_sec / dur).clamp(0.0, 1.0) as f32) * ww;
                        let bx = ((pt.loop_end_sec / dur).clamp(0.0, 1.0) as f32) * ww;
                        let a0 = pt.loop_start_sec;
                        let b0 = pt.loop_end_sec;
                        wf = wf
                            .child(
                                el().key("pt/loop-a-h")
                                    .absolute((ax - 6.0).clamp(0.0, ww - 12.0), 0.0)
                                    .size(12.0, wh)
                                    .cursor(Cursor::ResizeEw)
                                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                                        Phase::Down => d.data = a0 as f32,
                                        Phase::Move => {
                                            let hi = (s.client.ext.practice.loop_end_sec - 0.25).max(0.0);
                                            let na = ((d.data as f64) + (d.dx as f64 / ww.max(1.0) as f64) * dur)
                                                .clamp(0.0, hi);
                                            s.client.ext.practice.loop_start_sec = na;
                                        }
                                        Phase::Up => {
                                            let a = s.client.ext.practice.loop_start_sec;
                                            let b = s.client.ext.practice.loop_end_sec;
                                            s.proto.practice_cmd(
                                                "setPracticeToolLoopRegion",
                                                json!({ "startSec": a, "endSec": b, "restart": false }),
                                            );
                                        }
                                    }),
                            )
                            .child(
                                el().key("pt/loop-b-h")
                                    .absolute((bx - 6.0).clamp(0.0, ww - 12.0), 0.0)
                                    .size(12.0, wh)
                                    .cursor(Cursor::ResizeEw)
                                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                                        Phase::Down => d.data = b0 as f32,
                                        Phase::Move => {
                                            let lo = (s.client.ext.practice.loop_start_sec + 0.25).min(dur.max(0.0));
                                            let hi = dur.max(lo);
                                            let nb = ((d.data as f64) + (d.dx as f64 / ww.max(1.0) as f64) * dur)
                                                .clamp(lo, hi);
                                            s.client.ext.practice.loop_end_sec = nb;
                                        }
                                        Phase::Up => {
                                            let a = s.client.ext.practice.loop_start_sec;
                                            let b = s.client.ext.practice.loop_end_sec;
                                            s.proto.practice_cmd(
                                                "setPracticeToolLoopRegion",
                                                json!({ "startSec": a, "endSec": b, "restart": false }),
                                            );
                                        }
                                    }),
                            );
                    }

                    wf
                })
                .child(fit_row(s, "pt/transport", || {
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(skinned_button(
                            "pt/play",
                            theme,
                            &s.assets,
                            if playing {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Primary
                            },
                            Some(if playing { "ui-stop" } else { "ui-play" }),
                            Some(if playing { tr("common.pause") } else { tr("common.play") }),
                            None,
                            28.0,
                            11.0,
                            pt.file_path.is_empty(),
                            move |s| {
                                s.proto.practice_cmd(
                                    "setPracticeToolTransport",
                                    json!({ "action": if playing { "pause" } else { "play" } }),
                                );
                            },
                        ))
                        .child(skinned_button(
                            "pt/stop",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-stop"),
                            None,
                            Some(28.0),
                            28.0,
                            11.0,
                            pt.file_path.is_empty(),
                            |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolTransport", json!({ "action": "stop" }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/back5",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(if pt.looping && pt.loop_end_sec > pt.loop_start_sec {
                                "↺ Loop Start"
                            } else if s.pt_last_click_sec.is_some() {
                                "↺ Jump Mark"
                            } else {
                                "↺ -5s"
                            }),
                            None,
                            26.0,
                            10.0,
                            pt.file_path.is_empty(),
                            |s| {
                                let target = if s.client.ext.practice.looping
                                    && s.client.ext.practice.loop_end_sec > s.client.ext.practice.loop_start_sec
                                {
                                    s.client.ext.practice.loop_start_sec
                                } else if let Some(m) = s.pt_last_click_sec {
                                    m
                                } else {
                                    let jump = s.client.ext.practice.jump_back_sec.max(1.0);
                                    (s.client.ext.practice.position_sec - jump).max(0.0)
                                };
                                s.client.ext.practice.position_sec = target;
                                s.proto
                                    .practice_cmd("seekPracticeToolFile", json!({ "seconds": target }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/loop",
                            theme,
                            &s.assets,
                            if pt.looping {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            Some("ui-loop"),
                            Some(tr("common.loop")),
                            None,
                            26.0,
                            10.5,
                            pt.file_path.is_empty(),
                            |s| {
                                let en = !s.client.ext.practice.looping;
                                s.client.ext.practice.looping = en;
                                s.proto.practice_cmd("setPracticeToolLooping", json!({ "enabled": en }));
                            },
                        ))
                        .child(
                            text(format!(
                                "{} / {}",
                                fmt_mm_ss(pt.position_sec),
                                fmt_mm_ss(pt.duration_sec)
                            ))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text_secondary()),
                        )
                        .children((pt.looping && pt.loop_end_sec > pt.loop_start_sec + 0.25).then(|| {
                            let loop_name = pt
                                .active_loop_idx
                                .and_then(|i| pt.saved_loops.get(i))
                                .map(|l| l.name.as_str())
                                .unwrap_or("A–B");
                            row()
                                .key("pt/looping-pill")
                                .h(22.0)
                                .px(8.0)
                                .gap(5.0)
                                .center_y()
                                .radius(11.0)
                                .fill(theme.accent_tint())
                                .border(1.0, set_alpha(theme.accent(), 0.5))
                                .child(
                                    text(tr_args("practice.looping", &[("name", &loop_name)]))
                                        .font(theme.ui_font(9.5, 600.0))
                                        .color(theme.accent()),
                                )
                                .child(
                                    el().key("pt/looping-pill-x")
                                        .size(14.0, 14.0)
                                        .center()
                                        .cursor(Cursor::Pointer)
                                        .help(tr("practice.stopLoopingThisSection"))
                                        .on_press(|s: &mut AppState| {
                                            s.client.ext.practice.looping = false;
                                            s.client.ext.practice.active_loop_idx = None;
                                            s.proto
                                                .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                                        })
                                        .child(icon_el(&s.assets, "ui-close", 8.0, theme.accent())),
                                )
                        }))
                        .child(spacer())
                        .child(
                            skinned_button(
                                "pt/mix-btn",
                                theme,
                                &s.assets,
                                if s.pt_mix_open || pt.eq_enabled {
                                    ButtonLook::Active
                                } else {
                                    ButtonLook::Edged
                                },
                                Some("ui-sliders"),
                                Some(tr("common.mix")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.pt_mix_open = !s.pt_mix_open;
                                },
                            )
                            .help(tr("jam.backingTrackVolumeBalanceAnd")),
                        )
                        .child(skinned_button(
                            "pt/eq-btn",
                            theme,
                            &s.assets,
                            if pt.eq_enabled {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            Some("ui-eq-bars"),
                            Some(tr("common.eq")),
                            None,
                            26.0,
                            10.5,
                            false,
                            |s| {
                                s.practice_eq_modal_open = true;
                            },
                        ))
                }))
                .child(if s.pt_mix_open {
                    row()
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(16.0)
                        .center_y()
                        .flex_wrap()
                        .radius(6.0)
                        .fill(theme.surface())
                        .border(1.0, theme.border())
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(
                                    text(tr("jam.vol"))
                                        .font(theme.ui_font(9.0, 700.0))
                                        .color(theme.text_muted()),
                                )
                                .child(h_slider(
                                    "pt/vol",
                                    theme,
                                    110.0,
                                    PRACTICE_VOLUME.position(pt.gain),
                                    PRACTICE_VOLUME.position(PRACTICE_VOLUME.default),
                                    |s, n| {
                                        let g = PRACTICE_VOLUME.value_at(n);
                                        s.client.ext.practice.gain = g;
                                        s.proto.set_practice_tool_gain(g);
                                    },
                                ))
                                .child(
                                    text(format!("{:.0}%", pt.gain * 100.0))
                                        .font(theme.ui_font(10.0, 600.0))
                                        .color(theme.text_secondary()),
                                ),
                        )
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(
                                    text(tr("jam.bal"))
                                        .font(theme.ui_font(9.0, 700.0))
                                        .color(theme.text_muted()),
                                )
                                .child(h_slider(
                                    "pt/bal",
                                    theme,
                                    100.0,
                                    PRACTICE_BALANCE.position(pt.balance),
                                    PRACTICE_BALANCE.position(PRACTICE_BALANCE.default),
                                    |s, n| {
                                        let b = PRACTICE_BALANCE.value_at(n);
                                        s.client.ext.practice.balance = b;
                                        s.proto.set_practice_tool_balance(b);
                                    },
                                ))
                                .child(
                                    text(format!("{:+.0}%", pt.balance * 100.0))
                                        .font(theme.ui_font(10.0, 600.0))
                                        .color(theme.text_secondary()),
                                ),
                        )
                } else {
                    el()
                })
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .flex_wrap()
                        .child(
                            text(tr_args("jam.speed2", &[("speed", &format!("{:.0}", pt.speed * 100.0))]))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.accent()),
                        )
                        .child(h_slider(
                            "pt/spd-sl",
                            theme,
                            120.0,
                            PRACTICE_SPEED.position(pt.speed),
                            PRACTICE_SPEED.position(PRACTICE_SPEED.default),
                            |s, n| {
                                let r = (PRACTICE_SPEED.value_at(n) * 20.0).round() / 20.0;
                                s.client.ext.practice.speed = r;
                                s.proto.practice_cmd("setPracticeToolSpeed", json!({ "ratio": r }));
                            },
                        ))
                        .child(speed_chip(0.5, "50%"))
                        .child(speed_chip(0.75, "75%"))
                        .child(speed_chip(0.85, "85%"))
                        .child(speed_chip(1.0, "100%"))
                        .child(spacer())
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(
                                    text(tr_args(
                                        "jam.pitchSt",
                                        &[("ptPitchFine", &format!("{:+.1}", pt.pitch_st as f64 + s.pt_pitch_fine))],
                                    ))
                                    .font(theme.ui_font(9.5, 700.0))
                                    .color(theme.text_secondary()),
                                )
                                .child(skinned_button(
                                    "pt/p-",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("−1"),
                                    Some(24.0),
                                    24.0,
                                    10.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) - 1.0)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = ((clamped - clamped.trunc()) * 10.0).round() / 10.0;
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                ))
                                .child(skinned_button(
                                    "pt/pf-",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("-.1"),
                                    Some(26.0),
                                    24.0,
                                    9.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) - 0.1)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = clamped - clamped.trunc();
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                ))
                                .child(h_slider(
                                    "pt/pitch-sl",
                                    theme,
                                    86.0,
                                    PRACTICE_PITCH.position(pt.pitch_st as f64 + s.pt_pitch_fine),
                                    PRACTICE_PITCH.position(PRACTICE_PITCH.default),
                                    |s, n| {
                                        let p = PRACTICE_PITCH.value_at(n).round() as i32;
                                        s.pt_pitch_fine = 0.0;

                                        if p != s.client.ext.practice.pitch_st {
                                            s.client.ext.practice.pitch_st = p;
                                            s.proto.practice_cmd("setPracticeToolPitch", json!({ "semitones": p }));
                                        }
                                    },
                                ))
                                .child(skinned_button(
                                    "pt/pf+",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("+.1"),
                                    Some(26.0),
                                    24.0,
                                    9.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) + 0.1)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = clamped - clamped.trunc();
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                ))
                                .child(skinned_button(
                                    "pt/p+",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("+1"),
                                    Some(24.0),
                                    24.0,
                                    10.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) + 1.0)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = ((clamped - clamped.trunc()) * 10.0).round() / 10.0;
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                )),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .radius(10.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child({
                    let loops_lbl = if pt.saved_loops.is_empty() {
                        tr("common.loops").to_string()
                    } else {
                        tr_args("practice.loops2", &[("loopCount", &pt.saved_loops.len())])
                    };
                    let link_cnt = crate::practice_projects::selected_project_links(s).len();
                    let links_lbl = if link_cnt == 0 {
                        tr("common.links").to_string()
                    } else {
                        tr_args("practice.links", &[("linkCount", &link_cnt)])
                    };
                    let mut sub_row = row()
                        .gap(6.0)
                        .child(sub_tab(PracticeTab::Loops, "ui-loop", loops_lbl))
                        .child(sub_tab(
                            PracticeTab::Tablature,
                            "ui-waveform",
                            tr("common.tablature").to_string(),
                        ));

                    if s.client.ext.feature_enabled("practiceStems") {
                        sub_row = sub_row.child(sub_tab(
                            PracticeTab::StemsAndBeat,
                            "ui-sliders",
                            tr("common.stemsBeat").to_string(),
                        ));
                    }

                    sub_row.child(sub_tab(PracticeTab::Links, "ui-external", links_lbl))
                })
                .child(el().w_full().h(1.0).fill(theme.border()))
                .child(sub_body),
        )
}

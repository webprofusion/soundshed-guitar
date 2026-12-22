use super::*;

pub(super) fn format_loop_settings_badge(settings: Option<crate::model_ext::PracticeLoopSettings>) -> Option<String> {
    settings.and_then(|st| {
        let mut parts = Vec::new();

        if (st.speed - 1.0).abs() > 0.01 {
            parts.push(format!("{}%", (st.speed * 100.0).round() as i32));
        }

        let semi = st.pitch_semitones.round() as i32;

        if semi != 0 {
            parts.push(format!("{semi:+} st"));
        }

        (!parts.is_empty()).then(|| parts.join(" · "))
    })
}

pub(super) fn clamp_loop_bounds(start: f64, end: f64, max_dur: f64) -> (f64, f64) {
    let na = start.clamp(0.0, max_dur.max(start));
    let nb = end.clamp(na + 0.25, max_dur.max(na + 0.25));
    (na, nb)
}

pub(super) fn activate_practice_loop(s: &mut AppState, i: usize) -> bool {
    let Some((start, end, settings)) = s
        .client
        .ext
        .practice
        .saved_loops
        .get(i)
        .map(|l| (l.start_sec, l.end_sec, l.settings))
    else {
        return false;
    };

    // The loop's own gain, balance, speed and pitch go first so the engine's
    // restart computes at this loop's speed (matching WebView & Nano Q).
    match settings {
        Some(st) => {
            let pr = &mut s.client.ext.practice;
            pr.gain = st.gain;
            pr.balance = st.balance;
            pr.speed = st.speed;
            pr.pitch_st = st.pitch_semitones.round() as i32;
            s.proto.set_practice_tool_gain(st.gain);
            s.proto.set_practice_tool_balance(st.balance);
            s.proto
                .practice_cmd("setPracticeToolSpeed", json!({ "ratio": st.speed }));
            s.proto.practice_cmd(
                "setPracticeToolPitch",
                json!({ "semitones": st.pitch_semitones.round() as i32 }),
            );
        }
        None => {
            let pr = &mut s.client.ext.practice;
            let st = crate::model_ext::PracticeLoopSettings::of(pr);

            if let Some(l) = pr.saved_loops.get_mut(i) {
                l.settings = Some(st);
            }

            s.proto.save_practice_loops(&mut s.client);
        }
    }

    let pr = &mut s.client.ext.practice;
    pr.active_loop_idx = Some(i);
    pr.looping = true;
    pr.loop_start_sec = start;
    pr.loop_end_sec = end;
    pr.position_sec = start;
    s.pt_last_click_sec = None;
    s.proto.practice_cmd(
        "setPracticeToolLoopRegion",
        json!({ "startSec": start, "endSec": end, "restart": true }),
    );
    true
}

pub(super) fn play_practice_loop_from_start(s: &mut AppState, i: usize) {
    if s.client.ext.practice.duration_sec <= 0.0 {
        return;
    }

    s.pt_editing_loop_idx = None;

    if activate_practice_loop(s, i) {
        s.proto
            .practice_cmd("setPracticeToolTransport", json!({ "action": "play" }));
    }
}

// ── Section 4: Practice Tool (Waveform, Speed/Pitch, Stems, Smart Metronome) ───

pub(super) fn build_practice_loops_tab(s: &AppState, theme: &Theme, pt: &crate::model_ext::PracticeToolState) -> El {
    // Loop A/B creation, activation, editing, and persistence
    let has_file = !pt.file_path.is_empty() && pt.duration_sec > 0.25;
    let a_sec = pt.loop_start_sec;
    let b_sec = pt.loop_end_sec;
    let mut lcol = col().w_full().gap(8.0).child(fit_row(s, "pt/loop-bar", || {
        row()
            .padding(10.0)
            .gap(6.0)
            .center_y()
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(skinned_button(
                "pt/set-a",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(&tr_args("jam.setAS", &[("aSec", &format!("{:.1}", a_sec))])),
                None,
                24.0,
                10.0,
                !has_file,
                |s| {
                    let pos = s.client.ext.practice.position_sec;
                    let dur = s.client.ext.practice.duration_sec;
                    s.client.ext.practice.loop_start_sec = pos;

                    if s.client.ext.practice.loop_end_sec <= pos + 0.25 {
                        s.client.ext.practice.loop_end_sec = (pos + 8.0).min(dur);
                    }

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
                },
            ))
            .child(skinned_button(
                "pt/set-b",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(&tr_args("jam.setBS", &[("bSec", &format!("{:.1}", b_sec))])),
                None,
                24.0,
                10.0,
                !has_file,
                |s| {
                    let pos = s.client.ext.practice.position_sec;

                    if pos > s.client.ext.practice.loop_start_sec + 0.25 {
                        s.client.ext.practice.loop_end_sec = pos;
                        let a = s.client.ext.practice.loop_start_sec;
                        s.client.ext.practice.looping = true;
                        s.proto.practice_cmd(
                            "setPracticeToolLoopRegion",
                            json!({ "startSec": a, "endSec": pos, "restart": false }),
                        );
                        s.proto
                            .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                    }
                },
            ))
            .child(skinned_button(
                "pt/clr-ab",
                theme,
                &s.assets,
                ButtonLook::Tool,
                narrow_icon("ui-close"),
                Some(tr("jam.clearAB")),
                None,
                24.0,
                10.0,
                b_sec <= a_sec,
                |s| {
                    s.client.ext.practice.loop_start_sec = 0.0;
                    s.client.ext.practice.loop_end_sec = 0.0;
                    s.client.ext.practice.active_loop_idx = None;
                    s.client.ext.practice.looping = false;
                    s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                    s.proto
                        .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                },
            ))
            .child(skinned_button(
                "pt/new-loop",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.newLoop")),
                None,
                24.0,
                10.0,
                !has_file,
                |s| {
                    let dur = s.client.ext.practice.duration_sec;
                    let (a, b) = if s.client.ext.practice.loop_end_sec > s.client.ext.practice.loop_start_sec + 0.25 {
                        (s.client.ext.practice.loop_start_sec, s.client.ext.practice.loop_end_sec)
                    } else {
                        let start = s.client.ext.practice.position_sec.clamp(0.0, (dur - 0.5).max(0.0));
                        let end = (start + 8.0).min(dur).max((start + 0.5).min(dur));
                        (start, end)
                    };
                    let pr = &mut s.client.ext.practice;
                    let idx = pr.saved_loops.len();
                    let label = tr_args("practice.newLoop", &[("value", &(idx + 1))]);
                    let id = crate::model_ext::new_practice_loop_id(&pr.saved_loops);
                    let settings = Some(crate::model_ext::PracticeLoopSettings::of(pr));
                    pr.saved_loops.push(PracticeLoopItem {
                        id,
                        name: label.clone(),
                        start_sec: a,
                        end_sec: b,
                        settings,
                    });
                    s.proto.save_practice_loops(&mut s.client);
                    s.pt_editing_loop_idx = Some(idx);
                    s.pt_editing_loop_name = crate::text_field::TextEdit::new(&label);
                    s.pt_editing_loop_start = crate::text_field::TextEdit::new(format!("{a:.1}"));
                    s.pt_editing_loop_end = crate::text_field::TextEdit::new(format!("{b:.1}"));
                },
            ))
            .child(
                row()
                    .w(120.0)
                    .h(24.0)
                    .px(8.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.practice_loop_name, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("common.loopName"))
                            .placeholder(tr("jam.loopName"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.practice_loop_name),
                    ),
            )
            .child(skinned_button(
                "pt/save-ab",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-plus"),
                Some(tr("common.saveLoop")),
                None,
                24.0,
                10.0,
                !has_file || b_sec <= a_sec + 0.25,
                |s| {
                    let name = s.practice_loop_name.text.trim().to_string();
                    let label = if name.is_empty() {
                        tr_args("jam.loop", &[("count", &(s.client.ext.practice.saved_loops.len() + 1))])
                    } else {
                        name
                    };
                    let a = s.client.ext.practice.loop_start_sec;
                    let b = s.client.ext.practice.loop_end_sec;
                    let pr = &mut s.client.ext.practice;
                    let id = crate::model_ext::new_practice_loop_id(&pr.saved_loops);
                    let settings = Some(crate::model_ext::PracticeLoopSettings::of(pr));
                    pr.saved_loops.push(PracticeLoopItem {
                        id,
                        name: label,
                        start_sec: a,
                        end_sec: b,
                        settings,
                    });
                    s.proto.save_practice_loops(&mut s.client);
                    s.client.set_toast(tr("jam.savedPracticeLoop").to_string());
                },
            ))
    }));

    // Quick loop name templates
    let templates = [
        ("intro", tr("jam.intro")),
        ("verse", tr("jam.verse")),
        ("chorus", tr("jam.chorus")),
        ("solo", tr("common.solo")),
        ("bridge", tr("jam.bridge")),
    ];
    let mut tpl_row = row().w_full().gap(5.0).center_y().flex_wrap().child(
        text(tr("jam.templates"))
            .font(theme.ui_font(8.5, 700.0).tracking(0.6))
            .color(theme.text_muted()),
    );

    for (tid, lbl) in templates {
        tpl_row = tpl_row.child(skinned_button(
            &format!("pt/tpl/{tid}"),
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(lbl),
            None,
            20.0,
            9.0,
            false,
            move |s| {
                if s.pt_editing_loop_idx.is_some() {
                    s.pt_editing_loop_name = crate::text_field::TextEdit::new(lbl);
                } else {
                    s.practice_loop_name = crate::text_field::TextEdit::new(lbl);
                }
            },
        ));
    }

    lcol = lcol.child(tpl_row);
    let dur = pt.duration_sec.max(0.0);

    for (i, lp) in pt.saved_loops.iter().enumerate() {
        let start = lp.start_sec;
        let end = lp.end_sec;
        let is_active = pt.active_loop_idx == Some(i) && pt.looping;
        let is_editing_row = s.pt_editing_loop_idx == Some(i);
        let lp_name_init = lp.name.clone();
        let settings_badge = format_loop_settings_badge(lp.settings);
        let commit_loop_edit = move |s: &mut AppState| {
            let nn = s.pt_editing_loop_name.text.trim().to_string();
            let parsed_a = s.pt_editing_loop_start.text.trim().parse::<f64>().ok();
            let parsed_b = s.pt_editing_loop_end.text.trim().parse::<f64>().ok();
            let max_dur = s.client.ext.practice.duration_sec.max(0.0);

            if let Some(l) = s.client.ext.practice.saved_loops.get_mut(i) {
                if !nn.is_empty() {
                    l.name = nn;
                }

                if let (Some(a), Some(b)) = (parsed_a, parsed_b)
                    && a.is_finite()
                    && b.is_finite()
                {
                    let (na, nb) = clamp_loop_bounds(a, b, max_dur);
                    l.start_sec = na;
                    l.end_sec = nb;

                    if s.client.ext.practice.active_loop_idx == Some(i) {
                        s.client.ext.practice.loop_start_sec = na;
                        s.client.ext.practice.loop_end_sec = nb;
                        s.proto.practice_cmd(
                            "setPracticeToolLoopRegion",
                            json!({ "startSec": na, "endSec": nb, "restart": false }),
                        );
                    }
                }
            }

            s.proto.save_practice_loops(&mut s.client);
            s.pt_editing_loop_idx = None;
        };

        let mut card = col()
            .key(format!("pt/lp/{i}"))
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(6.0)
            .radius(6.0)
            .fill(if is_active { theme.accent_tint() } else { theme.card() })
            .border(1.0, if is_active { theme.accent() } else { theme.border() });

        if is_editing_row {
            card = card.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .flex_wrap()
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(120.0)
                            .h(24.0)
                            .px(6.0)
                            .center_y()
                            .radius(4.0)
                            .fill(theme.input())
                            .border(1.0, theme.accent())
                            .child(
                                text_input(&s.pt_editing_loop_name, theme.ui_font(11.0, 600.0))
                                    .single_line()
                                    .label(tr("jam.renameLoop"))
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .autofocus()
                                    .on_edit(|s: &mut AppState| &mut s.pt_editing_loop_name)
                                    .on_submit(move |s: &mut AppState, _| commit_loop_edit(s)),
                            ),
                    )
                    .child(
                        text(tr("common.start"))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(theme.text_muted()),
                    )
                    .child(
                        row()
                            .w(58.0)
                            .h(24.0)
                            .px(5.0)
                            .center_y()
                            .radius(4.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.pt_editing_loop_start, theme.ui_font(10.5, 500.0))
                                    .single_line()
                                    .label(tr("common.start"))
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.pt_editing_loop_start)
                                    .on_submit(move |s: &mut AppState, _| commit_loop_edit(s)),
                            ),
                    )
                    .child(
                        text(tr("common.end"))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(theme.text_muted()),
                    )
                    .child(
                        row()
                            .w(58.0)
                            .h(24.0)
                            .px(5.0)
                            .center_y()
                            .radius(4.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.pt_editing_loop_end, theme.ui_font(10.5, 500.0))
                                    .single_line()
                                    .label(tr("common.end"))
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.pt_editing_loop_end)
                                    .on_submit(move |s: &mut AppState, _| commit_loop_edit(s)),
                            ),
                    )
                    .child(skinned_button(
                        &format!("pt/lp-save/{i}"),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-check"),
                        Some(tr("common.save")),
                        None,
                        24.0,
                        10.0,
                        false,
                        commit_loop_edit,
                    ))
                    .child(skinned_button(
                        &format!("pt/lp-can/{i}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        |s| s.pt_editing_loop_idx = None,
                    )),
            );
        } else {
            let is_playing_this = is_active && pt.transport == "playing";
            card = card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        el().size(8.0, 8.0)
                            .radius(4.0)
                            .fill(if is_active { theme.accent() } else { Color::TRANSPARENT })
                            .border(
                                1.5,
                                if is_active {
                                    theme.accent()
                                } else {
                                    theme.border_medium()
                                },
                            ),
                    )
                    .child(
                        skinned_button(
                            &format!("pt/lp-play/{i}"),
                            theme,
                            &s.assets,
                            if is_playing_this {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Primary
                            },
                            Some(if is_playing_this { "ui-stop" } else { "ui-play" }),
                            None,
                            Some(24.0),
                            24.0,
                            10.0,
                            dur <= 0.0,
                            move |s| {
                                if is_playing_this {
                                    s.proto
                                        .practice_cmd("setPracticeToolTransport", json!({ "action": "pause" }));
                                } else {
                                    play_practice_loop_from_start(s, i);
                                }
                            },
                        )
                        .help(if is_playing_this {
                            tr("common.pause")
                        } else {
                            tr("common.play")
                        }),
                    )
                    .child(
                        row()
                            .key(format!("pt/lp-main/{i}"))
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(8.0)
                            .center_y()
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                if is_active {
                                    s.client.ext.practice.active_loop_idx = None;
                                    s.client.ext.practice.looping = false;
                                    s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                                    s.proto
                                        .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                                } else {
                                    activate_practice_loop(s, i);
                                }
                            })
                            .on_double_press(move |s: &mut AppState| play_practice_loop_from_start(s, i))
                            .child(
                                text(lp.name.as_str())
                                    .font(theme.ui_font(11.5, 600.0))
                                    .color(if is_active { theme.accent() } else { theme.text() })
                                    .truncate()
                                    .grow(1.0),
                            )
                            .children(settings_badge.map(|badge| {
                                el().px(6.0)
                                    .py(1.5)
                                    .radius(4.0)
                                    .fill(set_alpha(theme.text(), 0.08))
                                    .child(
                                        text(badge)
                                            .font(theme.ui_font(9.0, 600.0))
                                            .color(theme.text_secondary()),
                                    )
                            }))
                            .child(
                                text(format!("{start:.1}s – {end:.1}s"))
                                    .font(theme.ui_font(10.0, 500.0))
                                    .color(theme.text_muted()),
                            ),
                    )
                    .child(
                        skinned_button(
                            &format!("pt/lp-ren/{i}"),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-pencil"),
                            None,
                            Some(22.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                s.pt_editing_loop_idx = Some(i);
                                s.pt_editing_loop_name = crate::text_field::TextEdit::new(&lp_name_init);
                                s.pt_editing_loop_start = crate::text_field::TextEdit::new(format!("{start:.1}"));
                                s.pt_editing_loop_end = crate::text_field::TextEdit::new(format!("{end:.1}"));
                            },
                        )
                        .help(tr("jam.renameLoop")),
                    )
                    .child(skinned_button(
                        &format!("pt/lp-del/{i}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-trash"),
                        None,
                        Some(22.0),
                        22.0,
                        10.0,
                        false,
                        move |s| {
                            let name = s
                                .client
                                .ext
                                .practice
                                .saved_loops
                                .get(i)
                                .map(|l| l.name.clone())
                                .unwrap_or_default();
                            s.ask_confirm(
                                tr("common.deleteLoop"),
                                format!("{} \"{name}\"?", tr("common.deleteLoop")),
                                tr("common.delete"),
                                ConfirmAction::DeletePracticeLoop(i),
                            );
                        },
                    )),
            );

            // Playback progress bar inside active loop (A5-74)
            if is_active && end > start + 0.05 {
                let frac = ((pt.position_sec - start) / (end - start)).clamp(0.0, 1.0) as f32;
                let bar_w = (s.viewport[0] - 120.0).clamp(160.0, 520.0);
                card = card.child(
                    el().w_full()
                        .h(3.0)
                        .radius(1.5)
                        .fill(set_alpha(theme.text(), 0.12))
                        .child(el().w((bar_w * frac).max(2.0)).h(3.0).radius(1.5).fill(theme.accent())),
                );
            }
        }

        lcol = lcol.child(card);
    }

    if pt.saved_loops.is_empty() {
        lcol = lcol.child(
            text(tr("jam.setABPointsDuring"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted()),
        );
    }

    lcol
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_settings_badge_omits_defaults_and_formats_changes() {
        let def = crate::model_ext::PracticeLoopSettings {
            gain: 1.0,
            balance: 0.0,
            speed: 1.0,
            pitch_semitones: 0.0,
        };
        assert_eq!(format_loop_settings_badge(None), None);
        assert_eq!(format_loop_settings_badge(Some(def)), None);
        assert_eq!(
            format_loop_settings_badge(Some(crate::model_ext::PracticeLoopSettings {
                speed: 0.75,
                pitch_semitones: -2.0,
                ..def
            })),
            Some("75% · -2 st".to_string())
        );
    }

    #[test]
    fn clamp_loop_bounds_enforces_positive_span() {
        assert_eq!(clamp_loop_bounds(-5.0, 10.0, 60.0), (0.0, 10.0));
        assert_eq!(clamp_loop_bounds(12.0, 12.0, 60.0), (12.0, 12.25));
        assert_eq!(clamp_loop_bounds(10.0, 90.0, 60.0), (10.0, 60.0));
    }
}

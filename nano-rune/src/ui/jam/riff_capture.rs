use super::*;

/// Riff Capture & Trim Modal (`riff-capture-modal.html`).
pub fn build_riff_capture_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let c = &s.client.ext.riffs.capture;
    let is_editing = !c.editing_riff_id.is_empty();
    let wf_w = s.fit_w(520.0) - 36.0;
    let wf_h = 68.0_f32;
    let mid = wf_h * 0.5;
    let sr = c.start_ratio.clamp(0.0, 0.99);
    let er = c.end_ratio.clamp(sr + 0.01, 1.0);
    let sx = (sr as f32) * wf_w;
    let ex = (er as f32) * wf_w;

    let mut wsh = Shape::new().view_box(wf_w, wf_h);
    wsh = wsh.line(
        [0.0, mid],
        [wf_w, mid],
        1.0,
        LineCap::Butt,
        set_alpha(theme.text(), 0.14),
    );

    if !c.waveform_peaks.is_empty() {
        let n = c.waveform_peaks.len().max(1);

        for (i, &pk) in c.waveform_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * wf_w;
            let amp = pk.clamp(0.0, 1.0) * (wf_h * 0.44);
            let inside = x >= sx && x <= ex;
            wsh = wsh.line(
                [x, mid - amp],
                [x, mid + amp],
                1.6,
                LineCap::Butt,
                if inside {
                    theme.accent()
                } else {
                    set_alpha(theme.text_muted(), 0.32)
                },
            );
        }
    }

    if sx > 0.5 {
        wsh = wsh.fill(vec![[0.0, 0.0], [sx, 0.0], [sx, wf_h], [0.0, wf_h]], argb(0x66000000));
    }

    if ex < wf_w - 0.5 {
        wsh = wsh.fill(vec![[ex, 0.0], [wf_w, 0.0], [wf_w, wf_h], [ex, wf_h]], argb(0x66000000));
    }

    wsh = wsh.line([sx, 0.0], [sx, wf_h], 2.0, LineCap::Butt, theme.accent());
    wsh = wsh.line([ex, 0.0], [ex, wf_h], 2.0, LineCap::Butt, theme.accent());

    let trim_wf = el()
        .w(wf_w)
        .h(wf_h)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(canvas(wsh).size(wf_w, wf_h))
        .child(
            el().key("rcap/trim-start")
                .absolute((sx - 6.0).clamp(0.0, wf_w - 12.0), 0.0)
                .size(12.0, wf_h)
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        d.data = sr as f32;
                    }
                    Phase::Move => {
                        let hi = (s.client.ext.riffs.capture.end_ratio - 0.01).max(0.0);
                        let nr = (d.data as f64 + (d.dx / wf_w.max(1.0)) as f64).clamp(0.0, hi);
                        s.client.ext.riffs.capture.start_ratio = nr;
                    }
                    Phase::Up => {
                        let sr_now = s.client.ext.riffs.capture.start_ratio;
                        let er_now = s.client.ext.riffs.capture.end_ratio;
                        let rep = s.jam_riff_repeat;
                        s.proto.send(
                            "setRiffPreviewRegion",
                            json!({ "startRatio": sr_now, "endRatio": er_now, "repeat": rep }),
                        );
                    }
                })
                .child(
                    el().absolute(4.0, 4.0)
                        .size(4.0, wf_h - 8.0)
                        .radius(2.0)
                        .fill(theme.accent()),
                ),
        )
        .child(
            el().key("rcap/trim-end")
                .absolute((ex - 6.0).clamp(0.0, wf_w - 12.0), 0.0)
                .size(12.0, wf_h)
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        d.data = er as f32;
                    }
                    Phase::Move => {
                        let lo = (s.client.ext.riffs.capture.start_ratio + 0.01).min(1.0);
                        let nr = (d.data as f64 + (d.dx / wf_w.max(1.0)) as f64).clamp(lo, 1.0);
                        s.client.ext.riffs.capture.end_ratio = nr;
                    }
                    Phase::Up => {
                        let sr_now = s.client.ext.riffs.capture.start_ratio;
                        let er_now = s.client.ext.riffs.capture.end_ratio;
                        let rep = s.jam_riff_repeat;
                        s.proto.send(
                            "setRiffPreviewRegion",
                            json!({ "startRatio": sr_now, "endRatio": er_now, "repeat": rep }),
                        );
                    }
                })
                .child(
                    el().absolute(4.0, 4.0)
                        .size(4.0, wf_h - 8.0)
                        .radius(2.0)
                        .fill(theme.accent()),
                ),
        );

    let trim_sec_a = sr * c.full_duration_sec;
    let trim_sec_b = er * c.full_duration_sec;

    let card = col()
        .key("riff-cap/card")
        .w(s.fit_w(520.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(if is_editing {
                        tr("common.editRiff")
                    } else {
                        tr("jam.recordNewRiff")
                    })
                    .font(theme.title_font(14.5))
                    .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "rcap/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    13.0,
                    false,
                    |s| {
                        if s.client.ext.riffs.capture.active || s.client.ext.riffs.capture.armed {
                            s.proto.send("stopRiffCapture", json!({ "canceled": true }));
                        }

                        s.proto.stop_demo_audio();
                        s.close_all_popovers();
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .flex_wrap()
                .child(
                    skinned_button(
                        "rcap/sync-metro",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        narrow_icon("ui-metronome"),
                        Some("↩ Metro"),
                        None,
                        24.0,
                        9.5,
                        false,
                        |s| {
                            let m = &s.client.ext.metronome;
                            s.client.ext.riffs.capture.tempo_bpm = m.bpm.clamp(30.0, 300.0);
                            s.client.ext.riffs.capture.time_sig_num = m.time_sig_num.max(1);
                            s.client.ext.riffs.capture.time_sig_den = m.time_sig_den.max(1);
                            s.client.set_toast(tr("jam.syncedTempoMeterFromMetronome"));
                        },
                    )
                    .help(tr("jam.copyBpmAndTimeSignature")),
                )
                .child(
                    text("BPM")
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_muted()),
                )
                .child(skinned_button(
                    "rcap/bpm-",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("−5"),
                    Some(28.0),
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.client.ext.riffs.capture.tempo_bpm =
                            (s.client.ext.riffs.capture.tempo_bpm - 5.0).clamp(30.0, 300.0);
                    },
                ))
                .child({
                    let bk = "rcap/bpm-num".to_string();

                    if s.editing_knob.as_ref().is_some_and(|k| k.key == bk) {
                        let ed = &s.editing_knob.as_ref().unwrap().edit;
                        el().w(48.0)
                            .h(22.0)
                            .px(4.0)
                            .center_y()
                            .radius(4.0)
                            .fill(theme.input())
                            .border(1.0, theme.accent())
                            .child(
                                text_input(ed, theme.ui_font(11.0, 700.0))
                                    .single_line()
                                    .label(tr("jam.exactCaptureBpm"))
                                    .color(theme.accent())
                                    .w(40.0)
                                    .autofocus()
                                    .on_edit(|s: &mut AppState| {
                                        if let Some(k) = &mut s.editing_knob {
                                            &mut k.edit
                                        } else {
                                            &mut s.knob_edit_dummy
                                        }
                                    })
                                    .on_submit(|s: &mut AppState, _tx| {
                                        if let Some(k) = s.editing_knob.take()
                                            && let Ok(v) = k.edit.text.trim().parse::<f64>()
                                            && v.is_finite()
                                        {
                                            s.client.ext.riffs.capture.tempo_bpm = v.clamp(30.0, 300.0);
                                        }
                                    })
                                    .on_focus_lost(|s: &mut AppState, _tx| {
                                        if let Some(k) = s.editing_knob.take()
                                            && let Ok(v) = k.edit.text.trim().parse::<f64>()
                                            && v.is_finite()
                                        {
                                            s.client.ext.riffs.capture.tempo_bpm = v.clamp(30.0, 300.0);
                                        }
                                    }),
                            )
                    } else {
                        let cur_b = format!("{:.0}", c.tempo_bpm);
                        el().key("rcap/bpm-disp")
                            .px(4.0)
                            .py(2.0)
                            .radius(4.0)
                            .hover_fill(set_alpha(theme.modal_text(), 0.08))
                            .cursor(Cursor::Text)
                            .help(tr("jam.clickToTypeExactBpm"))
                            .on_press(move |s: &mut AppState| {
                                s.editing_knob = Some(crate::app_state::KnobValueEdit {
                                    key: bk.clone(),
                                    edit: crate::text_field::TextEdit::new(&cur_b),
                                });
                            })
                            .child(
                                text(format!("{:.0}", c.tempo_bpm))
                                    .font(theme.ui_font(12.0, 700.0))
                                    .color(theme.accent()),
                            )
                    }
                })
                .child(skinned_button(
                    "rcap/bpm+",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("+5"),
                    Some(28.0),
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.client.ext.riffs.capture.tempo_bpm =
                            (s.client.ext.riffs.capture.tempo_bpm + 5.0).clamp(30.0, 300.0);
                    },
                ))
                .child(if !is_editing {
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.countIn"))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.modal_text_muted()),
                        )
                        .child(skinned_button(
                            "rcap/ci",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(&format!("{}", c.count_in_bars)),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.client.ext.riffs.capture.count_in_bars =
                                    (s.client.ext.riffs.capture.count_in_bars + 1) % 3;
                            },
                        ))
                        .child(skinned_button(
                            "rcap/click",
                            theme,
                            &s.assets,
                            if c.click_enabled {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("common.click")),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.client.ext.riffs.capture.click_enabled = !s.client.ext.riffs.capture.click_enabled;
                            },
                        ))
                        .child(
                            skinned_button(
                                "rcap/pat",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some(if s.riff_cap_pattern_type == "drum" {
                                    tr("jam.drum")
                                } else {
                                    tr("common.metronome")
                                }),
                                None,
                                24.0,
                                9.5,
                                false,
                                |s| {
                                    s.riff_cap_pattern_type = if s.riff_cap_pattern_type == "drum" {
                                        "click".to_string()
                                    } else {
                                        "drum".to_string()
                                    };
                                },
                            )
                            .help(tr("jam.toggleClickVsDrumRhythm")),
                        )
                } else {
                    el()
                })
                .child(skinned_button(
                    "rcap/ts",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(&format!("{}/{}", c.time_sig_num, c.time_sig_den)),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        let cur = (
                            s.client.ext.riffs.capture.time_sig_num,
                            s.client.ext.riffs.capture.time_sig_den,
                        );

                        let (nn, nd) = match cur {
                            (4, 4) => (3, 4),
                            (3, 4) => (6, 8),
                            (6, 8) => (5, 4),
                            (5, 4) => (7, 8),
                            (7, 8) => (12, 8),
                            _ => (4, 4),
                        };

                        s.client.ext.riffs.capture.time_sig_num = nn;
                        s.client.ext.riffs.capture.time_sig_den = nd;
                    },
                ))
                .child(skinned_button(
                    "rcap/rep",
                    theme,
                    &s.assets,
                    if s.jam_riff_repeat {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-loop"),
                    Some(tr("common.repeat")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.jam_riff_repeat = !s.jam_riff_repeat;
                    },
                )),
        )
        .child(trim_wf)
        .child(fit_row(s, "rcap/trim", || {
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(tr_args(
                        "jam.trimSS",
                        &[
                            ("start", &format!("{:.2}", trim_sec_a)),
                            ("end", &format!("{:.2}", trim_sec_b)),
                            ("startPercent", &format!("{:.0}", sr * 100.0)),
                            ("endPercent", &format!("{:.0}", er * 100.0)),
                        ],
                    ))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(if !is_editing {
                    skinned_button(
                        "rcap/trim-apply",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("jam.cropAudio")),
                        None,
                        22.0,
                        9.5,
                        !c.has_audio || (sr <= 0.001 && er >= 0.999),
                        move |s| {
                            s.proto
                                .send("trimCapturedRiff", json!({ "startRatio": sr, "endRatio": er }));
                        },
                    )
                } else {
                    el()
                })
                .child(skinned_button(
                    "rcap/trim-rst",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("jam.resetTrim")),
                    None,
                    22.0,
                    9.5,
                    false,
                    |s| {
                        s.client.ext.riffs.capture.start_ratio = 0.0;
                        s.client.ext.riffs.capture.end_ratio = 1.0;
                    },
                ))
        }));
    let card = riff_capture_fields::append_riff_capture_fields(s, theme, c, is_editing, sr, er, card);
    el().key("riff-cap/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            let cap = &s.client.ext.riffs.capture;
            let has_unsaved = !cap.editing_riff_id.is_empty()
                || !cap.take_id.is_empty()
                || !s.jam_riff_save_title.text.trim().is_empty()
                || !s.jam_riff_edit_categories.text.trim().is_empty();

            if has_unsaved {
                s.ask_confirm(
                    tr("common.unsavedChanges"),
                    tr("common.discardUnsavedChanges"),
                    tr("common.discard"),
                    crate::app_state::ConfirmAction::DiscardRiffEdit,
                );
            } else {
                if cap.active || cap.armed {
                    s.proto.send("stopRiffCapture", json!({ "canceled": true }));
                }

                s.proto.stop_demo_audio();
                s.close_all_popovers();
            }
        })
        .child(card)
}

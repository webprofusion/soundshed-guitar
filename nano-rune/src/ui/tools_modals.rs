#![allow(dead_code)]

use crate::app_state::{AppState, ConfirmAction, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model_ext::{
    INTONATION_MAX_FRET, IntonationQuality, LooperState, format_intonation_cents, fret_reading, intonation_advice,
    string_advice,
};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, keep_label, narrow_icon};
use crate::ui::widgets::{ButtonLook, dropdown, h_slider, icon_el, rotary_knob, skinned_button, toggle_switch};
use crate::ui_shared;
use rune::{
    Color, Cursor, El, Key, LineCap, ScrollSpec, Shape, Spring, canvas, col, el, row, spacer, text, text_input,
};
use serde_json::json;

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const NOTE_ENHARMONIC: [&str; 12] = [
    "C", "C#/Db", "D", "D#/Eb", "E", "F", "F#/Gb", "G", "G#/Ab", "A", "A#/Bb", "B",
];

// ── Tuner Modal (tuner-modal.html + tuner.ts + tunerIntonationView.ts) ─────────

fn quality_color(q: IntonationQuality, theme: &Theme) -> Color {
    match q {
        IntonationQuality::Excellent | IntonationQuality::Good => theme.success(),
        IntonationQuality::Fair => theme.accent(),
        IntonationQuality::Poor => theme.warning(),
    }
}

pub fn build_tuner_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let t = &s.client.ext.tuner;
    let fret_readout = if t.intonation_mode && t.detected {
        t.intonation
            .current_string()
            .and_then(|st| fret_reading(st.open_frequency, t.frequency))
    } else {
        None
    };

    let active_cents = fret_readout.as_ref().map(|fr| fr.cents).unwrap_or(t.cent_offset);
    let cents = active_cents.clamp(-50.0, 50.0);
    let in_tune = t.detected && active_cents.abs() < 3.0;

    // Flat/sharp mark colour and in-tune tick colour matching tuner.ts & Instruments.cpp.
    let off_pitch_col = argb(0xFFE07848);
    let in_tune_tick_col = argb(0xFF40C080);

    // Main center + adjacent labels (base note only, no octave; fret number in fret mode).
    let (prev_label, main_label, next_label) = if let Some(fr) = &fret_readout {
        let prev = if fr.fret > 0 {
            format!("{}", fr.fret - 1)
        } else {
            String::new()
        };
        let next = if fr.fret < INTONATION_MAX_FRET {
            format!("{}", fr.fret + 1)
        } else {
            String::new()
        };
        (prev, format!("{}", fr.fret), next)
    } else {
        let primary_note = t.note_name.split('/').next().unwrap_or(t.note_name.as_str()).trim();
        let note_idx = NOTE_NAMES.iter().position(|&n| n.eq_ignore_ascii_case(primary_note));
        let prev_note = if t.detected {
            note_idx
                .map(|i| NOTE_ENHARMONIC[(i + 11) % 12])
                .unwrap_or("-")
                .to_string()
        } else {
            "-".to_string()
        };
        let next_note = if t.detected {
            note_idx
                .map(|i| NOTE_ENHARMONIC[(i + 1) % 12])
                .unwrap_or("-")
                .to_string()
        } else {
            "-".to_string()
        };
        let main = if t.detected {
            t.note_name.clone()
        } else {
            "-".to_string()
        };
        (prev_note, main, next_note)
    };

    let card_w = s.fit_w(560.0);
    let compact_face = t.intonation_mode;

    // Signature sliding puck over fixed 60×60 center target ring (tuner.css & Instruments.cpp).
    let track_w = (card_w - 120.0).max(160.0);
    let puck_d = 60.0_f32;
    let puck_r = puck_d * 0.5;
    let left_frac = if t.detected {
        (0.5 + (cents as f32 / 50.0) * 0.45).clamp(0.05, 0.95)
    } else {
        0.5
    };
    let center_x = (track_w * 0.5 - puck_r).max(0.0);
    let puck_x = (left_frac * track_w - puck_r).clamp(0.0, (track_w - puck_d).max(0.0));
    let puck_fill = if !t.detected {
        set_alpha(theme.modal_border(), 0.5)
    } else if in_tune {
        theme.success()
    } else {
        theme.accent()
    };

    if s.tuner_puck_snapped.replace(true) {
        s.tuner_puck_offset.set([puck_x, 0.0]);
    } else {
        s.tuner_puck_offset.snap([puck_x, 0.0]);
    }

    let pitch_track = el()
        .w(track_w)
        .h(80.0)
        // Center horizontal rail (2px)
        .child(el().absolute(0.0, 39.0).w(track_w).h(2.0).fill(theme.modal_border()))
        // Fixed hollow center target ring (60×60)
        .child(
            el().absolute(center_x, 10.0)
                .size(puck_d, puck_d)
                .radius(puck_r)
                .border(3.0, theme.modal_border()),
        )
        // Sliding solid puck (60×60), smoothed via live_offset between ~23 Hz engine readings
        .child(
            el().key("tuner/puck")
                .absolute(0.0, 10.0)
                .live_offset(s.tuner_puck_offset.smooth(Spring::new(0.12, 0.0)))
                .size(puck_d, puck_d)
                .radius(puck_r)
                .fill(puck_fill)
                .border(3.0, theme.modal_bg_raised())
                .shadow(4.0, 12.0, argb(0x66000000)),
        );

    let readout = if !t.detected {
        "-".to_string()
    } else if t.show_hz {
        tr_args("common.hz", &[("value", &format!("{:.1}", t.frequency))])
    } else {
        format!("{:+.1}", active_cents)
    };

    let dir_mark = if !t.detected {
        el().w(24.0)
    } else if in_tune {
        el().w(24.0)
            .center()
            .child(text("✓").font(theme.ui_font(18.0, 700.0)).color(in_tune_tick_col))
    } else {
        el().w(24.0).center().child(
            text(if active_cents < 0.0 { "<" } else { ">" })
                .font(theme.ui_font(18.0, 700.0))
                .color(off_pitch_col),
        )
    };

    // Raised header band matching tuner.css (.tuner-header) & Instruments.cpp
    let header =
        row()
            .w_full()
            .px(20.0)
            .py(14.0)
            .center_y()
            .gap(10.0)
            .fill(theme.modal_bg_raised())
            .child(
                text(tr("common.tuner"))
                    .font(theme.ui_font(16.0, 600.0))
                    .color(theme.modal_text()),
            )
            .child(spacer())
            .child(
                el().key("tuner/intonation")
                    .role("button")
                    .focusable(true)
                    .px(10.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(if t.intonation_mode {
                        theme.accent()
                    } else {
                        theme.input()
                    })
                    .border(
                        1.0,
                        if t.intonation_mode {
                            theme.accent()
                        } else {
                            theme.modal_border()
                        },
                    )
                    .hover_fill(if t.intonation_mode {
                        theme.accent()
                    } else {
                        set_alpha(theme.modal_text(), 0.08)
                    })
                    .cursor(Cursor::Pointer)
                    .help(tr("tuner.checkIntonationSetAnOpen"))
                    .on_press(|s: &mut AppState| {
                        s.client.ext.tuner.intonation_mode = !s.client.ext.tuner.intonation_mode;
                        s.client.ext.tuner.intonation.reference_hz = s.client.ext.tuner.reference_hz;
                    })
                    .child(text(tr("common.intonation")).font(theme.ui_font(12.0, 500.0)).color(
                        if t.intonation_mode {
                            theme.on_accent()
                        } else {
                            theme.modal_text_secondary()
                        },
                    )),
            )
            .child(
                el().key("tuner/mute")
                    .role("button")
                    .focusable(true)
                    .size(28.0, 28.0)
                    .center()
                    .radius(6.0)
                    .hover_fill(set_alpha(theme.modal_text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .help(tr("tuner.muteOutputWhileTuning"))
                    .label(if !t.live_mode {
                        tr("common.muted")
                    } else {
                        tr("common.mute")
                    })
                    .on_press(|s: &mut AppState| {
                        let next_live = !s.client.ext.tuner.live_mode;
                        s.client.ext.tuner.live_mode = next_live;
                        s.proto.tuner_action("setLiveMode", json!({ "liveMode": next_live }));
                    })
                    .child(icon_el(
                        &s.assets,
                        if !t.live_mode { "ui-out-muted" } else { "ui-speaker" },
                        19.0,
                        if !t.live_mode {
                            theme.accent()
                        } else {
                            theme.modal_text_muted()
                        },
                    )),
            )
            .child(
                el().key("tuner/close")
                    .role("button")
                    .focusable(true)
                    .size(28.0, 28.0)
                    .center()
                    .radius(6.0)
                    .hover_fill(set_alpha(theme.modal_text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .help(tr("tuner.closeTuner"))
                    .label(tr("tuner.closeTuner"))
                    .on_press(|s: &mut AppState| {
                        s.tuner_modal_open = false;
                        s.tuner_ref_editing = false;
                        s.client.ext.tuner.intonation.reset_readings();
                        s.client.ext.tuner_cent_history.clear();
                        s.proto.tuner_action("stop", json!({}));
                    })
                    .child(
                        text("×")
                            .font(theme.ui_font(22.0, 400.0))
                            .color(theme.modal_text_muted()),
                    ),
            );

    let main_note_block = col()
        .items_center()
        .gap(0.0)
        .child(if fret_readout.is_some() {
            text(tr_upper("app.fret"))
                .font(theme.ui_font(11.0, 600.0).tracking(1.3))
                .color(theme.modal_text_muted())
        } else {
            el()
        })
        .child(
            text(main_label)
                .font(theme.ui_font(if compact_face { 60.0 } else { 72.0 }, 300.0))
                .color(if t.detected {
                    theme.modal_text()
                } else {
                    theme.modal_text_muted()
                }),
        );

    let display_pad_y = if compact_face { 16.0 } else { 28.0 };
    let note_stage = col()
        .w_full()
        .px(20.0)
        .py(display_pad_y)
        .gap(if compact_face { 10.0 } else { 18.0 })
        .items_center()
        .fill(theme.modal_bg())
        .child(
            row()
                .w_full()
                .px(10.0)
                .center_y()
                .justify_between()
                .child(
                    text("-50")
                        .font(theme.ui_font(14.0, 400.0))
                        .color(theme.modal_text_muted()),
                )
                .child(dir_mark)
                .child(
                    el().min_w(80.0).center().child(
                        text(readout)
                            .font(theme.ui_font(18.0, 400.0))
                            .color(theme.modal_text_secondary()),
                    ),
                )
                .child(
                    text("+50")
                        .font(theme.ui_font(14.0, 400.0))
                        .color(theme.modal_text_muted()),
                ),
        )
        .child(pitch_track)
        .child(
            row()
                .w_full()
                .px(24.0)
                .pt(if compact_face { 4.0 } else { 12.0 })
                .center_y()
                .justify_between()
                .child(
                    el().min_w(60.0).child(
                        text(prev_label)
                            .font(theme.ui_font(24.0, 400.0))
                            .color(theme.modal_text_muted()),
                    ),
                )
                .child(main_note_block)
                .child(
                    el().min_w(60.0).child(
                        row().w_full().justify_end().child(
                            text(next_label)
                                .font(theme.ui_font(24.0, 400.0))
                                .color(theme.modal_text_muted()),
                        ),
                    ),
                ),
        );

    let mut scroll_body = col().w_full().child(note_stage);

    // 1:1 WebView & Nano Q Guided Intonation Check panel (`tunerIntonationView.ts` + `IntonationPanel.cpp`)
    if t.intonation_mode {
        let it = &t.intonation;
        let cur_str = it.current_string();
        let candidate = it.candidate();
        let in_fret_phase = cur_str.is_some();

        let hint_msg = if !in_fret_phase {
            if let Some((cname, _, ccents)) = &candidate {
                tr_args(
                    "tuner.heardSetItAsThe",
                    &[("name", &cname), ("cents", &format_intonation_cents(*ccents))],
                )
            } else {
                tr("tuner.tuneAnOpenStringPick").to_string()
            }
        } else {
            let sname = cur_str.map(|st| st.name.as_str()).unwrap_or("");

            if it.off_string {
                tr_args(
                    "tuner.thatNoteIsntOnThe",
                    &[("name", &sname), ("kIntonationMaxFret", &INTONATION_MAX_FRET)],
                )
            } else {
                tr_args("tuner.playTheStringAtAny", &[("name", &sname)])
            }
        };

        let mut int_panel = col()
            .w_full()
            .px(20.0)
            .pt(14.0)
            .pb(16.0)
            .gap(10.0)
            .fill(theme.modal_bg())
            .child(
                text(hint_msg)
                    .font(theme.ui_font(12.5, 400.0))
                    .color(theme.modal_text_secondary())
                    .w_full()
                    .wrap(),
            );

        // 1. Live steady measurement card (4px left quality stripe, matching tuner.css:506-540)
        if in_fret_phase {
            if let Some(m) = &it.measurement {
                let qcol = quality_color(m.quality, theme);
                let fret_lbl = if m.fret == 0 {
                    tr("common.open").to_string()
                } else {
                    tr_args("common.fret", &[("fretFrom", &m.fret)])
                };
                let adv = intonation_advice(m.fret, m.cents);
                int_panel = int_panel.child(
                    row()
                        .w_full()
                        .radius(10.0)
                        .clip_rounded(10.0)
                        .fill(theme.modal_bg_raised())
                        .border(1.0, theme.modal_border())
                        .child(el().w(4.0).h_full().fill(qcol))
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(0.0)
                                .px(14.0)
                                .py(10.0)
                                .center_y()
                                .gap(12.0)
                                .child(
                                    text(fret_lbl)
                                        .font(theme.ui_font(16.0, 600.0))
                                        .color(theme.modal_text()),
                                )
                                .child(
                                    text(format_intonation_cents(m.cents))
                                        .font(theme.ui_font(16.0, 400.0))
                                        .color(theme.modal_text()),
                                )
                                .child(spacer())
                                .child(text(m.quality.label()).font(theme.ui_font(13.0, 600.0)).color(qcol)),
                        ),
                );

                // 2. Advice paragraph outside the result card (tuner-modal.html:46)
                if !adv.is_empty() {
                    int_panel = int_panel.child(
                        text(adv)
                            .font(theme.ui_font(12.5, 400.0))
                            .color(theme.modal_text_secondary())
                            .w_full()
                            .wrap(),
                    );
                }
            } else {
                int_panel = int_panel.child(
                    row()
                        .w_full()
                        .radius(10.0)
                        .clip_rounded(10.0)
                        .fill(theme.modal_bg_raised())
                        .border(1.0, theme.modal_border())
                        .child(el().w(4.0).h_full().fill(theme.modal_border()))
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(0.0)
                                .px(14.0)
                                .py(10.0)
                                .center_y()
                                .gap(12.0)
                                .child(
                                    text(tr("common.fret2"))
                                        .font(theme.ui_font(15.0, 600.0))
                                        .color(theme.modal_text_muted()),
                                )
                                .child(spacer())
                                .child(
                                    text(tr("tuner.waitingForASteadyNote"))
                                        .font(theme.ui_font(12.5, 400.0))
                                        .color(theme.modal_text_muted()),
                                ),
                        ),
                );
            }
        }

        // 3. Action buttons row (tuner-modal.html:47-51)
        let mut action_row = row().w_full().center_y().gap(8.0).flex_wrap();

        if !in_fret_phase {
            let set_lbl = candidate
                .as_ref()
                .map(|(n, _, _)| tr_args("tuner.setAsOpenString", &[("name", n)]))
                .unwrap_or_else(|| tr("tuner.setOpenString").to_string());
            action_row = action_row.child(skinned_button(
                "tuner/int-open",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(&set_lbl),
                None,
                30.0,
                12.5,
                candidate.is_none(),
                |s| {
                    s.client.ext.tuner.intonation.set_open_string();
                },
            ));
        } else {
            action_row = action_row.child(skinned_button(
                "tuner/int-new-str",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.newString")),
                None,
                30.0,
                12.5,
                false,
                |s| {
                    s.client.ext.tuner.intonation.new_string();
                },
            ));
        }

        if !it.strings.is_empty() {
            action_row = action_row.child(skinned_button(
                "tuner/int-clear",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.clearResults")),
                None,
                30.0,
                12.5,
                false,
                |s| {
                    s.client.ext.tuner.intonation.clear();
                },
            ));
        }

        int_panel = int_panel.child(action_row);

        // 4. Per-string checked frets summary (tuner.css:586-645)
        if !it.strings.is_empty() {
            let mut str_list = col().w_full().max_h(180.0).gap(6.0).scroll(ScrollSpec::default());

            for (s_idx, st) in it.strings.iter().enumerate() {
                let is_cur = it.current_index == Some(s_idx);
                let mut fret_chips = row().gap(5.0).center_y().flex_wrap().w(0.0).grow(1.0).min_w(0.0);

                if st.frets.is_empty() {
                    fret_chips = fret_chips.child(
                        text(tr("tuner.noFretsCheckedYet"))
                            .font(theme.ui_font(12.0, 400.0))
                            .color(theme.modal_text_muted()),
                    );
                } else {
                    for fr in &st.frets {
                        let qcol = quality_color(fr.quality, theme);
                        fret_chips = fret_chips.child(
                            row()
                                .px(7.0)
                                .py(2.0)
                                .gap(4.0)
                                .center_y()
                                .radius(999.0)
                                .border(1.0, qcol)
                                .child(
                                    text(format!("{}", fr.fret))
                                        .font(theme.ui_font(12.0, 700.0))
                                        .color(qcol),
                                )
                                .child(
                                    text(format_intonation_cents(fr.cents))
                                        .font(theme.ui_font(12.0, 400.0))
                                        .color(theme.modal_text()),
                                ),
                        );
                    }
                }

                let diag = string_advice(&st.frets);
                let mut srow = col()
                    .w_full()
                    .px(8.0)
                    .py(6.0)
                    .gap(4.0)
                    .radius(8.0)
                    .fill(if is_cur {
                        theme.modal_bg_raised()
                    } else {
                        Color::TRANSPARENT
                    })
                    .border(
                        1.0,
                        if is_cur {
                            theme.modal_border()
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(10.0)
                            .child(
                                text(st.name.as_str())
                                    .font(theme.ui_font(13.0, 600.0))
                                    .color(theme.modal_text())
                                    .w(36.0),
                            )
                            .child(fret_chips),
                    );

                if !diag.is_empty() {
                    srow = srow.child(
                        row().w_full().pl(46.0).child(
                            text(diag.join(" "))
                                .font(theme.ui_font(12.0, 400.0))
                                .color(theme.modal_text_secondary())
                                .w_full()
                                .wrap(),
                        ),
                    );
                }

                str_list = str_list.child(srow);
            }

            int_panel = int_panel.child(str_list);
        }

        scroll_body = scroll_body
            .child(el().w_full().h(1.0).fill(theme.modal_border()))
            .child(int_panel);
    }

    // Joined Cents | Hz unit buttons (tuner.css:338-366)
    let unit_group = row()
        .radius(6.0)
        .clip_rounded(6.0)
        .border(1.0, theme.modal_border())
        .child(
            el().key("tuner/cents")
                .role("button")
                .focusable(true)
                .px(14.0)
                .h(32.0)
                .center()
                .fill(if !t.show_hz { theme.accent() } else { theme.input() })
                .hover_fill(if !t.show_hz {
                    theme.accent()
                } else {
                    set_alpha(theme.modal_text(), 0.08)
                })
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.client.ext.tuner.show_hz = false)
                .child(
                    text(tr("common.cents"))
                        .font(theme.ui_font(13.0, 500.0))
                        .color(if !t.show_hz {
                            theme.on_accent()
                        } else {
                            theme.modal_text()
                        }),
                ),
        )
        .child(el().w(1.0).h(32.0).fill(theme.modal_border()))
        .child(
            el().key("tuner/hz")
                .role("button")
                .focusable(true)
                .px(14.0)
                .h(32.0)
                .center()
                .fill(if t.show_hz { theme.accent() } else { theme.input() })
                .hover_fill(if t.show_hz {
                    theme.accent()
                } else {
                    set_alpha(theme.modal_text(), 0.08)
                })
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.client.ext.tuner.show_hz = true)
                .child(text("Hz").font(theme.ui_font(13.0, 500.0)).color(if t.show_hz {
                    theme.on_accent()
                } else {
                    theme.modal_text()
                })),
        );

    // Joined reference frequency numeric input + vertical ▲/▼ spinner (tuner.css:377-428)
    let ref_value_box = if s.tuner_ref_editing {
        row().w(70.0).h(32.0).px(6.0).center_y().fill(theme.input()).child(
            text_input(&s.tuner_ref_edit, theme.ui_font(13.5, 500.0))
                .single_line()
                .label(tr("app.a4ReferenceHz"))
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .autofocus()
                .on_edit(|s: &mut AppState| &mut s.tuner_ref_edit)
                .on_submit(|s: &mut AppState, _tx| {
                    if let Some(v) = crate::ui::widgets::parse_typed_number(&s.tuner_ref_edit.text) {
                        let rf = (v.clamp(400.0, 480.0) * 10.0).round() / 10.0;
                        s.client.ext.tuner.reference_hz = rf;
                        s.client.ext.tuner.intonation.reference_hz = rf;
                        s.proto
                            .tuner_action("setReference", json!({ "referenceFrequency": rf }));
                    }

                    s.tuner_ref_editing = false;
                })
                .on_key(|s: &mut AppState, ev, _tx| {
                    if ev.key == Key::Escape {
                        s.tuner_ref_editing = false;
                        true
                    } else {
                        false
                    }
                }),
        )
    } else {
        let cur_rf = t.reference_hz;
        el().key("tuner/ref-val")
            .w(70.0)
            .h(32.0)
            .center()
            .fill(theme.input())
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Text)
            .help(tr("app.clickToTypeCustomA4"))
            .on_press(move |s: &mut AppState| {
                s.tuner_ref_edit = crate::text_field::TextEdit::new(&format!("{cur_rf:.1}"));
                s.tuner_ref_editing = true;
            })
            .child(
                text(format!("{:.1}", t.reference_hz))
                    .font(theme.ui_font(14.0, 400.0))
                    .color(theme.modal_text()),
            )
    };

    let ref_spinner = row()
        .radius(6.0)
        .clip_rounded(6.0)
        .border(
            1.0,
            if s.tuner_ref_editing {
                theme.accent()
            } else {
                theme.modal_border()
            },
        )
        .child(ref_value_box)
        .child(el().w(1.0).h(32.0).fill(theme.modal_border()))
        .child(
            col()
                .w(24.0)
                .h(32.0)
                .fill(theme.input())
                .child(
                    el().key("tuner/ref-inc")
                        .role("button")
                        .focusable(true)
                        .w_full()
                        .h(15.5)
                        .center()
                        .hover_fill(set_alpha(theme.modal_text(), 0.1))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            let rf = ((s.client.ext.tuner.reference_hz + 0.1) * 10.0).round() / 10.0;
                            let rf = rf.clamp(400.0, 480.0);
                            s.client.ext.tuner.reference_hz = rf;
                            s.client.ext.tuner.intonation.reference_hz = rf;
                            s.proto
                                .tuner_action("setReference", json!({ "referenceFrequency": rf }));
                        })
                        .child(
                            text("▲")
                                .font(theme.ui_font(8.0, 600.0))
                                .color(theme.modal_text_secondary()),
                        ),
                )
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(
                    el().key("tuner/ref-dec")
                        .role("button")
                        .focusable(true)
                        .w_full()
                        .h(15.5)
                        .center()
                        .hover_fill(set_alpha(theme.modal_text(), 0.1))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            let rf = ((s.client.ext.tuner.reference_hz - 0.1) * 10.0).round() / 10.0;
                            let rf = rf.clamp(400.0, 480.0);
                            s.client.ext.tuner.reference_hz = rf;
                            s.client.ext.tuner.intonation.reference_hz = rf;
                            s.proto
                                .tuner_action("setReference", json!({ "referenceFrequency": rf }));
                        })
                        .child(
                            text("▼")
                                .font(theme.ui_font(8.0, 600.0))
                                .color(theme.modal_text_secondary()),
                        ),
                ),
        );

    // Raised footer controls bar (tuner.css:323-336): [Cents|Hz]   [Toggle] Live Tuner   [440.0][▲▼]
    let controls = row()
        .w_full()
        .px(20.0)
        .py(16.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .fill(theme.modal_bg_raised())
        .child(unit_group)
        .child(
            row()
                .center_y()
                .gap(8.0)
                .child(toggle_switch("tuner/live", theme, t.live_mode, false, |s| {
                    let lm = !s.client.ext.tuner.live_mode;
                    s.client.ext.tuner.live_mode = lm;
                    s.proto.tuner_action("setLiveMode", json!({ "liveMode": lm }));
                }))
                .child(
                    text(tr("common.liveTuner"))
                        .font(theme.ui_font(13.0, 400.0))
                        .color(theme.modal_text_secondary()),
                ),
        )
        .child(ref_spinner);

    let ideal_h = if t.intonation_mode { 530.0 } else { 396.0 };
    let body = col()
        .key("tuner/card")
        .w(card_w)
        .h(s.fit_h(ideal_h))
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(scroll_body),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(controls);

    el().key("tuner/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            s.tuner_modal_open = false;
            s.tuner_ref_editing = false;
            s.client.ext.tuner.intonation.reset_readings();
            s.client.ext.tuner_cent_history.clear();
            s.proto.tuner_action("stop", json!({}));
        })
        .child(body)
}

// ── Metronome Modal (metronome-modal.html + metronome.ts) ──────────────────────

/// A grouping such as "2+2+3" as beat counts, or empty when it is malformed or does not add
/// up to the bar: the engine drops an unusable grouping (MetronomeSupport.h, metronomeMeters.ts).
pub fn parse_grouping(grouping: &str, beats: usize) -> Vec<usize> {
    let parts: Vec<&str> = grouping
        .split(|c: char| c == '+' || c == ',' || c == '-' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    let mut groups = Vec::new();

    for part in parts {
        match part.parse::<usize>() {
            Ok(v) if v > 0 => groups.push(v),
            _ => return Vec::new(),
        }
    }

    if groups.iter().sum::<usize>() == beats {
        groups
    } else {
        Vec::new()
    }
}

/// The groups a meter falls into: its grouping, else threes for a compound x/8 meter.
fn meter_groups(beats: usize, den: i32, grouping: &str) -> Vec<usize> {
    let parsed = parse_grouping(grouping, beats);

    if !parsed.is_empty() {
        return parsed;
    }

    if den == 8 && beats > 3 && beats % 3 == 0 {
        return vec![3; beats / 3];
    }

    Vec::new()
}

/// Beat indexes that start a group after the first (where the grid leaves a gap).
pub fn group_heads(num: i32, den: i32, grouping: &str) -> Vec<usize> {
    let beats = (num.max(1) as usize).min(16);
    let groups = meter_groups(beats, den, grouping);
    let mut heads = Vec::new();
    let mut cursor = 0;

    for g in groups.iter().take(groups.len().saturating_sub(1)) {
        cursor += g;

        if cursor > 0 && cursor < beats {
            heads.push(cursor);
        }
    }

    heads
}

/// The engine's default accents for a meter: beat 1 accented, later group heads medium, the
/// rest normal. Must match MetronomeSupport.h, or the grid shows one bar and the click plays another.
pub fn default_beat_pattern_for(num: i32, den: i32, grouping: &str) -> Vec<String> {
    let beats = (num.max(1) as usize).min(16);
    let mut pat = vec!["normal".to_string(); beats];
    pat[0] = "accent".to_string();

    for head in group_heads(num, den, grouping) {
        pat[head] = "medium".to_string();
    }

    pat
}

#[cfg(test)]
mod meter_tests {
    use super::*;

    #[test]
    fn default_patterns_follow_the_engine() {
        let p = |n, d, g| {
            default_beat_pattern_for(n, d, g)
                .iter()
                .map(|l| l.chars().next().unwrap())
                .collect::<String>()
        };
        assert_eq!(p(4, 4, ""), "annn");
        assert_eq!(p(5, 4, ""), "annnn");
        assert_eq!(p(6, 8, ""), "annmnn");
        assert_eq!(p(7, 8, "2+2+3"), "anmnmnn");
        assert_eq!(p(5, 8, "3+2"), "annmn");
        assert_eq!(p(7, 8, "3+3"), "annnnnn"); // does not add up: dropped
    }
}

pub fn build_metronome_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let mt = &s.client.ext.metronome;
    let editable = mt.editable;

    // The web UI's meters (metronomeMeters.ts), grouped odd meters included, plus a few more.
    let time_sigs: &[(&str, i32, i32, &str)] = &[
        ("2/4", 2, 4, ""),
        ("3/4", 3, 4, ""),
        ("4/4", 4, 4, ""),
        ("5/4", 5, 4, ""),
        ("6/4", 6, 4, ""),
        ("7/4", 7, 4, ""),
        ("8/4", 8, 4, ""),
        ("9/4", 9, 4, ""),
        ("10/4", 10, 4, ""),
        ("11/4", 11, 4, ""),
        ("12/4", 12, 4, ""),
        ("13/4", 13, 4, ""),
        ("2/2", 2, 2, ""),
        ("3/2", 3, 2, ""),
        ("3/8", 3, 8, ""),
        ("6/8", 6, 8, ""),
        ("9/8", 9, 8, ""),
        ("12/8", 12, 8, ""),
        ("5/8 (3+2)", 5, 8, "3+2"),
        ("5/8 (2+3)", 5, 8, "2+3"),
        ("7/8 (3+2+2)", 7, 8, "3+2+2"),
        ("7/8 (2+3+2)", 7, 8, "2+3+2"),
        ("7/8 (2+2+3)", 7, 8, "2+2+3"),
        ("11/8 (3+3+3+2)", 11, 8, "3+3+3+2"),
        ("7/16 (2+2+3)", 7, 16, "2+2+3"),
    ];
    let sounds: Vec<(String, String)> = if !mt.click_types.is_empty() {
        mt.click_types.clone()
    } else {
        vec![
            ("click".into(), tr("common.click").into()),
            ("woodblock".into(), tr("app.woodblock").into()),
            ("beep".into(), tr("app.synthBeep").into()),
            ("drum".into(), tr("common.drumKit").into()),
        ]
    };
    let subdivs: Vec<(String, i32)> = if !mt.subdivisions.is_empty() {
        mt.subdivisions.clone()
    } else {
        vec![
            ("1/4".into(), 1),
            ("1/8".into(), 2),
            ("1/8T".into(), 3),
            ("1/16".into(), 4),
            ("1/16T".into(), 6),
            ("1/32".into(), 8),
        ]
    };
    let ticks_per_beat = subdivs
        .iter()
        .find(|(id, _)| id == &mt.subdivision)
        .map(|(_, t)| (*t).max(1))
        .unwrap_or(1);

    // Time signature, sound and rhythm as dropdowns, as the WebView's metronome selects.
    let label = |t: &str| {
        text(t)
            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
            .color(theme.modal_text_muted())
    };
    let ts_cur = time_sigs
        .iter()
        .position(|&(_, n, d, g)| mt.time_sig_num == n && mt.time_sig_den == d && mt.grouping == g);
    let ts_lbl = ts_cur
        .map(|i| time_sigs[i].0.to_string())
        .unwrap_or_else(|| format!("{}/{}", mt.time_sig_num, mt.time_sig_den));
    let ts_list: Vec<(i32, i32, &'static str)> = time_sigs.iter().map(|&(_, n, d, g)| (n, d, g)).collect();
    let mut ts_dd = dropdown(
        "metro/ts",
        s,
        theme,
        &ts_lbl,
        Some(166.0),
        32.0,
        time_sigs
            .iter()
            .enumerate()
            .map(|(i, &(l, ..))| DropdownItem::new(l, ts_cur == Some(i)))
            .collect(),
        move |s, i| {
            let (num, den, grouping) = ts_list[i];
            let m = &mut s.client.ext.metronome;
            m.time_sig_num = num;
            m.time_sig_den = den;
            // The grouping goes with the meter; a stale one would no longer add up.
            m.grouping = grouping.to_string();
            m.beat_pattern = default_beat_pattern_for(num, den, grouping);
            s.proto.send_metronome(m);
        },
    );

    if !editable {
        ts_dd = ts_dd.opacity(0.45).disabled(true);
    }

    let snd_lbl = sounds
        .iter()
        .find(|(id, _)| mt.click_type.eq_ignore_ascii_case(id))
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| mt.click_type.clone());
    let snd_items = sounds
        .iter()
        .map(|(id, l)| DropdownItem::new(l.clone(), mt.click_type.eq_ignore_ascii_case(id)))
        .collect();
    let snd_ids: Vec<String> = sounds.iter().map(|(id, _)| id.clone()).collect();
    let mut sound_dd = dropdown(
        "metro/snd",
        s,
        theme,
        &snd_lbl,
        Some(166.0),
        32.0,
        snd_items,
        move |s, i| {
            s.client.ext.metronome.click_type = snd_ids[i].clone();
            s.proto.send_metronome(&s.client.ext.metronome);
        },
    );

    if !editable {
        sound_dd = sound_dd.opacity(0.45).disabled(true);
    }

    let subdiv_ids: Vec<String> = subdivs.iter().map(|(id, _)| id.clone()).collect();
    let mut sub_dd = dropdown(
        "metro/sub",
        s,
        theme,
        &mt.subdivision,
        Some(130.0),
        32.0,
        subdivs
            .iter()
            .map(|(d, _)| DropdownItem::new(d.as_str(), mt.subdivision == *d))
            .collect(),
        move |s, i| {
            if let Some(id) = subdiv_ids.get(i) {
                s.client.ext.metronome.subdivision = id.clone();
                s.proto.send_metronome(&s.client.ext.metronome);
            }
        },
    );

    if !editable {
        sub_dd = sub_dd.opacity(0.45).disabled(true);
    }

    // Beat dots (the WebView's), sized by accent; a press cycles accent → medium → normal → silent.
    let beat_count = mt.beat_pattern.len().max(mt.time_sig_num.max(1) as usize);
    let heads = group_heads(mt.time_sig_num, mt.time_sig_den, &mt.grouping);
    let mut beat_dots = row().gap(10.0).items_start().justify_center().flex_wrap().py(4.0);

    for i in 0..beat_count {
        if i != 0 && heads.contains(&i) {
            beat_dots = beat_dots.child(el().w(14.0));
        }

        let lvl = mt.beat_pattern.get(i).map(|s| s.as_str()).unwrap_or("normal");
        let is_now = mt.enabled && mt.current_beat == i as i32;

        let (d, fill) = match lvl {
            "accent" => (22.0, theme.modal_text()),
            "medium" => (19.0, set_alpha(theme.modal_text(), 0.7)),
            "silent" => (16.0, Color::TRANSPARENT),
            _ => (16.0, set_alpha(theme.modal_text(), 0.45)),
        };

        let draw_d = if is_now {
            d * if lvl == "silent" { 1.1 } else { 1.2 }
        } else {
            d
        };
        let draw_fill = if is_now && lvl != "silent" {
            theme.accent()
        } else {
            fill
        };

        let mut dot = el()
            .key(format!("metro/beat/{i}"))
            .size(28.0, 28.0)
            .center()
            .help(tr_args("metronome.beat", &[("index", &(i + 1)), ("level", &lvl)]))
            .child(el().size(draw_d, draw_d).radius(draw_d * 0.5).fill(draw_fill).border(
                2.0,
                if is_now {
                    theme.accent()
                } else if lvl == "silent" {
                    theme.modal_border()
                } else {
                    Color::TRANSPARENT
                },
            ));

        if editable {
            dot = dot.cursor(Cursor::Pointer).on_press(move |s: &mut AppState| {
                let m = &mut s.client.ext.metronome;

                if m.beat_pattern.len() <= i {
                    m.beat_pattern.resize(i + 1, "normal".to_string());
                }

                m.beat_pattern[i] = match m.beat_pattern[i].as_str() {
                    "accent" => "medium",
                    "medium" => "normal",
                    "normal" => "silent",
                    _ => "accent",
                }
                .to_string();
                s.proto.send_metronome(m);
            });
        } else {
            dot = dot.opacity(0.45);
        }

        // Ticks under a beat: one per subdivision AFTER the beat itself (ticks_per_beat - 1).
        if ticks_per_beat > 1 {
            let mut ticks_row = row().gap(3.0).center();

            for _t in 1..ticks_per_beat.min(8) {
                ticks_row = ticks_row.child(
                    el().size(3.0, 3.0)
                        .radius(1.5)
                        .fill(set_alpha(theme.modal_text_muted(), 0.7)),
                );
            }

            beat_dots = beat_dots.child(col().items_center().gap(4.0).child(dot).child(ticks_row));
        } else {
            beat_dots = beat_dots.child(dot);
        }
    }

    let mut vol_knob = rotary_knob(
        "metro/vol",
        theme,
        &s.assets,
        36.0,
        ((mt.volume_db + 60.0) / 72.0).clamp(0.0, 1.0) as f32,
        48.0 / 72.0,
        tr_upper("common.volume"),
        &format!("{:.1} dB", mt.volume_db),
        None,
        move |s, norm| {
            if !s.client.ext.metronome.editable {
                return;
            }

            s.client.ext.metronome.volume_db = (norm as f64) * 72.0 - 60.0;
            s.proto.send_metronome(&s.client.ext.metronome);
        },
    );

    if !editable {
        vol_knob = vol_knob.opacity(0.45);
    }

    let pan_txt = if mt.pan.abs() < 0.015 {
        "C".to_string()
    } else if mt.pan < 0.0 {
        format!("{:.0} L", (-mt.pan * 100.0).round())
    } else {
        format!("{:.0} R", (mt.pan * 100.0).round())
    };
    let mut pan_knob = rotary_knob(
        "metro/pan",
        theme,
        &s.assets,
        36.0,
        ((mt.pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32,
        0.5,
        tr_upper("common.pan"),
        &pan_txt,
        None,
        move |s, norm| {
            if !editable {
                return;
            }

            s.client.ext.metronome.pan = (norm as f64) * 2.0 - 1.0;
            s.proto.send_metronome(&s.client.ext.metronome);
        },
    );

    if !editable {
        pan_knob = pan_knob.opacity(0.45);
    }

    let bpm_display = if s.metronome_bpm_editing {
        row()
            .w(150.0)
            .h(56.0)
            .px(8.0)
            .center_y()
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.accent())
            .child(
                text_input(&s.metronome_bpm_edit, theme.ui_font(42.0, 600.0))
                    .single_line()
                    .label("BPM")
                    .color(theme.accent())
                    .grow(1.0)
                    .min_w(0.0)
                    .autofocus()
                    .on_edit(|s: &mut AppState| &mut s.metronome_bpm_edit)
                    .on_submit(|s: &mut AppState, _tx| {
                        if let Some(v) = crate::ui::widgets::parse_typed_number(&s.metronome_bpm_edit.text) {
                            s.proto.set_metronome_bpm(&mut s.client, v.round().clamp(30.0, 300.0));
                        }

                        s.metronome_bpm_editing = false;
                    })
                    .on_key(|s: &mut AppState, ev, _tx| {
                        if ev.key == Key::Escape {
                            s.metronome_bpm_editing = false;
                            true
                        } else {
                            false
                        }
                    }),
            )
    } else {
        let cur_bpm = mt.bpm;
        el().key("metro/bpm-val")
            .min_w(140.0)
            .px(6.0)
            .py(2.0)
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(if editable { Cursor::Text } else { Cursor::Default })
            .help(tr("jam.clickToTypeExactBpm"))
            .on_press(move |s: &mut AppState| {
                if editable {
                    s.metronome_bpm_edit = crate::text_field::TextEdit::new(&format!("{:.0}", cur_bpm.round()));
                    s.metronome_bpm_editing = true;
                }
            })
            .child(
                text(format!("{:.0}", mt.bpm.round()))
                    .font(theme.ui_font(48.0, 600.0))
                    .color(theme.modal_text()),
            )
    };

    let round = |key: &str, d: f32| {
        el().key(key)
            .role("button")
            .size(d, d)
            .radius(d * 0.5)
            .center()
            .fill(theme.modal_bg_raised())
            .border(2.0, theme.modal_border())
            .hover_border(theme.accent())
    };
    let mut tap_btn = round("metro/tap", 62.0).help(tr("app.tapTheTempo")).child(
        text(tr("common.tap"))
            .font(theme.ui_font(12.0, 600.0).tracking(1.0))
            .color(theme.modal_text_secondary()),
    );

    if editable {
        tap_btn = tap_btn
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| {
                if let Some(bpm) = s.client.ext.metronome.record_tap() {
                    s.proto.set_metronome_bpm(&mut s.client, bpm);
                }
            });
    } else {
        tap_btn = tap_btn.opacity(0.45);
    }

    // WebView/Nano Q: Play circle stays dark-filled; border and icon turn accent while running.
    let mut play_btn = round("metro/play", 64.0)
        .border(
            2.0,
            if mt.enabled {
                theme.accent()
            } else {
                theme.modal_border()
            },
        )
        .help(if mt.enabled {
            tr("common.stop")
        } else {
            tr("common.start")
        })
        .child(icon_el(
            &s.assets,
            if mt.enabled { "ui-stop" } else { "ui-play" },
            18.0,
            if mt.enabled { theme.accent() } else { theme.modal_text() },
        ));

    if editable {
        play_btn = play_btn
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| s.proto.toggle_metronome(&mut s.client));
    } else {
        play_btn = play_btn.opacity(0.45);
    }

    let step = |key: &'static str, icon: &'static str, delta: f64| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some(icon),
            None,
            Some(28.0),
            24.0,
            10.0,
            !editable,
            move |s| {
                let b = (s.client.ext.metronome.bpm + delta).clamp(30.0, 300.0);
                s.proto.set_metronome_bpm(&mut s.client, b);
            },
        )
    };
    let field = |lbl: &str, ctl: El| col().gap(6.0).child(label(lbl)).child(ctl);
    // metronome.ts: "Host tempo" when the host drives it, otherwise "Standalone" (shown upper-case).
    let source_lbl = if mt.source == "host" || !editable {
        tr_upper("metronome.hostTempo").to_string()
    } else {
        tr_upper("metronome.standalone").to_string()
    };

    let card = col()
        .key("metro/card")
        .w(s.fit_w(760.0))
        .h(s.fit_h(440.0))
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .px(22.0)
                .py(14.0)
                .center_y()
                .gap(12.0)
                .fill(theme.modal_bg_raised())
                .child(
                    text(tr("common.metronome"))
                        .font(theme.ui_font(16.0, 600.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    text(source_lbl)
                        .font(theme.ui_font(11.0, 600.0).tracking(0.8))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    el().key("metro/close")
                        .role("button")
                        .focusable(true)
                        .size(28.0, 28.0)
                        .center()
                        .radius(6.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            s.metronome_modal_open = false;
                            s.metronome_bpm_editing = false;
                        })
                        .child(
                            text("×")
                                .font(theme.ui_font(22.0, 400.0))
                                .color(theme.modal_text_muted()),
                        ),
                ),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .px(22.0)
                .py(18.0)
                .gap(16.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .gap(16.0)
                        .flex_wrap()
                        .child(el().min_w(100.0).center().child(vol_knob))
                        .child(field(tr_upper("common.timeSignature"), ts_dd))
                        .child(field(tr_upper("metronome.sound"), sound_dd))
                        .child(el().min_w(100.0).center().child(pan_knob)),
                )
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(20.0)
                        .flex_wrap()
                        .child(
                            col().gap(6.0).child(label("BPM")).child(
                                row()
                                    .center_y()
                                    .gap(8.0)
                                    .child(
                                        col()
                                            .gap(4.0)
                                            .child(step("metro/bpm+1", "ui-caret-up", 1.0))
                                            .child(step("metro/bpm-1", "ui-caret", -1.0)),
                                    )
                                    .child(bpm_display),
                            ),
                        )
                        .child(tap_btn)
                        .child(field(tr_upper("common.rhythm"), sub_dd))
                        .child(spacer())
                        .child(play_btn),
                )
                .child(beat_dots)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .flex_wrap()
                        .child(
                            text(if mt.enabled {
                                tr("metronome.running")
                            } else {
                                tr("common.stopped")
                            })
                            .font(theme.ui_font(12.0, 500.0))
                            .color(theme.modal_text()),
                        )
                        .child(spacer())
                        .child(
                            text(tr("metronome.clickABeatToCycle"))
                                .font(theme.ui_font(11.0, 400.0))
                                .color(theme.modal_text_secondary()),
                        ),
                ),
        );

    el().key("metro/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            s.metronome_modal_open = false;
            s.metronome_bpm_editing = false;
        })
        .child(card)
}

// ── MIDI & Automation Modal (midi-modal.html + automationPanel.ts) ─────────────

fn next_automation_slot_id(slots: &[crate::model_ext::AutomationSlot], prefix: &str) -> String {
    let mut n = 1usize;

    loop {
        let cand = format!("{prefix}.{n}");

        if !slots.iter().any(|s| s.slot_id == cand) {
            return cand;
        }

        n += 1;
    }
}

const MAX_AUTOMATION_SLOTS: usize = 16;

fn find_or_create_slot_for_target(
    s: &mut AppState,
    address: &str,
    node_selector: &str,
    preset_id: &str,
    label: &str,
) -> Option<String> {
    if let Some(existing) = s
        .client
        .ext
        .automation
        .slots
        .iter()
        .find(|sl| sl.address == address && sl.node_selector == node_selector && sl.preset_id == preset_id)
    {
        return Some(existing.slot_id.clone());
    }

    let custom_count = s.client.ext.automation.slots.iter().filter(|sl| !sl.is_default).count();

    if custom_count >= MAX_AUTOMATION_SLOTS {
        s.client.set_toast(tr_args(
            "midi.allCustomSlotsInUse",
            &[("maxCustomSlots", &MAX_AUTOMATION_SLOTS)],
        ));
        return None;
    }

    let prefix = if preset_id.is_empty() { "custom" } else { "preset" };
    let slot_id = next_automation_slot_id(&s.client.ext.automation.slots, prefix);
    let mut payload = json!({
        "slotId": slot_id,
        "label": label,
        "address": address,
    });

    if !node_selector.is_empty() {
        payload["nodeSelector"] = json!(node_selector);
    }

    if !preset_id.is_empty() {
        payload["presetId"] = json!(preset_id);
    }

    s.proto.send("setAutomationSlot", payload);
    Some(slot_id)
}

fn midi_mode_label(mode: i32) -> &'static str {
    match mode {
        1 => tr("midi.rel"),
        2 => tr("common.toggle"),
        3 => tr("midi.pickup"),
        _ => tr("midi.abs"),
    }
}

pub fn build_midi_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let auto = &s.client.ext.automation;
    let tab_btn = |idx: usize, label: &'static str| {
        let active = s.midi_modal_tab == idx;
        col()
            .key(format!("midi/tab/{idx}"))
            .role("tab")
            .focusable(true)
            .px(12.0)
            .pt(4.0)
            .pb(8.0)
            .gap(6.0)
            .items_center()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.midi_modal_tab = idx)
            .child(
                text(label)
                    .font(theme.ui_font(12.0, if active { 700.0 } else { 500.0 }))
                    .color(if active {
                        theme.accent()
                    } else {
                        theme.modal_text_secondary()
                    }),
            )
            .child(
                el().w_full()
                    .h(2.0)
                    .radius(1.0)
                    .fill(if active { theme.accent() } else { Color::TRANSPARENT }),
            )
    };

    let body = match s.midi_modal_tab {
        0 => {
            let sysex_disp = s.client.ext.setting_bool("midi.controllerDisplay.presetName", true);
            let send_pc = s.client.ext.setting_bool("midi.setlistOut.enabled", false);
            let pc_ch = (s.client.ext.setting_f64("midi.setlistOut.channel", 1.0).round() as i64).clamp(1, 16);
            // 4-way string enum matching WebView/C++ ("msbLsb" | "msb" | "lsb" | "none")
            let bank_sel_mode = s.client.ext.setting_str("midi.setlistOut.bankSelect", "msbLsb");

            let mut list = col().w_full().gap(4.0);

            if auto.slots.is_empty() {
                list = list.child(
                    el().w_full().py(28.0).center().child(
                        text(tr("app.noMidiAutomationMappingsYet"))
                            .font(theme.ui_font(12.0, 500.0))
                            .color(theme.modal_text_muted()),
                    ),
                );
            } else {
                // Group slots cleanly into Default, Custom Global, and Per-Preset sections
                let groups: [(&str, Vec<&crate::model_ext::AutomationSlot>); 3] = [
                    (
                        tr_upper("midi.defaultSlots"),
                        auto.slots.iter().filter(|sl| sl.is_default).collect(),
                    ),
                    (
                        tr("app.customGlobalSlots"),
                        auto.slots
                            .iter()
                            .filter(|sl| !sl.is_default && sl.preset_id.is_empty())
                            .collect(),
                    ),
                    (
                        tr("app.perPresetSlots"),
                        auto.slots
                            .iter()
                            .filter(|sl| !sl.is_default && !sl.preset_id.is_empty())
                            .collect(),
                    ),
                ];

                for (grp_title, grp_slots) in groups {
                    if grp_slots.is_empty() {
                        continue;
                    }

                    list = list.child(
                        text(format!("{grp_title} ({})", grp_slots.len()))
                            .font(theme.ui_font(8.5, 700.0).tracking(0.8))
                            .color(theme.modal_text_muted())
                            .pt(4.0),
                    );

                    for slot in grp_slots {
                        let sid1 = slot.slot_id.clone();
                        let sid2 = slot.slot_id.clone();
                        let sid_clr = slot.slot_id.clone();
                        let sid_mode = slot.slot_id.clone();
                        let sid_test = slot.slot_id.clone();
                        let lbl_mode = slot.label.clone();
                        let addr_mode = slot.address.clone();
                        let sel_mode = slot.node_selector.clone();
                        let pid_mode = slot.preset_id.clone();
                        let lbl_clr = slot.label.clone();
                        let addr_clr = slot.address.clone();
                        let sel_clr = slot.node_selector.clone();
                        let pid_clr = slot.preset_id.clone();
                        let cur_mode = slot.midi_mode;
                        let ev_type = slot.midi_event_type;
                        let ev_ch = slot.midi_channel;
                        let ev_cc = slot.midi_controller;
                        let has_midi = !slot.midi_desc.is_empty();
                        let next_test_val = if slot.value > 0.5 { 0.0 } else { 1.0 };
                        let learning = auto.midi_learn_slot_id == slot.slot_id;
                        let scope_badge = if slot.is_default {
                            tr("common.default").to_string()
                        } else if slot.preset_id.is_empty() {
                            tr("midi.global").to_string()
                        } else {
                            s.client
                                .find_preset_summary(&slot.preset_id)
                                .map(|p| p.name.clone())
                                .unwrap_or_else(|| tr("common.preset").to_string())
                        };

                        let mut srow = row()
                            .key(format!("midi/slot/{}", slot.slot_id))
                            .w_full()
                            .px(10.0)
                            .py(7.0)
                            .gap(6.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.modal_bg_raised())
                            .border(1.0, if learning { theme.accent() } else { theme.modal_border() })
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(
                                        row()
                                            .center_y()
                                            .gap(6.0)
                                            .child(
                                                text(slot.label.as_str())
                                                    .font(theme.ui_font(11.5, 600.0))
                                                    .color(theme.modal_text())
                                                    .truncate(),
                                            )
                                            .child(
                                                el().px(4.0)
                                                    .py(1.0)
                                                    .radius(3.0)
                                                    .fill(set_alpha(theme.modal_text(), 0.08))
                                                    .child(
                                                        text(scope_badge)
                                                            .font(theme.ui_font(8.5, 700.0))
                                                            .color(theme.modal_text_muted())
                                                            .truncate()
                                                            .max_w(120.0),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        text(slot.address.as_str())
                                            .font(theme.ui_font(9.5, 400.0))
                                            .color(theme.modal_text_muted())
                                            .truncate(),
                                    ),
                            )
                            .child(
                                text(if slot.midi_desc.is_empty() {
                                    tr("app.unmapped")
                                } else {
                                    slot.midi_desc.as_str()
                                })
                                .font(theme.ui_font(10.5, 600.0))
                                .color(if slot.midi_desc.is_empty() {
                                    theme.modal_text_muted()
                                } else {
                                    theme.accent()
                                }),
                            );

                        if has_midi {
                            let mode_opts = [
                                tr("midi.absolute"),
                                tr("midi.relative"),
                                tr("common.toggle"),
                                tr("midi.pickup"),
                            ];
                            srow = srow
                                .child(dropdown(
                                    &format!("midi/mode/{}", slot.slot_id),
                                    s,
                                    theme,
                                    midi_mode_label(cur_mode),
                                    Some(82.0),
                                    24.0,
                                    mode_opts
                                        .iter()
                                        .enumerate()
                                        .map(|(i, l)| DropdownItem::new(*l, cur_mode == i as i32))
                                        .collect(),
                                    move |s, next_m| {
                                        let mut payload = json!({
                                            "slotId": sid_mode,
                                            "label": lbl_mode,
                                            "address": addr_mode,
                                            "midiMap": {
                                                "eventType": ev_type,
                                                "channel": ev_ch,
                                                "controller": ev_cc,
                                                "mode": next_m as i32,
                                            },
                                        });

                                        if !sel_mode.is_empty() {
                                            payload["nodeSelector"] = json!(sel_mode);
                                        }

                                        if !pid_mode.is_empty() {
                                            payload["presetId"] = json!(pid_mode);
                                        }

                                        s.proto.send("setAutomationSlot", payload);
                                    },
                                ))
                                .child(
                                    skinned_button(
                                        &format!("midi/clrm/{}", slot.slot_id),
                                        theme,
                                        &s.assets,
                                        ButtonLook::Tool,
                                        Some("ui-close"),
                                        None,
                                        Some(22.0),
                                        22.0,
                                        9.5,
                                        false,
                                        move |s| {
                                            let mut payload = json!({
                                                "slotId": sid_clr,
                                                "label": lbl_clr,
                                                "address": addr_clr,
                                                "midiMap": serde_json::Value::Null,
                                            });

                                            if !sel_clr.is_empty() {
                                                payload["nodeSelector"] = json!(sel_clr);
                                            }

                                            if !pid_clr.is_empty() {
                                                payload["presetId"] = json!(pid_clr);
                                            }

                                            s.proto.send("setAutomationSlot", payload);
                                        },
                                    )
                                    .help(tr("app.clearMidiBindingKeepSlot")),
                                );
                        }

                        srow = srow
                            .child(skinned_button(
                                &format!("midi/learn/{}", slot.slot_id),
                                theme,
                                &s.assets,
                                if learning {
                                    ButtonLook::Primary
                                } else {
                                    ButtonLook::Edged
                                },
                                None,
                                Some(if learning {
                                    tr("midi.listening")
                                } else {
                                    tr("common.learn")
                                }),
                                None,
                                24.0,
                                10.0,
                                false,
                                {
                                    let mode_keep = slot.midi_mode;
                                    move |s| {
                                        if s.client.ext.automation.midi_learn_slot_id == sid1 {
                                            s.client.ext.automation.midi_learn_slot_id.clear();
                                            s.proto.send("cancelMidiLearn", json!({}));
                                        } else {
                                            s.client.ext.automation.midi_learn_slot_id = sid1.clone();
                                            s.proto
                                                .send("armMidiLearn", json!({ "slotId": sid1, "mode": mode_keep }));
                                        }
                                    }
                                },
                            ))
                            .child(skinned_button(
                                &format!("midi/test/{}", slot.slot_id),
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some(tr("common.test")),
                                None,
                                24.0,
                                9.5,
                                false,
                                move |s| {
                                    s.proto.send(
                                        "setAutomationValue",
                                        json!({
                                            "slotId": sid_test,
                                            "value": next_test_val,
                                            "toggle": true,
                                            "source": "ui"
                                        }),
                                    );
                                },
                            ));

                        if !slot.is_default && slot.preset_id.is_empty() {
                            let sid_ed = slot.slot_id.clone();
                            let lbl_ed = slot.label.clone();
                            let addr_ed = slot.address.clone();
                            let is_editing = s.midi_edit_slot_id.as_deref() == Some(slot.slot_id.as_str());
                            srow = srow.child(
                                skinned_button(
                                    &format!("midi/ed/{}", slot.slot_id),
                                    theme,
                                    &s.assets,
                                    if is_editing {
                                        ButtonLook::Active
                                    } else {
                                        ButtonLook::Tool
                                    },
                                    Some("ui-pencil"),
                                    None,
                                    Some(24.0),
                                    24.0,
                                    11.0,
                                    false,
                                    move |s| {
                                        if s.midi_edit_slot_id.as_deref() == Some(sid_ed.as_str()) {
                                            s.midi_edit_slot_id = None;
                                        } else {
                                            s.midi_edit_slot_id = Some(sid_ed.clone());
                                            s.midi_edit_label = crate::text_field::TextEdit::new(&lbl_ed);
                                            s.midi_edit_address = crate::text_field::TextEdit::new(&addr_ed);
                                        }
                                    },
                                )
                                .help(tr("app.editTargetAddressLabel")),
                            );
                        }

                        if !slot.is_default {
                            srow = srow.child(
                                skinned_button(
                                    &format!("midi/rm/{}", slot.slot_id),
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    Some("ui-trash"),
                                    None,
                                    Some(24.0),
                                    24.0,
                                    12.0,
                                    false,
                                    move |s| {
                                        s.ask_confirm(
                                            tr("app.deleteAutomationSlot"),
                                            tr("app.deleteAutomationSlot"),
                                            tr("common.delete"),
                                            crate::app_state::ConfirmAction::DeleteMidiSlot(sid2.clone()),
                                        );
                                    },
                                )
                                .help(tr("app.deleteAutomationSlot")),
                            );
                        }

                        list = list.child(srow);

                        if !slot.is_default
                            && slot.preset_id.is_empty()
                            && s.midi_edit_slot_id.as_deref() == Some(slot.slot_id.as_str())
                        {
                            let sid_sv = slot.slot_id.clone();
                            let sel_sv = slot.node_selector.clone();
                            let pid_sv = slot.preset_id.clone();
                            let has_m_sv = has_midi;
                            list = list.child(
                                row()
                                    .key(format!("midi/ed-row/{}", slot.slot_id))
                                    .w_full()
                                    .px(10.0)
                                    .py(6.0)
                                    .gap(6.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.accent())
                                    .child(
                                        row()
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .h(24.0)
                                            .px(6.0)
                                            .center_y()
                                            .radius(4.0)
                                            .fill(theme.modal_bg_raised())
                                            .border(1.0, theme.modal_border())
                                            .child(
                                                text_input(&s.midi_edit_label, theme.ui_font(10.5, 500.0))
                                                    .single_line()
                                                    .label(tr("app.slotLabel"))
                                                    .placeholder(tr("app.label2"), theme.modal_text_muted())
                                                    .color(theme.modal_text())
                                                    .grow(1.0)
                                                    .min_w(0.0)
                                                    .on_edit(|s: &mut AppState| &mut s.midi_edit_label),
                                            ),
                                    )
                                    .child(
                                        row()
                                            .grow(1.3)
                                            .min_w(0.0)
                                            .h(24.0)
                                            .px(6.0)
                                            .center_y()
                                            .radius(4.0)
                                            .fill(theme.modal_bg_raised())
                                            .border(1.0, theme.modal_border())
                                            .child(
                                                text_input(&s.midi_edit_address, theme.ui_font(10.5, 500.0))
                                                    .single_line()
                                                    .label(tr("app.targetAddress"))
                                                    .placeholder(
                                                        "e.g. global.inputTrim or node.<type>.<param>",
                                                        theme.modal_text_muted(),
                                                    )
                                                    .color(theme.modal_text())
                                                    .grow(1.0)
                                                    .min_w(0.0)
                                                    .on_edit(|s: &mut AppState| &mut s.midi_edit_address),
                                            ),
                                    )
                                    .child(skinned_button(
                                        "midi/ed-save",
                                        theme,
                                        &s.assets,
                                        ButtonLook::Primary,
                                        None,
                                        Some(tr("common.apply")),
                                        None,
                                        24.0,
                                        10.0,
                                        s.midi_edit_address.text.trim().is_empty(),
                                        move |s| {
                                            let lbl = s.midi_edit_label.text.trim().to_string();
                                            let addr = s.midi_edit_address.text.trim().to_string();

                                            if !addr.is_empty() {
                                                let mut payload = json!({
                                                    "slotId": sid_sv,
                                                    "label": if lbl.is_empty() { addr.clone() } else { lbl },
                                                    "address": addr,
                                                });

                                                if has_m_sv {
                                                    payload["midiMap"] = json!({
                                                        "eventType": ev_type,
                                                        "channel": ev_ch,
                                                        "controller": ev_cc,
                                                        "mode": cur_mode,
                                                    });
                                                }

                                                if !sel_sv.is_empty() {
                                                    payload["nodeSelector"] = json!(sel_sv);
                                                }

                                                if !pid_sv.is_empty() {
                                                    payload["presetId"] = json!(pid_sv);
                                                }

                                                s.proto.send("setAutomationSlot", payload);
                                                s.midi_edit_slot_id = None;
                                            }
                                        },
                                    ))
                                    .child(skinned_button(
                                        "midi/ed-cancel",
                                        theme,
                                        &s.assets,
                                        ButtonLook::Tool,
                                        Some("ui-close"),
                                        None,
                                        Some(24.0),
                                        24.0,
                                        10.0,
                                        false,
                                        |s| {
                                            s.midi_edit_slot_id = None;
                                        },
                                    )),
                            );
                        }
                    }
                }
            }

            let checkbox_row = |key: &'static str,
                                checked: bool,
                                label: &'static str,
                                tip: &'static str,
                                on_toggle: Box<dyn Fn(&mut AppState)>| {
                row()
                    .key(key)
                    .role("checkbox")
                    .focusable(true)
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .help(tip)
                    .on_press(move |s: &mut AppState| on_toggle(s))
                    .child(
                        el().size(15.0, 15.0)
                            .radius(3.5)
                            .center()
                            .fill(if checked { theme.accent() } else { theme.input() })
                            .border(
                                1.5,
                                if checked {
                                    theme.accent()
                                } else {
                                    set_alpha(theme.modal_text(), 0.55)
                                },
                            )
                            .child(if checked {
                                icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(label)
                            .font(theme.ui_font(11.5, 500.0))
                            .color(theme.modal_text())
                            .w(0.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
            };

            let ch_items: Vec<DropdownItem> = (1..=16)
                .map(|c| DropdownItem::new(format!("{c}"), c == pc_ch))
                .collect();
            let bank_opts: [(&str, &str); 4] = [
                ("msbLsb", tr("midi.cc0Cc32")),
                ("msb", tr("midi.cc0Only")),
                ("lsb", tr("midi.cc32Only")),
                ("none", tr("midi.dontSend")),
            ];
            let bank_label = bank_opts
                .iter()
                .find(|(v, _)| bank_sel_mode.eq_ignore_ascii_case(v))
                .map(|(_, l)| *l)
                .unwrap_or(tr("midi.cc0Cc32"));
            let bank_items: Vec<DropdownItem> = bank_opts
                .iter()
                .map(|(v, l)| DropdownItem::new(*l, bank_sel_mode.eq_ignore_ascii_case(v)))
                .collect();

            let mut pc_fields = row()
                .pl(23.0)
                .gap(14.0)
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(tr("midi.channel"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(if send_pc {
                                    theme.modal_text_secondary()
                                } else {
                                    theme.modal_text_muted()
                                }),
                        )
                        .child(if send_pc {
                            dropdown(
                                "midi/pc-ch",
                                s,
                                theme,
                                &format!("{pc_ch}"),
                                Some(64.0),
                                26.0,
                                ch_items,
                                |s, idx| {
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        "midi.setlistOut.channel",
                                        json!((idx as i64 + 1).clamp(1, 16)),
                                    );
                                },
                            )
                        } else {
                            row()
                                .w(64.0)
                                .h(26.0)
                                .px(8.0)
                                .center_y()
                                .radius(6.0)
                                .fill(theme.input())
                                .border(1.0, theme.modal_border())
                                .child(
                                    text(format!("{pc_ch}"))
                                        .font(theme.ui_font(11.0, 500.0))
                                        .color(theme.modal_text_muted())
                                        .grow(1.0),
                                )
                                .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.modal_text_muted()))
                        }),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .help(tr("midi.howTheSetlistsBankNumber"))
                        .child(
                            text(tr("midi.bankSelect"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(if send_pc {
                                    theme.modal_text_secondary()
                                } else {
                                    theme.modal_text_muted()
                                }),
                        )
                        .child(if send_pc {
                            dropdown(
                                "midi/pc-bs",
                                s,
                                theme,
                                bank_label,
                                Some(126.0),
                                26.0,
                                bank_items,
                                move |s, idx| {
                                    if let Some((val, _)) = bank_opts.get(idx) {
                                        s.proto.set_app_setting(
                                            &mut s.client,
                                            "midi.setlistOut.bankSelect",
                                            json!(*val),
                                        );
                                    }
                                },
                            )
                        } else {
                            row()
                                .w(126.0)
                                .h(26.0)
                                .px(8.0)
                                .center_y()
                                .radius(6.0)
                                .fill(theme.input())
                                .border(1.0, theme.modal_border())
                                .child(
                                    text(bank_label)
                                        .font(theme.ui_font(11.0, 500.0))
                                        .color(theme.modal_text_muted())
                                        .grow(1.0)
                                        .truncate(),
                                )
                                .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.modal_text_muted()))
                        }),
                );

            if !send_pc {
                pc_fields = pc_fields.opacity(0.68);
            }

            let custom_count = auto.slots.iter().filter(|sl| !sl.is_default).count();
            let slots_full = custom_count >= MAX_AUTOMATION_SLOTS;
            let add_slot = row()
                .gap(8.0)
                .center_y()
                .child(
                    text(tr_args(
                        "midi.customSlots",
                        &[("count", &custom_count), ("maxCustomSlots", &MAX_AUTOMATION_SLOTS)],
                    ))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(if slots_full {
                        theme.warning()
                    } else {
                        theme.modal_text_muted()
                    }),
                )
                .child(skinned_button(
                    "midi/add-slot",
                    theme,
                    &s.assets,
                    if s.midi_add_target_open {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Primary
                    },
                    Some("ui-plus"),
                    Some(if s.midi_add_target_open {
                        tr("app.closePicker")
                    } else {
                        tr("app.addMapping")
                    }),
                    None,
                    26.0,
                    10.5,
                    slots_full && !s.midi_add_target_open,
                    |s| {
                        s.midi_add_target_open = !s.midi_add_target_open;

                        if s.midi_add_target_open {
                            s.midi_add_target_search = crate::text_field::TextEdit::new("");

                            if s.client.ext.automation.registry.is_empty() {
                                s.proto.send("getAutomation", json!({}));
                            }
                        }
                    },
                ));
            let pc_fields = if s.is_narrow() {
                col()
                    .w_full()
                    .gap(8.0)
                    .child(pc_fields.flex_wrap())
                    .child(row().w_full().justify_end().child(add_slot))
            } else {
                row()
                    .w_full()
                    .center_y()
                    .gap(10.0)
                    .child(pc_fields)
                    .child(spacer())
                    .child(add_slot)
            };

            let settings_bar = col()
                .w_full()
                .padding(12.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(checkbox_row(
                    "midi/sysex",
                    sysex_disp,
                    tr("midi.showThePresetNameOn"),
                    tr("midi.sentAsSysexWheneverThe"),
                    Box::new(move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, "midi.controllerDisplay.presetName", json!(!sysex_disp));
                    }),
                ))
                .child(checkbox_row(
                    "midi/pc",
                    send_pc,
                    tr("midi.sendAProgramChangeTo"),
                    tr("app.aSetlistSendsItsBank"),
                    Box::new(move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, "midi.setlistOut.enabled", json!(!send_pc));
                    }),
                ))
                .child(pc_fields);

            // Too low a window for the slots to scroll under what is over them: all of it scrolls.
            let low = s.viewport[1] < 700.0 || (s.midi_add_target_open && s.viewport[1] < 900.0 && s.is_narrow());
            let mut out_col = col().w_full().gap(8.0).child(settings_bar).child(
                text(tr("midi.mapAutomationSlotsToMidi"))
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap(),
            );

            // Searchable General Target Picker (Registry targets + Active Preset nodes & parameters)
            if s.midi_add_target_open {
                let q = s.midi_add_target_search.text.trim().to_lowercase();
                let is_preset_scope = s.midi_add_target_scope == "preset";
                let active_pid = s.client.active_preset_id.clone();

                // Collect candidate targets: (group, label, address, node_selector)
                let mut targets: Vec<(String, String, String, String)> = Vec::new();

                if !auto.registry.is_empty() {
                    for r in &auto.registry {
                        let grp = r.address.split('.').next().unwrap_or("global").to_uppercase();
                        targets.push((grp, r.label.clone(), r.address.clone(), String::new()));
                    }
                } else {
                    for (grp, lbl, addr) in [
                        (tr_upper("midi.global"), tr("presets.inputTrim"), "global.inputTrim"),
                        (tr_upper("midi.global"), tr("presets.outputTrim"), "global.outputTrim"),
                        (tr_upper("midi.global"), tr("app.tunerToggle"), "global.tuner"),
                        (
                            tr_upper("common.preset"),
                            tr("common.previousPreset"),
                            "preset.previous",
                        ),
                        (tr_upper("common.preset"), tr("common.nextPreset"), "preset.next"),
                        (tr_upper("app.scene"), tr("app.selectScene1"), "scene.select1"),
                        (tr_upper("app.scene"), tr("app.selectScene2"), "scene.select2"),
                        (tr_upper("app.scene"), tr("app.selectScene3"), "scene.select3"),
                        (tr_upper("app.scene"), tr("app.selectScene4"), "scene.select4"),
                        (tr_upper("common.setlist"), tr("app.setlistPad1"), "setlist.preset1"),
                        (tr_upper("common.setlist"), tr("app.setlistPad2"), "setlist.preset2"),
                        (tr_upper("common.setlist"), tr("app.setlistPad3"), "setlist.preset3"),
                        (tr_upper("common.setlist"), tr("app.setlistPad4"), "setlist.preset4"),
                        (tr_upper("common.setlist"), tr("app.setlistBankUp"), "setlist.bankUp"),
                        (
                            tr_upper("common.setlist"),
                            tr("app.setlistBankDown"),
                            "setlist.bankDown",
                        ),
                        (tr_upper("app.looper"), tr("app.looperRecPlayDub"), "looper.recPlayDub"),
                        (tr_upper("app.looper"), tr("app.looperStop"), "looper.stop"),
                        (tr_upper("app.looper"), tr("app.looperUndo"), "looper.undo"),
                        (tr_upper("app.looper"), tr("app.looperClear"), "looper.clear"),
                    ] {
                        targets.push((grp.to_string(), lbl.to_string(), addr.to_string(), String::new()));
                    }
                }

                if let Some(preset) = &s.client.active_preset {
                    for n in &preset.graph.nodes {
                        if n.id == crate::model::INPUT_NODE_ID {
                            targets.push((
                                tr_upper("app.chain").into(),
                                tr("app.inputGain").into(),
                                "node.input.gainDb".into(),
                                String::new(),
                            ));
                            continue;
                        }

                        if n.id == crate::model::OUTPUT_NODE_ID {
                            targets.push((
                                tr_upper("app.chain").into(),
                                tr("app.outputGain").into(),
                                "node.output.gainDb".into(),
                                String::new(),
                            ));
                            continue;
                        }

                        let disp = s.client.node_display_name(n);
                        let sel = format!("id:{}", n.id);
                        targets.push((
                            tr_upper("common.effect").into(),
                            tr_args("app.bypassEnabled", &[("disp", &disp)]),
                            format!("node.{}.enabled", n.node_type),
                            sel.clone(),
                        ));

                        if let Some(et) = s.client.find_effect_type(&n.node_type) {
                            for p in &et.parameters {
                                targets.push((
                                    tr_upper("app.param").into(),
                                    format!("{disp} · {}", p.name),
                                    format!("node.{}.{}", n.node_type, p.key),
                                    sel.clone(),
                                ));
                            }
                        }
                    }
                }

                let mut pick_list = col().w_full().gap(3.0);
                let mut shown = 0usize;

                for (grp, lbl, addr, sel) in targets {
                    if !q.is_empty()
                        && !lbl.to_lowercase().contains(&q)
                        && !addr.to_lowercase().contains(&q)
                        && !grp.to_lowercase().contains(&q)
                    {
                        continue;
                    }

                    shown += 1;

                    if shown > 80 {
                        break;
                    }

                    let addr_c = addr.clone();
                    let sel_c = sel.clone();
                    let lbl_c = lbl.clone();
                    let pid_c = if is_preset_scope {
                        active_pid.clone()
                    } else {
                        String::new()
                    };
                    pick_list = pick_list.child(
                        row()
                            .key(format!("midi/pick/{addr}/{sel}/{shown}"))
                            .w_full()
                            .px(8.0)
                            .py(5.0)
                            .gap(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .hover_fill(theme.accent_tint())
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                if let Some(sid) = find_or_create_slot_for_target(s, &addr_c, &sel_c, &pid_c, &lbl_c) {
                                    s.client.ext.automation.midi_learn_slot_id = sid.clone();
                                    s.proto.send("armMidiLearn", json!({ "slotId": sid }));
                                    s.midi_add_target_open = false;
                                    s.client
                                        .set_toast(tr_args("app.addedMoveAMidiController", &[("lblC", &lbl_c)]));
                                }
                            })
                            .child(
                                el().px(5.0)
                                    .py(1.0)
                                    .radius(3.0)
                                    .fill(set_alpha(theme.accent(), 0.16))
                                    .child(text(grp).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
                            )
                            .child(
                                text(lbl)
                                    .font(theme.ui_font(11.0, 600.0))
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .truncate(),
                            )
                            .child(
                                text(addr)
                                    .font(theme.ui_font(9.5, 400.0))
                                    .color(theme.modal_text_muted())
                                    .truncate(),
                            ),
                    );
                }

                if shown == 0 {
                    pick_list = pick_list.child(
                        text(tr("app.noMatchingAutomationTargets"))
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text_muted())
                            .py(12.0),
                    );
                }

                out_col = out_col.child(
                    col()
                        .w_full()
                        .h(196.0)
                        .padding(8.0)
                        .gap(6.0)
                        .radius(8.0)
                        .fill(theme.modal_bg_raised())
                        .border(1.0, theme.accent())
                        .child(
                            row()
                                .w_full()
                                .center_y()
                                .gap(6.0)
                                .child(
                                    row()
                                        .grow(1.0)
                                        .h(24.0)
                                        .px(8.0)
                                        .center_y()
                                        .radius(5.0)
                                        .fill(theme.input())
                                        .border(1.0, theme.modal_border())
                                        .child(
                                            text_input(&s.midi_add_target_search, theme.ui_font(11.0, 400.0))
                                                .single_line()
                                                .label(tr("app.searchTargets"))
                                                .placeholder(
                                                    tr("app.searchGlobalLooperSetlistOr"),
                                                    theme.modal_text_muted(),
                                                )
                                                .color(theme.modal_text())
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .on_edit(|s: &mut AppState| &mut s.midi_add_target_search),
                                        ),
                                )
                                .child(skinned_button(
                                    "midi/sc-glob",
                                    theme,
                                    &s.assets,
                                    if !is_preset_scope {
                                        ButtonLook::Active
                                    } else {
                                        ButtonLook::Edged
                                    },
                                    None,
                                    Some(tr("midi.global")),
                                    None,
                                    24.0,
                                    10.0,
                                    false,
                                    |s| {
                                        s.midi_add_target_scope = "global".to_string();
                                    },
                                ))
                                .child(skinned_button(
                                    "midi/sc-pre",
                                    theme,
                                    &s.assets,
                                    if is_preset_scope {
                                        ButtonLook::Active
                                    } else {
                                        ButtonLook::Edged
                                    },
                                    None,
                                    Some(tr("app.perPreset")),
                                    None,
                                    24.0,
                                    10.0,
                                    active_pid.is_empty(),
                                    |s| {
                                        s.midi_add_target_scope = "preset".to_string();
                                    },
                                )),
                        )
                        .child(
                            col()
                                .key("midi/pick-scroll")
                                .w_full()
                                .grow(1.0)
                                .min_h(0.0)
                                .scroll(ScrollSpec::default())
                                .child(pick_list),
                        ),
                );
            }

            let scroller = |k: &'static str, inner: El| {
                col()
                    .key(k)
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(inner)
            };

            if low {
                scroller("midi/map-scroll-low", out_col.child(list))
            } else {
                out_col.grow(1.0).min_h(0.0).child(scroller("midi/map-scroll", list))
            }
        }
        1 => {
            let mut list = col().w_full().gap(4.0).child(
                text(tr("midi.mapComputerKeyboardKeysTo"))
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap()
                    .pb(6.0),
            );
            let mut key_slot_count = 0usize;

            for slot in auto.slots.iter().filter(|sl| sl.preset_id.is_empty()) {
                key_slot_count += 1;
                let sid = slot.slot_id.clone();
                let sid_clr = slot.slot_id.clone();
                let lbl_clr = slot.label.clone();
                let addr_clr = slot.address.clone();
                let sel_clr = slot.node_selector.clone();
                let pid_clr = slot.preset_id.clone();
                let learning = auto.key_learn_slot_id == slot.slot_id;
                let has_key = !slot.key_desc.is_empty();
                let mut krow = row()
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, if learning { theme.accent() } else { theme.modal_border() })
                    .child(
                        text(slot.label.as_str())
                            .font(theme.ui_font(11.5, 600.0))
                            .color(theme.modal_text())
                            .grow(1.0),
                    )
                    .child(
                        text(if has_key {
                            slot.key_desc.as_str()
                        } else {
                            tr("app.noKey")
                        })
                        .font(theme.ui_font(11.0, 600.0))
                        .color(if has_key {
                            theme.accent()
                        } else {
                            theme.modal_text_muted()
                        }),
                    )
                    .child(skinned_button(
                        &format!("midi/klearn/{}", slot.slot_id),
                        theme,
                        &s.assets,
                        if learning {
                            ButtonLook::Primary
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(if learning {
                            tr("app.pressKeyCancel")
                        } else {
                            tr("common.learn")
                        }),
                        None,
                        24.0,
                        10.5,
                        false,
                        move |s| {
                            if s.client.ext.automation.key_learn_slot_id == sid {
                                s.client.ext.automation.key_learn_slot_id.clear();
                                s.proto.send("armKeyLearn", json!({ "slotId": "" }));
                            } else {
                                s.client.ext.automation.key_learn_slot_id = sid.clone();
                                s.proto.send("armKeyLearn", json!({ "slotId": sid }));
                            }
                        },
                    ));

                if has_key {
                    krow = krow.child(skinned_button(
                        &format!("midi/kclr/{}", slot.slot_id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            let mut payload = json!({
                                "slotId": sid_clr,
                                "label": lbl_clr,
                                "address": addr_clr,
                                "keyMap": serde_json::Value::Null,
                            });

                            if !sel_clr.is_empty() {
                                payload["nodeSelector"] = json!(sel_clr);
                            }

                            if !pid_clr.is_empty() {
                                payload["presetId"] = json!(pid_clr);
                            }

                            s.proto.send("setAutomationSlot", payload);
                        },
                    ));
                }

                list = list.child(krow);
            }

            if key_slot_count == 0 {
                list = list.child(
                    el().w_full().py(28.0).center().child(
                        text(tr("app.createAutomationSlotsInMappings"))
                            .font(theme.ui_font(12.0, 500.0))
                            .color(theme.modal_text_muted()),
                    ),
                );
            }

            col()
                .key("midi/key-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list)
        }
        _ => {
            let log_en = auto.midi_log_enabled;
            let mut rows = col().w_full().gap(3.0);

            for (idx, e) in auto.midi_log.iter().rev().enumerate() {
                rows = rows.child(
                    row()
                        .key(format!("mlog/{idx}"))
                        .w_full()
                        .px(8.0)
                        .py(4.0)
                        .gap(10.0)
                        .radius(4.0)
                        .fill(theme.input())
                        .child(if !e.timestamp.is_empty() {
                            text(e.timestamp.as_str())
                                .font(theme.ui_font(9.5, 500.0))
                                .color(theme.modal_text_muted())
                        } else {
                            el()
                        })
                        .child(
                            text(e.midi_type.as_str())
                                .font(theme.ui_font(11.0, 700.0))
                                .color(theme.accent()),
                        )
                        .child(
                            text(if e.channel < 0 {
                                tr("app.chAny").to_string()
                            } else {
                                tr_args("midi.ch", &[("channel", &(e.channel + 1))])
                            })
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text()),
                        )
                        .child(
                            text(tr_args("app.data1Data2", &[("data1", &e.data1), ("data2", &e.data2)]))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_secondary()),
                        ),
                );
            }

            if auto.midi_log.is_empty() {
                rows = rows.child(
                    el().w_full().py(28.0).center().child(
                        text(if log_en {
                            tr("midi.noMidiEventsReceivedYet")
                        } else {
                            tr("midi.midiLoggingIsDisabledEnable")
                        })
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                    ),
                );
            }

            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(
                    row()
                        .center_y()
                        .gap(10.0)
                        .child(toggle_switch("midi/log-en", theme, log_en, false, move |s| {
                            let en = !s.client.ext.automation.midi_log_enabled;
                            s.client.ext.automation.midi_log_enabled = en;
                            s.proto.send("setMidiLogEnabled", json!({ "enabled": en }));
                        }))
                        .child(
                            text(tr("midi.enableMidiLogging"))
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.modal_text()),
                        )
                        .child(spacer())
                        .child(skinned_button(
                            "midi/log-clr",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(tr("common.clear")),
                            None,
                            24.0,
                            11.0,
                            false,
                            |s| {
                                s.client.ext.automation.midi_log.clear();
                            },
                        )),
                )
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .padding(8.0)
                        .radius(8.0)
                        .fill(argb(0x4D000000))
                        .border(1.0, theme.modal_border())
                        .scroll(ScrollSpec::default())
                        .child(rows),
                )
        }
    };

    let modal_w = (s.viewport[0] - 80.0).clamp(620.0, 860.0);
    let modal_h = (s.viewport[1] - 60.0).clamp(440.0, (s.viewport[1] * 0.85).max(440.0));
    let card = col()
        .key("midi/card")
        .w(s.fit_w(modal_w))
        .h(s.fit_h(modal_h))
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .px(20.0)
                .py(14.0)
                .center_y()
                .gap(8.0)
                .fill(theme.modal_bg_raised())
                .child(
                    text(tr("common.midiAutomation"))
                        .font(theme.ui_font(16.0, 600.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    el().key("midi/close")
                        .role("button")
                        .focusable(true)
                        .size(28.0, 28.0)
                        .center()
                        .radius(6.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            s.close_all_popovers();
                        })
                        .child(
                            text("×")
                                .font(theme.ui_font(22.0, 400.0))
                                .color(theme.modal_text_muted()),
                        ),
                ),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(18.0)
                .py(14.0)
                .gap(10.0)
                .child(
                    col()
                        .w_full()
                        .gap(0.0)
                        .child(
                            row()
                                .w_full()
                                .gap(8.0)
                                .child(tab_btn(0, tr("midi.mappings")))
                                .child(tab_btn(1, tr("midi.keyboard")))
                                .child(tab_btn(2, tr("midi.midiLog"))),
                        )
                        .child(el().w_full().h(1.0).fill(theme.modal_border())),
                )
                .child(body),
        );

    el().key("midi/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.close_all_popovers())
        .child(card)
}

// ── Docked Looper Strip (footer-bar.html #looper-strip + looper/strip.ts) ──────

/// What the one state button does next, as `mainButtonLabel` in looper/state.ts.
fn looper_main_label(state: &str) -> &'static str {
    match state {
        "countIn" | "armed" => tr("looper.recNow"),
        "recording" | "stopped" | "overdubbing" => tr("common.play"),
        "playing" => tr("looper.dub"),
        "overdubArmed" => tr("looper.dubNow"),
        _ => tr("common.rec"),
    }
}

/// What the looper is doing: a riff being added, unless a take is in progress, else its state
/// (`statusText` in looper/strip.ts).
fn looper_status_text(l: &LooperState) -> String {
    let state = l.state.as_str();
    let taking = matches!(
        state,
        "countIn" | "armed" | "recording" | "overdubArmed" | "overdubbing"
    );

    if let Some(progress) = l.adding_riff_progress.filter(|_| !taking) {
        return tr_args(
            "looper.addingRiff",
            &[("progress", &format!("{:.0}", progress * 100.0))],
        );
    }

    match state {
        "countIn" => tr_args("app.countIn", &[("max", &l.count_in_beats_left.max(1))]),
        "armed" => tr("looper.playToStart").to_string(),
        "recording" => tr("looper.recording").to_string(),
        "playing" => tr("common.playing2").to_string(),
        "overdubArmed" => tr("looper.playToOverdub").to_string(),
        "overdubbing" => tr("looper.overdubbing").to_string(),
        "stopped" => tr("common.stopped").to_string(),
        _ => tr("common.ready").to_string(),
    }
}

/// "0:03.2 / 0:08.0", how long a first take has run, or how long an armed one has waited.
fn looper_time_text(l: &LooperState) -> String {
    let clock = |seconds: f64| {
        let safe = seconds.max(0.0);
        let minutes = (safe / 60.0).floor();
        format!("{minutes:.0}:{:04.1}", safe - minutes * 60.0)
    };

    match l.state.as_str() {
        "armed" | "overdubArmed" => tr_args("looper.waiting", &[("time", &clock(l.armed_waiting_sec))]),
        _ if l.length_sec <= 0.0 => clock(if l.state == "recording" { l.recorded_sec } else { 0.0 }),
        _ => format!("{} / {}", clock(l.position_sec), clock(l.length_sec)),
    }
}

/// "bar 2 of 4 · 3 layers", or just the layers for a free loop.
fn looper_bar_text(l: &LooperState) -> String {
    let layers = tr_args("looper.layers2", &[("count", &l.layer_count)]);

    if l.loop_bars > 0 && l.bar_index > 0 {
        return tr_args(
            "looper.barOf2",
            &[("barIndex", &l.bar_index), ("bars", &l.loop_bars), ("layers", &layers)],
        );
    }

    layers
}

fn looper_layer_swatch(order: usize) -> Color {
    let hue = ((order * 67) % 360) as f32;
    let s = 0.65_f32;
    let l = 0.56_f32;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = if hue < 60.0 {
        (c, x, 0.0)
    } else if hue < 120.0 {
        (x, c, 0.0)
    } else if hue < 180.0 {
        (0.0, c, x)
    } else if hue < 240.0 {
        (0.0, x, c)
    } else if hue < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let r = ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    argb(0xFF00_0000 | (r << 16) | (g << 8) | b)
}

pub fn build_looper_strip(s: &AppState, theme: &Theme) -> El {
    let l = &s.client.ext.looper;
    let is_rec = l.state == "recording" || l.state == "overdubbing";
    let is_armed = l.state == "armed" || l.state == "overdubArmed";
    let is_count_in = l.state == "countIn";
    let is_active_capture = is_rec || is_armed || is_count_in;
    let main_label = looper_main_label(&l.state);

    // 3 semantic transport button colours matching WebView (looper.css) & Nano Q (LooperStrip.cpp):
    // Red (#d9444c) for Rec/Armed/CountIn, Green (#3fa864) for Play, Amber (#e0a12a) for Dub.
    let rec_col = argb(0xFFD9444C);
    let play_col = argb(0xFF3FA864);
    let dub_col = argb(0xFFE0A12A);

    let main_bg = match l.state.as_str() {
        "empty" | "armed" | "countIn" => rec_col,
        "recording" | "overdubbing" | "stopped" => play_col,
        _ => dub_col,
    };

    // Summed multi-layer waveform display canvas + bar grid + live recording peaks (looper/waveform.ts)
    let wave_w = 152.0_f32;
    let wave_h = 26.0_f32;
    let mut sh = Shape::new().view_box(wave_w, wave_h);
    let mid = wave_h * 0.5;
    sh = sh.line(
        [0.0, mid],
        [wave_w, mid],
        1.0,
        LineCap::Butt,
        set_alpha(theme.text(), 0.14),
    );

    // Bar grid lines when loop has bars
    let grid_bars = if l.loop_bars > 1 {
        l.loop_bars
    } else if l.length_mode == "bars" && l.bars > 1 {
        l.bars
    } else {
        0
    };

    for b in 1..grid_bars {
        let bx = (b as f32 / grid_bars as f32) * wave_w;
        sh = sh.line(
            [bx, 0.0],
            [bx, wave_h],
            1.0,
            LineCap::Butt,
            set_alpha(theme.text(), 0.18),
        );
    }

    let any_solo = l.layers.iter().any(|ly| ly.solo);
    let mut max_bins = 0usize;

    for layer in &l.layers {
        let audible = if any_solo { layer.solo } else { !layer.muted };

        if audible && layer.peaks.len() > max_bins {
            max_bins = layer.peaks.len();
        }
    }

    if max_bins > 0 {
        let mut summed = vec![0.0_f32; max_bins];
        let mut peak_max = 0.0_f32;

        for layer in &l.layers {
            let audible = if any_solo { layer.solo } else { !layer.muted };

            if !audible || layer.peaks.is_empty() {
                continue;
            }

            let gain = layer.level.clamp(0.0, 2.0) as f32;

            for (i, &pk) in layer.peaks.iter().enumerate() {
                let v = summed[i] + pk.max(0.0) * gain;
                summed[i] = v;

                if v > peak_max {
                    peak_max = v;
                }
            }
        }

        let norm = if peak_max > 1.0 { 1.0 / peak_max } else { 1.0 };
        let wave_col = set_alpha(theme.accent(), 0.82);

        for (i, &v) in summed.iter().enumerate() {
            let x = (i as f32 / max_bins as f32) * wave_w;
            let amp = (v * norm).clamp(0.0, 1.0) * (wave_h * 0.44);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.5, LineCap::Butt, wave_col);
        }
    }

    if is_rec && !l.live_peaks.is_empty() {
        let col = set_alpha(rec_col, 0.9);
        let n = l.live_peaks.len().max(1);

        for (i, &pk) in l.live_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * wave_w;
            let amp = (pk.clamp(0.0, 1.0)) * (wave_h * 0.46);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.5, LineCap::Butt, col);
        }
    }

    let progress = if l.length_sec > 0.01 {
        (l.position_sec / l.length_sec).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    if l.length_sec > 0.01 {
        let px = progress * wave_w;
        sh = sh.line(
            [px, 0.0],
            [px, wave_h],
            2.0,
            LineCap::Butt,
            if is_rec { rec_col } else { Color::WHITE },
        );
    }

    let status_col = if is_rec {
        rec_col
    } else if is_armed || is_count_in {
        dub_col
    } else {
        theme.text_secondary()
    };

    let bpm = if l.tempo_bpm > 1.0 {
        l.tempo_bpm
    } else {
        s.client.ext.metronome.bpm.max(30.0)
    };
    let main_strip = fit_row(s, "loop/strip", || {
        let mut main_strip = row()
            .min_h(48.0)
            .px(8.0)
            .py(5.0)
            .gap(5.0)
            .center_y()
            .child(keep_label(|| {
                el().key("loop/rec-play-dub")
                    .role("button")
                    .focusable(true)
                    .min_w(78.0)
                    .h(34.0)
                    .px(14.0)
                    .center()
                    .radius(7.0)
                    .fill(main_bg)
                    .hover_fill(set_alpha(main_bg, 0.88))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| s.proto.looper_cmd("recPlayDub"))
                    .child(
                        text(main_label.to_uppercase())
                            .font(theme.ui_font(11.5, 700.0).tracking(0.6))
                            .color(Color::WHITE),
                    )
            }))
            .child(skinned_button(
                "loop/stop",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.stop")),
                None,
                28.0,
                10.5,
                l.state == "empty",
                |s| s.proto.looper_cmd("stop"),
            ))
            .child(skinned_button(
                "loop/undo",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.undo")),
                None,
                28.0,
                10.5,
                !l.can_undo && !is_active_capture,
                |s| s.proto.looper_cmd("undo"),
            ))
            .child(skinned_button(
                "loop/redo",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.redo")),
                None,
                28.0,
                10.5,
                !l.can_redo,
                |s| s.proto.looper_cmd("redo"),
            ))
            .child(skinned_button(
                "loop/clear",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.clear")),
                None,
                28.0,
                10.5,
                l.state == "empty" && !l.can_redo,
                |s| {
                    // Only a loop that would be lost is asked about.
                    if s.client.ext.looper.dirty {
                        s.ask_confirm(
                            tr("looper.clearTheLoop"),
                            tr("looper.clearTheLoopItHas"),
                            tr("common.clear"),
                            ConfirmAction::ClearLooper,
                        );
                    } else {
                        s.proto.looper_cmd("clear");
                    }
                },
            ))
            .child({
                let mut disp = el()
                    .w(wave_w + 16.0)
                    .h(46.0)
                    .radius(6.0)
                    .clip_rounded(6.0)
                    .fill(theme.input())
                    .border(
                        1.0,
                        if is_rec {
                            rec_col
                        } else if is_armed || is_count_in {
                            dub_col
                        } else {
                            theme.border()
                        },
                    )
                    .child(
                        col()
                            .w_full()
                            .h_full()
                            .px(8.0)
                            .py(3.0)
                            .gap(2.0)
                            .child(canvas(sh).size(wave_w, (wave_h - 4.0).max(16.0)))
                            .child(
                                el().w_full()
                                    .h(2.5)
                                    .radius(1.25)
                                    .fill(set_alpha(theme.text(), 0.1))
                                    .child(el().w(wave_w * progress).h(2.5).radius(1.25).fill(if is_rec {
                                        rec_col
                                    } else {
                                        theme.accent()
                                    })),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        text(looper_status_text(l).to_uppercase())
                                            .font(theme.ui_font(8.5, 700.0).tracking(0.5))
                                            .color(status_col),
                                    )
                                    .child(
                                        text(looper_time_text(l))
                                            .font(theme.ui_font(8.5, 500.0))
                                            .color(theme.text_muted()),
                                    )
                                    .child(spacer())
                                    .child(
                                        text(tr_args("looper.layers2", &[("count", &l.layer_count)]))
                                            .font(theme.ui_font(8.5, 500.0))
                                            .color(theme.text_muted()),
                                    ),
                            ),
                    );

                if is_count_in && l.count_in_beats_left > 0 {
                    disp = disp.child(
                        el().absolute(0.0, 0.0)
                            .w_full()
                            .h_full()
                            .center()
                            .fill(argb(0xB3000000))
                            .child(
                                text(format!("{}", l.count_in_beats_left))
                                    .font(theme.ui_font(28.0, 800.0))
                                    .color(dub_col),
                            ),
                    );
                }

                disp
            })
            .child(
                row()
                    .w(84.0)
                    .h(24.0)
                    .px(6.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, if l.dirty { theme.warning() } else { theme.border() })
                    .child(if l.dirty {
                        text("•").font(theme.ui_font(12.0, 700.0)).color(theme.warning())
                    } else {
                        el()
                    })
                    .child(
                        text_input(&s.looper_title_edit, theme.ui_font(11.0, 500.0))
                            .single_line()
                            .label(tr("common.loopName"))
                            .placeholder(tr("common.untitledLoop"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.looper_title_edit),
                    ),
            )
            .child(skinned_button(
                "loop/save",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.save")),
                None,
                24.0,
                10.0,
                l.layer_count == 0,
                |s| {
                    s.proto
                        .send("saveLooperProject", json!({ "title": s.looper_title_edit.text.trim() }));
                },
            ))
            .child(skinned_button(
                "loop/projects",
                theme,
                &s.assets,
                if s.looper_projects_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(tr("common.loops")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    s.looper_projects_open = !s.looper_projects_open;

                    if s.looper_projects_open {
                        s.looper_options_open = false;
                        s.proto.send("getLooperProjects", json!({}));
                    }
                },
            ))
            .child(crate::ui::widgets::segmented(
                "loop/start-mode",
                theme,
                &[tr("looper.press").to_string(), tr("looper.armed").to_string()],
                Some(if l.start_mode == "armed" { 1 } else { 0 }),
                26.0,
                |s, idx| {
                    let next = if idx == 1 { "armed" } else { "press" };
                    s.client.ext.looper.start_mode = next.to_string();
                    s.proto.set_looper(json!({ "start": next }));
                },
            ))
            .child(crate::ui::widgets::segmented(
                "loop/len-mode",
                theme,
                &[tr("looper.free").to_string(), tr("looper.bars2").to_string()],
                Some(if l.length_mode == "bars" { 1 } else { 0 }),
                26.0,
                |s, idx| {
                    let next = if idx == 1 { "bars" } else { "free" };
                    s.client.ext.looper.length_mode = next.to_string();
                    s.proto
                        .set_looper(json!({ "length": next, "bars": s.client.ext.looper.bars }));
                },
            ));

        let max_bars = ui_shared::LOOPER_MAX_BARS;

        if l.length_mode == "bars" {
            let cur_bars = l.bars.clamp(1, max_bars);
            main_strip = main_strip.child(
                row()
                    .h(26.0)
                    .px(4.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.surface())
                    .border(1.0, theme.border())
                    .child(skinned_button(
                        "loop/bars-dn",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("−"),
                        Some(20.0),
                        20.0,
                        10.0,
                        cur_bars <= 1,
                        move |s| {
                            let b = (cur_bars - 1).clamp(1, max_bars);
                            s.client.ext.looper.bars = b;
                            s.proto.set_looper(json!({ "length": "bars", "bars": b }));
                        },
                    ))
                    .child(
                        text(tr_args("looper.bars", &[("count", &cur_bars)]))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.text()),
                    )
                    .child(skinned_button(
                        "loop/bars-up",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("+"),
                        Some(20.0),
                        20.0,
                        10.0,
                        cur_bars >= max_bars,
                        move |s| {
                            let b = (cur_bars + 1).clamp(1, max_bars);
                            s.client.ext.looper.bars = b;
                            s.proto.set_looper(json!({ "length": "bars", "bars": b }));
                        },
                    )),
            );
        }

        main_strip = main_strip
            .child(skinned_button(
                "loop/click",
                theme,
                &s.assets,
                if l.click { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(tr("common.click")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    // The looper's `click` only mirrors the metronome; the looper's settings reader
                    // ignores it (LooperServiceMessages.cpp). Toggle the metronome itself, as the
                    // WebView's looper strip does.
                    let next = !s.client.ext.looper.click;
                    s.client.ext.looper.click = next;
                    s.client.ext.metronome.enabled = next;
                    s.proto.send("setMetronome", json!({ "enabled": next }));
                },
            ))
            .child(
                row()
                    .h(26.0)
                    .px(7.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .fill(if l.tempo_locked {
                        theme.accent_tint()
                    } else {
                        theme.surface()
                    })
                    .border(1.0, if l.tempo_locked { theme.accent() } else { theme.border() })
                    .cursor(Cursor::Pointer)
                    .help(if l.tempo_locked {
                        tr("looper.tempoLockedToTheLoop")
                    } else {
                        tr("common.metronome")
                    })
                    .on_press(|s: &mut AppState| s.metronome_modal_open = true)
                    .child(
                        text(if l.tempo_locked {
                            format!("🔒 {}", tr_args("common.bpm", &[("tempo", &format!("{:.0}", bpm))]))
                        } else {
                            tr_args("common.bpm", &[("tempo", &format!("{:.0}", bpm))])
                        })
                        .font(theme.ui_font(10.0, 600.0))
                        .color(if l.tempo_locked {
                            theme.accent()
                        } else {
                            theme.text_secondary()
                        }),
                    ),
            )
            .child(skinned_button(
                "loop/opts",
                theme,
                &s.assets,
                if s.looper_options_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(tr("common.options")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    s.looper_options_open = !s.looper_options_open;

                    if s.looper_options_open {
                        s.looper_projects_open = false;
                    }
                },
            ))
            .child(spacer())
            .child(skinned_button(
                "loop/layers",
                theme,
                &s.assets,
                if s.looper_layers_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(&if l.layer_count > 0 {
                    tr_args("looper.layers", &[("layerCount", &l.layer_count)])
                } else {
                    tr("common.layers").to_string()
                }),
                None,
                24.0,
                10.0,
                false,
                |s| s.looper_layers_open = !s.looper_layers_open,
            ))
            .child(skinned_button(
                "loop/close",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(24.0),
                24.0,
                12.0,
                false,
                |s| {
                    s.looper_strip_open = false;
                },
            ));
        main_strip
    });

    let mut container = col().w_full().fill(theme.bar()).border(1.0, theme.border());

    if l.recoverable {
        container = container.child(
            row()
                .w_full()
                .px(12.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .fill(set_alpha(theme.warning(), 0.16))
                .child(
                    text(tr("looper.theLastSessionEndedWith"))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.warning()),
                )
                .child(spacer())
                .child(skinned_button(
                    "loop/recov",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    None,
                    Some(tr("looper.recover")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.send("recoverLooperSession", json!({}));
                    },
                ))
                .child(skinned_button(
                    "loop/disc",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.discard")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.send("dismissLooperRecovery", json!({}));
                    },
                )),
        );
    }

    container = container.child(main_strip);

    // The open panels share half the window, and scroll: a long list of loops, riffs or layers
    // would otherwise push the page and the footer out of it.
    let open_panels = [s.looper_options_open, s.looper_projects_open, s.looper_layers_open]
        .iter()
        .filter(|open| **open)
        .count()
        .max(1);
    let panel_room = (s.viewport[1] * 0.5 / open_panels as f32).max(96.0);
    let scrolled = |key: &str, panel: El| {
        // A column: a row would stretch the panel to the room there is, and leave nothing to scroll.
        col()
            .key(format!("loop/{key}-panel"))
            .w_full()
            .max_h(panel_room)
            .fill(theme.surface())
            .scroll(ScrollSpec::default())
            .child(panel)
    };

    if s.looper_options_open {
        let level_norm = (l.level / 2.0).clamp(0.0, 1.0) as f32;
        let align_ms = l.align_offset_ms;
        let click_rec = l.click_while_recording;
        let mem_pct = if l.memory_budget_mb > 1.0 {
            ((l.memory_mb / l.memory_budget_mb) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let mut ci_row = row().gap(4.0).center_y();

        for c in [0, 1, 2] {
            ci_row = ci_row.child(skinned_button(
                &format!("loop/opt/ci/{c}"),
                theme,
                &s.assets,
                if l.count_in_bars == c {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(&if c == 0 {
                    tr("common.none").to_string()
                } else {
                    tr_args("looper.bars", &[("count", &c)])
                }),
                None,
                22.0,
                9.5,
                false,
                move |s| {
                    s.client.ext.looper.count_in_bars = c;
                    s.proto.set_looper(json!({ "countInBars": c }));
                },
            ));
        }

        let arm_min = ui_shared::LOOPER_ARM_THRESHOLD_MIN;
        let arm_max = ui_shared::LOOPER_ARM_THRESHOLD_MAX;
        let arm_def = ui_shared::LOOPER_ARM_THRESHOLD_DEFAULT;
        let arm_norm = ((l.arm_threshold_db - arm_min) / (arm_max - arm_min).max(1.0)).clamp(0.0, 1.0) as f32;
        let arm_def_norm = ((arm_def - arm_min) / (arm_max - arm_min).max(1.0)).clamp(0.0, 1.0) as f32;
        let arm_row = row()
            .gap(6.0)
            .center_y()
            .child(h_slider(
                "loop/opt/arm-sl",
                theme,
                110.0,
                arm_norm,
                arm_def_norm,
                move |s, n| {
                    let db = (arm_min + (n as f64) * (arm_max - arm_min))
                        .round()
                        .clamp(arm_min, arm_max);
                    s.client.ext.looper.arm_threshold_db = db;
                    s.proto.set_looper(json!({ "armThresholdDb": db }));
                },
            ))
            .child(
                text(format!("{:.0} dB", l.arm_threshold_db))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.text()),
            );

        let mut max_row = row().gap(4.0).center_y();

        for &sec in ui_shared::LOOPER_MAX_SECONDS_OPTIONS {
            let active = (l.max_seconds - sec as f64).abs() < 5.0;
            max_row = max_row.child(skinned_button(
                &format!("loop/opt/max/{sec}"),
                theme,
                &s.assets,
                if active { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(&format!("{sec}s")),
                None,
                22.0,
                9.5,
                false,
                move |s| {
                    s.client.ext.looper.max_seconds = sec as f64;
                    s.proto.set_looper(json!({ "maxSeconds": sec }));
                },
            ));
        }

        let mut mem_row = row().gap(4.0).center_y();

        for &mb in ui_shared::LOOPER_MEMORY_BUDGET_OPTIONS {
            let active = (l.memory_budget_mb - mb as f64).abs() < 16.0;
            mem_row = mem_row.child(skinned_button(
                &format!("loop/opt/mem/{mb}"),
                theme,
                &s.assets,
                if active { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(&if mb < 1024 {
                    tr_args("common.mb", &[("bytes", &mb)])
                } else {
                    tr_args("looper.gb", &[("value", &(mb / 1024))])
                }),
                None,
                22.0,
                9.5,
                false,
                move |s| {
                    s.client.ext.looper.memory_budget_mb = mb as f64;
                    s.proto.set_looper(json!({ "memoryBudgetMb": mb }));
                },
            ));
        }

        let align_min = ui_shared::LOOPER_ALIGN_OFFSET_MIN;
        let align_max = ui_shared::LOOPER_ALIGN_OFFSET_MAX;

        let opts_panel = col()
            .w_full()
            .px(12.0)
            .py(8.0)
            .gap(8.0)
            .fill(theme.surface())
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(12.0)
                    .flex_wrap()
                    .child(
                        text(tr_upper("looper.looperOptions"))
                            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                            .color(theme.text_muted()),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .child(
                                text(tr("looper.loopLevel"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(h_slider("loop/opt/lvl", theme, 100.0, level_norm, 0.5, |s, n| {
                                let v = (n as f64 * 2.0).clamp(0.0, 2.0);
                                s.client.ext.looper.level = v;
                                s.proto.set_looper(json!({ "level": v }));
                            }))
                            .child(
                                text(format!("{:.0}%", l.level * 100.0))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text()),
                            ),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("common.countIn"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(ci_row),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .center_y()
                            .child(toggle_switch("loop/opt/click-rec", theme, click_rec, false, move |s| {
                                let next = !click_rec;
                                s.client.ext.looper.click_while_recording = next;
                                s.proto.set_looper(json!({ "clickWhileRecording": next }));
                            }))
                            .child(
                                text(tr("looper.clickWhileRecording2"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            ),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("looper.afterABarsTake"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(skinned_button(
                                "loop/opt/af-play",
                                theme,
                                &s.assets,
                                if l.after_record != "overdub" {
                                    ButtonLook::Active
                                } else {
                                    ButtonLook::Edged
                                },
                                None,
                                Some(tr("common.play")),
                                None,
                                22.0,
                                9.5,
                                false,
                                |s| {
                                    s.client.ext.looper.after_record = "play".to_string();
                                    s.proto.set_looper(json!({ "afterRecord": "play" }));
                                },
                            ))
                            .child(skinned_button(
                                "loop/opt/af-dub",
                                theme,
                                &s.assets,
                                if l.after_record == "overdub" {
                                    ButtonLook::Active
                                } else {
                                    ButtonLook::Edged
                                },
                                None,
                                Some(tr("looper.overdub")),
                                None,
                                22.0,
                                9.5,
                                false,
                                |s| {
                                    s.client.ext.looper.after_record = "overdub".to_string();
                                    s.proto.set_looper(json!({ "afterRecord": "overdub" }));
                                },
                            )),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(12.0)
                    .flex_wrap()
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("looper.armThreshold"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(arm_row),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("looper.longestLoop"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(max_row),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("looper.timingOffset"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(skinned_button(
                                "loop/opt/al-",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some("−"),
                                Some(20.0),
                                20.0,
                                9.5,
                                false,
                                move |s| {
                                    let v = (align_ms - 1.0).clamp(align_min, align_max);
                                    s.client.ext.looper.align_offset_ms = v;
                                    s.proto.set_looper(json!({ "alignOffsetMs": v }));
                                },
                            ))
                            .child(
                                text(format!("{align_ms:+.0} ms"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(skinned_button(
                                "loop/opt/al+",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                None,
                                Some("+"),
                                Some(20.0),
                                20.0,
                                9.5,
                                false,
                                move |s| {
                                    let v = (align_ms + 1.0).clamp(align_min, align_max);
                                    s.client.ext.looper.align_offset_ms = v;
                                    s.proto.set_looper(json!({ "alignOffsetMs": v }));
                                },
                            )),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("looper.memoryLimit"))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(mem_row)
                            .child(
                                text(tr_args(
                                    "looper.mbInUse",
                                    &[
                                        ("memoryMb", &format!("{:.0}", l.memory_mb)),
                                        ("memoryBudgetMb", &format!("{:.0}", l.memory_budget_mb)),
                                    ],
                                ))
                                .font(theme.ui_font(9.5, 600.0))
                                .color(if mem_pct > 80.0 {
                                    theme.warning()
                                } else {
                                    theme.text_muted()
                                }),
                            ),
                    ),
            );
        container = container.child(scrolled("options", opts_panel));
    }

    if s.looper_projects_open {
        let mut pcol = col().w_full().px(12.0).py(8.0).gap(5.0).fill(theme.surface());
        let heading = |key: &str| {
            text(tr_upper(key))
                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                .color(theme.text_muted())
        };
        // The loop as files: its mix, once round or a few times, or each layer.
        let times = ui_shared::LOOPER_EXPORT_REPEATS;
        let export_button = |key: &str, label: &str, tip: String, what: &'static str, repeats: i32| {
            skinned_button(
                key,
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(label),
                None,
                24.0,
                10.0,
                l.layer_count == 0,
                move |s| {
                    s.looper_projects_open = false;
                    s.proto
                        .send("exportLooperProject", json!({ "as": what, "repeats": repeats }));
                },
            )
            .help(tip)
        };
        pcol = pcol
            .child(heading("looper.exportThisLoop"))
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .flex_wrap()
                    .child(export_button(
                        "loop/export/mix",
                        tr("looper.exportMix"),
                        tr("looper.exportMixTip").to_string(),
                        "mix",
                        1,
                    ))
                    .child(export_button(
                        "loop/export/mix-times",
                        &tr_args("looper.exportMixTimes", &[("count", &times)]),
                        tr_args("looper.exportMixTimesTip", &[("count", &times)]),
                        "mix",
                        times,
                    ))
                    .child(export_button(
                        "loop/export/stems",
                        tr("looper.exportEachLayer"),
                        tr("looper.exportEachLayerTip").to_string(),
                        "stems",
                        1,
                    )),
            )
            .child(heading("looper.savedLoops"));

        if l.projects.is_empty() {
            pcol = pcol.child(
                text(tr("looper.noSavedLoopsYet"))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_muted()),
            );
        } else {
            let need_load_confirm = l.dirty;

            for pr in &l.projects {
                let pid1 = pr.id.clone();
                let pid2 = pr.id.clone();
                let title = if pr.title.is_empty() {
                    tr("common.untitledLoop")
                } else {
                    pr.title.as_str()
                };
                let mut detail = tr_args(
                    "looper.layers3",
                    &[
                        ("lengthSec", &format!("{:.1} s", pr.length_sec)),
                        ("count", &pr.layer_count),
                    ],
                );

                if pr.bars > 0 {
                    detail += &tr_args("looper.bars3", &[("bars", &pr.bars)]);
                }

                pcol = pcol.child(
                    row()
                        .key(format!("loop/proj/{}", pr.id))
                        .w_full()
                        .px(8.0)
                        .py(5.0)
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(
                            text(title)
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text())
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(text(detail).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                        .child(skinned_button(
                            &format!("loop/pload/{}", pr.id),
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            None,
                            Some(tr("common.open")),
                            None,
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                if need_load_confirm {
                                    s.ask_confirm(
                                        tr("looper.openLoop"),
                                        tr("looper.openThisLoopTheOne"),
                                        tr("common.open"),
                                        ConfirmAction::LoadLooperProject(pid1.clone()),
                                    );
                                } else {
                                    s.proto.send("loadLooperProject", json!({ "projectId": pid1 }));
                                    s.looper_projects_open = false;
                                }
                            },
                        ))
                        .child(skinned_button(
                            &format!("loop/pdel/{}", pr.id),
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
                                s.ask_confirm(
                                    tr("common.deleteLoop"),
                                    tr("looper.deleteThisSavedLoop"),
                                    tr("common.delete"),
                                    ConfirmAction::DeleteLooperProject(pid2.clone()),
                                );
                            },
                        )),
                );
            }
        }

        container = container.child(scrolled("loops", pcol));
    }

    if s.looper_layers_open {
        let mut layers_col = col().w_full().px(12.0).py(8.0).gap(6.0).fill(theme.surface());
        let busy = l
            .layers
            .iter()
            .any(|layer| layer.recording || layer.retone_progress.is_some());
        let riff_dd = {
            let riffs = &s.client.ext.riffs.riffs;

            if riffs.is_empty() {
                el()
            } else {
                // The preferred take, else the last, as the other UIs pick it.
                let mut items: Vec<DropdownItem> = Vec::new();
                let mut take_ids: Vec<String> = Vec::new();

                for r in riffs {
                    let preferred = r.takes.iter().find(|t| t.id == r.preferred_take_id);

                    if let Some(take) = preferred.or_else(|| r.takes.last()) {
                        let title = if r.title.is_empty() {
                            tr("common.riff")
                        } else {
                            r.title.as_str()
                        };
                        items.push(DropdownItem::new(title, false));
                        take_ids.push(take.id.clone());
                    }
                }

                dropdown(
                    "loop/add-riff",
                    s,
                    theme,
                    tr("app.addRiff"),
                    Some(104.0),
                    22.0,
                    items,
                    move |s, i| {
                        if let Some(take_id) = take_ids.get(i) {
                            s.proto.send("addRiffAsLooperLayer", json!({ "takeId": take_id }));
                        }
                    },
                )
            }
        };
        layers_col = layers_col.child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    text(tr_upper("common.layers"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(riff_dd)
                .child(skinned_button(
                    "loop/reamp-all",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("looper.reAmpAllWithThe")),
                    None,
                    22.0,
                    10.0,
                    l.layers.is_empty() || busy,
                    |s| {
                        // No presetId: the engine then re-amps through the live rig and its active
                        // scene (PluginControllerLooper.cpp), as the WebView asks.
                        s.proto.send("retoneLooperLayer", json!({ "layerIds": "all" }));
                    },
                )),
        );

        for (idx, layer) in l.layers.iter().enumerate() {
            let lid1 = layer.id.clone();
            let lid2 = layer.id.clone();
            let lid3 = layer.id.clone();
            let lid4 = layer.id.clone();
            let lid5 = layer.id.clone();
            let lid6 = layer.id.clone();
            let lid7 = layer.id.clone();
            let lid8 = layer.id.clone();
            let lid9 = layer.id.clone();
            let lid_ren = layer.id.clone();
            let lid_sub = layer.id.clone();
            let lid_blur = layer.id.clone();
            let title_orig = layer.title.clone();
            let muted = layer.muted;
            let solo = layer.solo;
            let level_norm = (layer.level / 2.0).clamp(0.0, 1.0) as f32;
            let bal_norm = ((layer.balance + 1.0) * 0.5).clamp(0.0, 1.0) as f32;
            let bal_lbl = crate::model::format_pan(layer.balance);
            let is_renaming = s.looper_layer_rename_id.as_deref() == Some(layer.id.as_str());
            let lcol = looper_layer_swatch(idx);

            // Per-layer mini waveform
            let mw = 68.0_f32;
            let mh = 20.0_f32;
            let mut msh = Shape::new().view_box(mw, mh);
            let mmid = mh * 0.5;
            msh = msh.line(
                [0.0, mmid],
                [mw, mmid],
                1.0,
                LineCap::Butt,
                set_alpha(theme.text(), 0.14),
            );

            if !layer.peaks.is_empty() {
                let n = layer.peaks.len().max(1);
                let wcol = if muted {
                    set_alpha(theme.text_muted(), 0.35)
                } else {
                    set_alpha(lcol, 0.85)
                };

                for (i, &pk) in layer.peaks.iter().enumerate() {
                    let x = (i as f32 / n as f32) * mw;
                    let amp = pk.clamp(0.0, 1.0) * (mh * 0.44);
                    msh = msh.line([x, mmid - amp], [x, mmid + amp], 1.2, LineCap::Butt, wcol);
                }
            }

            let title_el = if is_renaming {
                row()
                    .w(118.0)
                    .h(22.0)
                    .px(5.0)
                    .center_y()
                    .radius(4.0)
                    .fill(theme.input())
                    .border(1.0, theme.accent())
                    .child(
                        text_input(&s.looper_layer_rename_edit, theme.ui_font(11.0, 600.0))
                            .single_line()
                            .label(tr("looper.layerName"))
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.looper_layer_rename_edit)
                            .on_submit(move |s: &mut AppState, _tx| {
                                let nm = s.looper_layer_rename_edit.text.trim().to_string();

                                if !nm.is_empty() {
                                    s.proto.set_looper_layer(json!({ "layerId": lid_sub, "title": nm }));
                                }

                                s.looper_layer_rename_id = None;
                            })
                            .on_focus_lost(move |s: &mut AppState, _tx| {
                                if s.looper_layer_rename_id.as_deref() == Some(lid_blur.as_str()) {
                                    let nm = s.looper_layer_rename_edit.text.trim().to_string();

                                    if !nm.is_empty() {
                                        s.proto.set_looper_layer(json!({ "layerId": lid_blur, "title": nm }));
                                    }

                                    s.looper_layer_rename_id = None;
                                }
                            })
                            .on_key(|s: &mut AppState, ev, _tx| {
                                if ev.key == Key::Escape {
                                    s.looper_layer_rename_id = None;
                                    true
                                } else {
                                    false
                                }
                            }),
                    )
            } else {
                row()
                    .w(118.0)
                    .gap(4.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.looper_layer_rename_id = Some(lid_ren.clone());
                        s.looper_layer_rename_edit = crate::text_field::TextEdit::new(&title_orig);
                    })
                    .child(
                        text(layer.title.as_str())
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text())
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(icon_el(&s.assets, "ui-edit", 10.0, theme.text_muted()))
            };

            let lrow = fit_row(s, &format!("loop/layer/{}", layer.id), || {
                let mut lrow = row()
                    .key(format!("loop/layer/{}", layer.id))
                    .px(8.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(el().size(10.0, 20.0).radius(3.0).fill(lcol))
                    .child(title_el)
                    .child(if layer.recording {
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(rec_col, 0.2))
                            .border(1.0, rec_col)
                            .child(
                                text(tr("looper.recording"))
                                    .font(theme.ui_font(9.0, 700.0))
                                    .color(rec_col),
                            )
                    } else {
                        el().w(mw)
                            .h(mh)
                            .radius(4.0)
                            .fill(theme.input())
                            .child(canvas(msh).size(mw, mh))
                    })
                    .child(skinned_button(
                        &format!("loop/reamp/{}", layer.id),
                        theme,
                        &s.assets,
                        if layer.is_reamped {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Soft
                        },
                        Some("ui-refresh"),
                        Some(if layer.preset_name.is_empty() {
                            tr("app.reAmp")
                        } else {
                            layer.preset_name.as_str()
                        }),
                        None,
                        22.0,
                        9.5,
                        layer.recording || layer.retone_progress.is_some(),
                        move |s| {
                            s.proto.send("retoneLooperLayer", json!({ "layerIds": [lid1] }));
                        },
                    ));

                if let Some(progress) = layer.retone_progress {
                    lrow = lrow.child(
                        text(tr_args(
                            "looper.reAmping",
                            &[("retoneProgress", &format!("{:.0}", progress * 100.0))],
                        ))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.accent()),
                    );
                } else if layer.tone_changed {
                    lrow = lrow.child(
                        text(tr("app.toneEdited"))
                            .font(theme.ui_font(9.0, 600.0))
                            .color(theme.warning()),
                    );
                }

                if layer.has_original {
                    lrow = lrow.child(skinned_button(
                        &format!("loop/rev/{}", layer.id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        narrow_icon("ui-undo"),
                        Some(tr("app.revertTone")),
                        None,
                        22.0,
                        9.5,
                        false,
                        move |s| {
                            s.proto
                                .send("retoneLooperLayer", json!({ "layerIds": [lid6], "revert": true }));
                        },
                    ));
                }

                lrow = lrow
                    .child(spacer())
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("common.level"))
                                    .font(theme.ui_font(9.5, 600.0))
                                    .color(theme.text_muted()),
                            )
                            .child(h_slider(
                                &format!("loop/lvl/{}", layer.id),
                                theme,
                                68.0,
                                level_norm,
                                0.5,
                                move |s, n| {
                                    let v = (n as f64 * 2.0).clamp(0.0, 2.0);
                                    s.proto.set_looper_layer(json!({ "layerId": lid7, "level": v }));
                                },
                            ))
                            .child(
                                text(format!("{:.0}%", layer.level * 100.0))
                                    .font(theme.ui_font(9.5, 600.0))
                                    .color(theme.text_secondary())
                                    .w(30.0),
                            ),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(tr("common.balance"))
                                    .font(theme.ui_font(9.5, 600.0))
                                    .color(theme.text_muted()),
                            )
                            .child(h_slider(
                                &format!("loop/bal/{}", layer.id),
                                theme,
                                52.0,
                                bal_norm,
                                0.5,
                                move |s, n| {
                                    let v = (n as f64 * 2.0 - 1.0).clamp(-1.0, 1.0);
                                    s.proto.set_looper_layer(json!({ "layerId": lid8, "balance": v }));
                                },
                            ))
                            .child(
                                text(bal_lbl)
                                    .font(theme.ui_font(9.5, 600.0))
                                    .color(theme.text_secondary())
                                    .w(24.0),
                            ),
                    )
                    .child(skinned_button(
                        &format!("loop/m/{}", layer.id),
                        theme,
                        &s.assets,
                        if muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
                        None,
                        Some("M"),
                        Some(22.0),
                        22.0,
                        9.5,
                        false,
                        move |s| {
                            s.proto.set_looper_layer(json!({ "layerId": lid2, "muted": !muted }));
                        },
                    ))
                    .child(skinned_button(
                        &format!("loop/s/{}", layer.id),
                        theme,
                        &s.assets,
                        if solo { ButtonLook::Active } else { ButtonLook::Tool },
                        None,
                        Some("S"),
                        Some(22.0),
                        22.0,
                        9.5,
                        false,
                        move |s| {
                            s.proto.set_looper_layer(json!({ "layerId": lid3, "solo": !solo }));
                        },
                    ))
                    .children((!layer.recording).then(|| {
                        skinned_button(
                            &format!("loop/riff/{}", layer.id),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            narrow_icon("ui-jam"),
                            Some(tr("common.riff")),
                            None,
                            22.0,
                            9.5,
                            false,
                            move |s| {
                                s.proto
                                    .send("exportLooperLayer", json!({ "layerId": lid9, "as": "riff" }));
                            },
                        )
                    }))
                    .children((!layer.recording).then(|| {
                        skinned_button(
                            &format!("loop/wav/{}", layer.id),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            narrow_icon("ui-save"),
                            Some("WAV"),
                            None,
                            22.0,
                            9.5,
                            false,
                            move |s| {
                                s.proto
                                    .send("exportLooperLayer", json!({ "layerId": lid4, "as": "wetWav" }));
                            },
                        )
                    }))
                    .child(skinned_button(
                        &format!("loop/del/{}", layer.id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(22.0),
                        22.0,
                        10.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("common.delete"),
                                tr("layouts.deleteLayer"),
                                tr("common.delete"),
                                crate::app_state::ConfirmAction::DeleteLooperLayer(lid5.clone()),
                            );
                        },
                    ));
                lrow
            });
            layers_col = layers_col.child(lrow);
        }

        if l.layers.is_empty() {
            layers_col = layers_col.child(
                text(tr("looper.noLayersYetPressRec"))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_muted()),
            );
        }

        container = container.child(scrolled("layers", layers_col));
    }

    container
}

/// Right-click MIDI Learn context menu (`midiLearnMenu.ts`).
pub fn build_midi_learn_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some((target_spec, label, x, y)) = s.midi_learn_menu.clone() else {
        return el();
    };

    let (address, node_selector) = match target_spec.split_once('|') {
        Some((a, sel)) => (a.to_string(), sel.to_string()),
        None => (target_spec.clone(), String::new()),
    };

    let addr1 = address.clone();
    let sel1 = node_selector.clone();
    let lbl1 = label.clone();
    let addr_pr = address.clone();
    let sel_pr = node_selector.clone();
    let lbl_pr = label.clone();
    let addr_tog = address.clone();
    let sel_tog = node_selector.clone();
    let lbl_tog = label.clone();
    let active_pid = s.client.active_preset_id.as_str();
    let existing_preset_slot = s
        .client
        .ext
        .automation
        .slots
        .iter()
        .find(|sl| {
            !sl.preset_id.is_empty()
                && sl.preset_id == active_pid
                && sl.address == address
                && (sl.node_selector == node_selector || sl.node_selector.is_empty())
        })
        .cloned();
    let existing_global_slot = s
        .client
        .ext
        .automation
        .slots
        .iter()
        .find(|sl| sl.preset_id.is_empty() && sl.address == address)
        .cloned();
    let existing_slot = existing_preset_slot
        .as_ref()
        .filter(|sl| !sl.midi_desc.is_empty())
        .or_else(|| existing_global_slot.as_ref().filter(|sl| !sl.midi_desc.is_empty()))
        .cloned();
    let has_midi = existing_slot.is_some();
    let is_learning = !s.client.ext.automation.midi_learn_slot_id.is_empty();

    let item = |key: &str, text_str: &str, danger: bool, on_click: Box<dyn Fn(&mut AppState)>| {
        row()
            .key(key)
            .w_full()
            .h(28.0)
            .px(10.0)
            .center_y()
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                on_click(s);
                s.midi_learn_menu = None;
            })
            .child(text(text_str).font(theme.ui_font(11.5, 500.0)).color(if danger {
                theme.error()
            } else {
                theme.modal_text()
            }))
    };

    let mut card = col()
        .key("midi-learn-menu/card")
        .w(s.fit_w(248.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(8.0, 24.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(label)
                .font(theme.ui_font(10.0, 700.0))
                .color(theme.modal_text_muted())
                .px(10.0)
                .py(4.0)
                .truncate(),
        )
        // Delegate slot resolution, limits, and MIDI learn arming to the shared C++ backend.
        .child(item(
            "mlm/learn",
            tr("app.midiLearnGlobal"),
            false,
            Box::new(move |s| {
                let _ = &sel1;
                s.proto.arm_control_midi_learn(&addr1, "global", None, &lbl1, None);
                s.client.set_toast(tr("app.midiLearnArmedGlobalMove").to_string());
            }),
        ))
        .child(item(
            "mlm/learn-preset",
            tr("app.midiLearnThisPreset"),
            false,
            Box::new(move |s| {
                let nid = sel_pr.strip_prefix("id:").filter(|x| !x.is_empty());
                s.proto.arm_control_midi_learn(&addr_pr, "preset", nid, &lbl_pr, None);
                s.client.set_toast(tr("app.midiLearnArmedThisPreset").to_string());
            }),
        ))
        .child(item(
            "mlm/learn-toggle",
            tr("app.midiLearnToggleLatch"),
            false,
            Box::new(move |s| {
                let nid = sel_tog.strip_prefix("id:").filter(|x| !x.is_empty());
                let scope = if nid.is_some() { "preset" } else { "global" };
                s.proto.arm_control_midi_learn(&addr_tog, scope, nid, &lbl_tog, Some(2));
                s.client.set_toast(tr("app.midiLearnArmedToggleLatch").to_string());
            }),
        ))
        .child(item(
            "mlm/open",
            tr("app.openMidiMappings"),
            false,
            Box::new(|s| {
                s.midi_modal_open = true;
                s.midi_modal_tab = 0;
            }),
        ));

    if is_learning {
        card = card.child(item(
            "mlm/cancel",
            tr("midi.cancelMidiLearn"),
            true,
            Box::new(|s| {
                s.proto.send("cancelMidiLearn", json!({}));
                s.client.ext.automation.midi_learn_slot_id.clear();
                s.client.set_toast(tr("app.cancelledMidiLearn").to_string());
            }),
        ));
    }

    if has_midi {
        if let Some(ex) = existing_slot {
            card = card.child(item(
                "mlm/clear",
                tr("midi.clearMidiMapping"),
                true,
                Box::new(move |s| {
                    let scope = if ex.preset_id.is_empty() { "global" } else { "preset" };
                    let nid = ex.node_selector.strip_prefix("id:").filter(|x| !x.is_empty());
                    s.proto.clear_control_midi_learn(&ex.address, scope, nid);
                    s.client.set_toast(tr("app.clearedMidiMapping").to_string());
                }),
            ));
        }
    }

    let mx = x.clamp(8.0, (s.viewport[0] - 256.0).max(8.0));
    let my = y.clamp(8.0, (s.viewport[1] - 180.0).max(8.0));

    el().key("midi-learn-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.midi_learn_menu = None)
        .child(card.absolute(mx, my))
}

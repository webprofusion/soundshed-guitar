use super::number_field::{NumberField, number_text};
use super::*;
use crate::ui::dialog::Centred;
use crate::ui::page_bar::PageBar;
use crate::ui::scroll_bar::ScrollBar;

static REFERENCE: NumberField = NumberField {
    min: 400.0,
    max: 480.0,
    step: 0.1,
    value: |s| s.client.ext.tuner.reference_hz,
    set: |s, hz| {
        s.client.ext.tuner.reference_hz = hz;
        s.client.ext.tuner.intonation.reference_hz = hz;
        s.proto
            .tuner_action("setReference", json!({ "referenceFrequency": hz }));
    },
    edit: |s| &mut s.tuner_ref_edit,
};

pub(super) const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
pub(super) const NOTE_ENHARMONIC: [&str; 12] = [
    "C", "C#/Db", "D", "D#/Eb", "E", "F", "F#/Gb", "G", "G#/Ab", "A", "A#/Bb", "B",
];

// ── Tuner Modal (tuner-modal.html + tuner.ts + tunerIntonationView.ts) ─────────

pub(super) fn quality_color(q: IntonationQuality, theme: &Theme) -> Color {
    match q {
        IntonationQuality::Excellent | IntonationQuality::Good => theme.success(),
        IntonationQuality::Fair => theme.accent(),
        IntonationQuality::Poor => theme.warning(),
    }
}

/// The tuner's controls, and its reading `width` wide.
struct Parts {
    intonation: El,
    mute: El,
    units: El,
    reference: El,
    reading: El,
}

/// `short`: with its gaps closed up, for a phone's page.
fn parts(s: &AppState, theme: &Theme, width: f32, short: bool) -> Parts {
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
        let beside = |step: usize| {
            note_idx
                .filter(|_| t.detected)
                .map_or("", |i| NOTE_ENHARMONIC[(i + step) % 12])
                .to_string()
        };
        let main = if t.detected {
            t.note_name.clone()
        } else {
            tr("tuner.playAString").to_string()
        };
        (beside(11), main, beside(1))
    };

    let compact_face = short || t.intonation_mode;

    // Signature sliding puck over fixed 60×60 center target ring (tuner.css & Instruments.cpp).
    let track_w = (width - 120.0).max(160.0);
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
        String::new()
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

    let mute_ink = if t.live_mode {
        theme.modal_text_muted()
    } else {
        theme.accent()
    };

    let intonation = el()
        .key("tuner/intonation")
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
        .child(
            text(tr("common.intonation"))
                .font(theme.ui_font(12.0, 500.0))
                .color(if t.intonation_mode {
                    theme.on_accent()
                } else {
                    theme.modal_text_secondary()
                }),
        );
    let mute = el()
        .key("tuner/mute")
        .role("button")
        .focusable(true)
        .h(28.0)
        .px(8.0)
        .radius(6.0)
        .fill(if t.live_mode {
            Color::TRANSPARENT
        } else {
            set_alpha(theme.accent(), 0.16)
        })
        .hover_fill(set_alpha(theme.modal_text(), 0.08))
        .cursor(Cursor::Pointer)
        .help(if !t.live_mode {
            tr("common.unmuteOutput")
        } else {
            tr("tuner.muteOutputWhileTuning")
        })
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
        .child(
            row()
                .h(28.0)
                .center_y()
                .gap(6.0)
                .child(icon_el(
                    &s.assets,
                    if !t.live_mode { "ui-out-muted" } else { "ui-speaker" },
                    18.0,
                    mute_ink,
                ))
                .child(text(tr("common.mute")).font(theme.ui_font(12.0, 600.0)).color(mute_ink)),
        );

    let note_size = if compact_face { 60.0 } else { 72.0 };
    let main_note_block = col()
        .items_center()
        .justify_center()
        .min_h(note_size * if short { 1.2 } else { 1.4 })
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
                .font(if t.detected {
                    theme.ui_font(note_size, 300.0)
                } else {
                    theme.ui_font(22.0, 400.0)
                })
                .color(if t.detected {
                    theme.modal_text()
                } else {
                    theme.modal_text_muted()
                }),
        );

    let display_pad_y = match (short, compact_face) {
        (true, _) => 6.0,
        (_, true) => 16.0,
        _ => 28.0,
    };

    let note_stage = col()
        .w_full()
        .px(20.0)
        .py(display_pad_y)
        .gap(match (short, compact_face) {
            (true, _) => 4.0,
            (_, true) => 10.0,
            _ => 18.0,
        })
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
                .pt(match (short, compact_face) {
                    (true, _) => 0.0,
                    (_, true) => 4.0,
                    _ => 12.0,
                })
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
        scroll_body = tuner_intonation::append_intonation_panel(s, theme, t, scroll_body);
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

    // The reference frequency, typed or stepped.
    let ref_value_box = row()
        .key("tuner/ref-val")
        .w(70.0)
        .h(32.0)
        .px(8.0)
        .center_y()
        .fill(theme.input())
        .child(
            number_text(
                &REFERENCE,
                &s.tuner_ref_edit,
                format!("{:.1}", t.reference_hz),
                13.5,
                theme,
            )
            .label(tr("app.a4ReferenceHz"))
            .help(tr("app.a4ReferenceHz")),
        );

    let ref_step = |key: &str, sign: &str, by: f64| {
        el().key(key)
            .role("button")
            .focusable(true)
            .size(28.0, 32.0)
            .center()
            .fill(theme.input())
            .hover_fill(set_alpha(theme.modal_text(), 0.1))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| REFERENCE.nudge(s, by))
            .child(
                text(sign)
                    .font(theme.ui_font(14.0, 600.0))
                    .color(theme.modal_text_secondary()),
            )
    };
    let rule = || el().w(1.0).h(32.0).fill(theme.modal_border());
    let ref_spinner = row()
        .radius(6.0)
        .clip_rounded(6.0)
        .border(
            1.0,
            if s.tuner_ref_edit.focused {
                theme.accent()
            } else {
                theme.modal_border()
            },
        )
        .child(ref_step("tuner/ref-dec", "−", -1.0))
        .child(rule())
        .child(ref_value_box)
        .child(rule())
        .child(ref_step("tuner/ref-inc", "+", 1.0));
    // "A4 = 440.0 Hz" with the number in its box.
    let a4 = tr_args("tuner.a4", &[("hz", &'\n')]);
    let (before, after) = a4.split_once('\n').unwrap_or((&a4, ""));
    let word = |t: &str| {
        text(t.trim())
            .font(theme.ui_font(13.0, 500.0))
            .color(theme.modal_text_secondary())
    };
    let reference = row()
        .gap(8.0)
        .center_y()
        .child(word(before))
        .child(ref_spinner)
        .child(word(after));

    Parts {
        intonation,
        mute,
        units: unit_group,
        reference,
        reading: scroll_body,
    }
}

/// The tuner as a page of a small window: its controls on one line, and the reading in the rest.
pub fn build_tuner_page(s: &AppState, theme: &Theme) -> El {
    let rail = if s.has_nav_rail() { 60.0 } else { 0.0 };
    let width = (s.right_edge() - s.left_edge() - rail).min(640.0);
    let p = parts(s, theme, width, s.is_phone());
    let name = text(tr("common.tuner"))
        .font(theme.ui_font(14.0, 650.0))
        .color(theme.modal_text());
    let bar = PageBar::new(name)
        .find([p.units, spacer(), p.reference, spacer()])
        .tail([
            p.intonation,
            p.mute,
            close_button(s, theme, "tuner/close", AppState::close_tuner),
        ])
        .build(s, theme)
        .fill(theme.modal_bg_raised());

    col()
        .key("tuner/page")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(theme.modal_bg())
        .child(bar)
        .child(
            col()
                .key("tuner/scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .items_center()
                .scroll_with_bar(theme)
                .child(spacer())
                .child(p.reading.w(width))
                .child(spacer()),
        )
}

pub fn build_tuner_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let card_w = s.fit_w(560.0);
    let p = parts(s, theme, card_w, false);

    // Raised header band matching tuner.css (.tuner-header) & Instruments.cpp
    let header = row()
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
        .child(p.intonation)
        .child(p.mute)
        .child(close_button(s, theme, "tuner/close", AppState::close_tuner));

    // Raised footer controls bar (tuner.css:323-336): [Cents|Hz]   A4 = [−][440.0][+] Hz
    let controls = row()
        .w_full()
        .px(20.0)
        .py(16.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .flex_wrap()
        .fill(theme.modal_bg_raised())
        .child(p.units)
        .child(p.reference);

    let body = col()
        .key("tuner/card")
        .w(card_w)
        .max_h(s.fit_h(900.0))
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
                .shrink()
                .min_h(0.0)
                .key("tuner/scroll")
                .scroll_with_bar(theme)
                .child(p.reading),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(controls);

    el().key("tuner/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_in_reach(s)
        .fill(argb(0xB3000000))
        .on_press(AppState::close_tuner)
        .child(body)
}

// ── Metronome Modal (metronome-modal.html + metronome.ts) ──────────────────────

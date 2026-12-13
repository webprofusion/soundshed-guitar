#![allow(dead_code)]

use crate::app_state::AppState;
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, fill_circle, icon_el, rotary_knob, skinned_button, toggle_switch};
use rune::{
    Color, Cursor, El, LineCap, ScrollSpec, Shape, canvas, col, el, row, spacer, text, text_input,
};
use serde_json::json;

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

// ── Tuner Modal (tuner-modal.html + tuner.ts + tunerIntonationView.ts) ─────────

pub fn build_tuner_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let t = &s.client.ext.tuner;
    let cents = t.cent_offset.clamp(-50.0, 50.0);
    let in_tune = t.detected && cents.abs() <= 3.0;
    let close = t.detected && cents.abs() <= 10.0;

    let indicator_col = if !t.detected {
        theme.modal_text_muted()
    } else if in_tune {
        theme.success()
    } else if close {
        theme.warning()
    } else {
        theme.error()
    };

    // Adjacent note names (handles both "C#" and "C#/Db" style engine names)
    let primary_note = t.note_name.split('/').next().unwrap_or(t.note_name.as_str()).trim();
    let note_idx = NOTE_NAMES.iter().position(|&n| n.eq_ignore_ascii_case(primary_note));
    let prev_note = note_idx.map(|i| NOTE_NAMES[(i + 11) % 12]).unwrap_or("");
    let next_note = note_idx.map(|i| NOTE_NAMES[(i + 1) % 12]).unwrap_or("");

    // Pitch track canvas (-50..+50 cents)
    let track_w = 430.0_f32;
    let track_h = 46.0_f32;
    let mut sh = Shape::new().view_box(track_w, track_h);
    let mid_x = track_w * 0.5;
    let mid_y = track_h * 0.5;
    // Horizontal rail
    sh = sh.line([16.0, mid_y], [track_w - 16.0, mid_y], 3.0, LineCap::Round, set_alpha(theme.modal_text(), 0.14));
    // Tick marks every 10 cents
    for tick in -5..=5 {
        let frac = (tick as f32 + 5.0) / 10.0;
        let x = 16.0 + frac * (track_w - 32.0);
        let major = tick == 0 || tick == -5 || tick == 5;
        let half = if tick == 0 { 16.0 } else if major { 10.0 } else { 6.0 };
        let col = if tick == 0 {
            if in_tune { theme.success() } else { set_alpha(theme.modal_text(), 0.45) }
        } else {
            set_alpha(theme.modal_text(), 0.22)
        };
        sh = sh.line([x, mid_y - half], [x, mid_y + half], if tick == 0 { 2.5 } else { 1.2 }, LineCap::Round, col);
    }
    // Moving needle / glowing dot
    if t.detected {
        let norm = ((cents + 50.0) / 100.0) as f32;
        let nx = 16.0 + norm * (track_w - 32.0);
        // Fill bar from center to needle
        sh = sh.line([mid_x, mid_y], [nx, mid_y], 4.0, LineCap::Round, set_alpha(indicator_col, 0.5));
        sh = fill_circle(sh, [nx, mid_y], 9.0, indicator_col);
        sh = fill_circle(sh, [nx, mid_y], 4.0, Color::WHITE);
    }

    let readout = if !t.detected {
        "Play a string…".to_string()
    } else if t.show_hz {
        format!("{:.1} Hz", t.frequency)
    } else {
        format!("{:+.1} cents", t.cent_offset)
    };

    let header = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(icon_el(&s.assets, "ui-tuner", 16.0, theme.accent()))
        .child(text("Chromatic Tuner").font(theme.title_font(14.5)).color(theme.modal_text()))
        .child(spacer())
        .child(skinned_button(
            "tuner/intonation",
            theme,
            &s.assets,
            if t.intonation_mode { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("Intonation"),
            None,
            26.0,
            11.0,
            false,
            |s| s.client.ext.tuner.intonation_mode = !s.client.ext.tuner.intonation_mode,
        ))
        .child(skinned_button(
            "tuner/mute",
            theme,
            &s.assets,
            if !t.live_mode { ButtonLook::Unsaved } else { ButtonLook::Edged },
            Some(if !t.live_mode { "ui-out-muted" } else { "ui-out-speaker" }),
            Some(if !t.live_mode { "Muted" } else { "Mute" }),
            None,
            26.0,
            11.0,
            false,
            |s| {
                let next_live = !s.client.ext.tuner.live_mode;
                s.client.ext.tuner.live_mode = next_live;
                s.proto.tuner_action("setLiveMode", json!({ "liveMode": next_live }));
            },
        ))
        .child(skinned_button(
            "tuner/close",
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
                s.tuner_modal_open = false;
                s.proto.tuner_action("stop", json!({}));
            },
        ));

    let note_stage = col()
        .w_full()
        .py(14.0)
        .px(16.0)
        .gap(8.0)
        .items_center()
        .radius(10.0)
        .fill(theme.input())
        .border(1.0, if in_tune { theme.success() } else { theme.modal_border() })
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("-50").font(theme.ui_font(10.0, 600.0)).color(theme.modal_text_muted()))
                .child(text(readout).font(theme.ui_font(12.5, 700.0)).color(indicator_col))
                .child(text("+50").font(theme.ui_font(10.0, 600.0)).color(theme.modal_text_muted())),
        )
        .child(canvas(sh).size(track_w, track_h))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_center()
                .gap(32.0)
                .child(
                    text(prev_note)
                        .font(theme.ui_font(18.0, 600.0))
                        .color(set_alpha(theme.modal_text_muted(), 0.55)),
                )
                .child(
                    row()
                        .items_end()
                        .gap(3.0)
                        .child(
                            text(if t.detected { t.note_name.as_str() } else { "--" })
                                .font(theme.title_font(44.0))
                                .color(if in_tune { theme.success() } else { theme.modal_text() }),
                        )
                        .child(if t.detected {
                            text(format!("{}", t.octave))
                                .font(theme.ui_font(16.0, 700.0))
                                .color(theme.modal_text_secondary())
                                .pb(8.0)
                        } else {
                            el()
                        }),
                )
                .child(
                    text(next_note)
                        .font(theme.ui_font(18.0, 600.0))
                        .color(set_alpha(theme.modal_text_muted(), 0.55)),
                ),
        );

    let mut body = col()
        .key("tuner/card")
        .w(500.0)
        .padding(16.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(note_stage);

    // Optional guided Intonation Check panel
    if t.intonation_mode {
        let advice = if let Some(open_c) = t.intonation_open_cents {
            if t.detected {
                let delta = t.cent_offset - open_c;
                if delta.abs() <= 2.0 {
                    format!("12th fret delta: {delta:+.1} cents — Intonation is spot on!")
                } else if delta > 0.0 {
                    format!("12th fret is sharp ({delta:+.1} cents) — Move saddle BACK (lengthen string)")
                } else {
                    format!("12th fret is flat ({delta:+.1} cents) — Move saddle FORWARD (shorten string)")
                }
            } else {
                format!("Open string captured ({} at {open_c:+.1}c). Now fret at 12th fret.", t.intonation_open_note)
            }
        } else {
            "Tune the open string, click 'Capture Open', then play the 12th fret.".to_string()
        };

        let mut chips = row().gap(6.0).wrap();
        for res in &t.intonation_results {
            chips = chips.child(
                el().px(8.0)
                    .py(3.0)
                    .radius(5.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(format!("{}: {:+.1}c", res.open_note, res.delta_cents))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(if res.delta_cents.abs() <= 2.5 { theme.success() } else { theme.warning() }),
                    ),
            );
        }

        body = body.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(text(advice).font(theme.ui_font(11.5, 500.0)).color(theme.modal_text()))
                .child(
                    row()
                        .gap(6.0)
                        .child(skinned_button(
                            "tuner/int-open",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            None,
                            Some("Capture Open"),
                            None,
                            24.0,
                            11.0,
                            !t.detected,
                            |s| {
                                let t = &mut s.client.ext.tuner;
                                t.intonation_open_note = format!("{}{}", t.note_name, t.octave);
                                t.intonation_open_cents = Some(t.cent_offset);
                            },
                        ))
                        .child(skinned_button(
                            "tuner/int-record",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some("Record 12th Fret"),
                            None,
                            24.0,
                            11.0,
                            t.intonation_open_cents.is_none() || !t.detected,
                            |s| {
                                let t = &mut s.client.ext.tuner;
                                if let Some(oc) = t.intonation_open_cents {
                                    t.intonation_results.push(crate::model_ext::IntonationSample {
                                        open_note: t.intonation_open_note.clone(),
                                        open_cents: oc,
                                        fretted_cents: t.cent_offset,
                                        delta_cents: t.cent_offset - oc,
                                    });
                                    t.intonation_open_cents = None;
                                }
                            },
                        ))
                        .child(skinned_button(
                            "tuner/int-clear",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("Clear"),
                            None,
                            24.0,
                            11.0,
                            t.intonation_results.is_empty(),
                            |s| {
                                s.client.ext.tuner.intonation_results.clear();
                                s.client.ext.tuner.intonation_open_cents = None;
                            },
                        )),
                )
                .child(chips),
        );
    }

    // Bottom controls: Cents/Hz, Live Mode, A4 Reference
    let controls = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(skinned_button(
            "tuner/cents",
            theme,
            &s.assets,
            if !t.show_hz { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("Cents"),
            None,
            26.0,
            11.0,
            false,
            |s| s.client.ext.tuner.show_hz = false,
        ))
        .child(skinned_button(
            "tuner/hz",
            theme,
            &s.assets,
            if t.show_hz { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("Hz"),
            None,
            26.0,
            11.0,
            false,
            |s| s.client.ext.tuner.show_hz = true,
        ))
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(text("Live").font(theme.ui_font(11.0, 600.0)).color(theme.modal_text_secondary()))
                .child(toggle_switch("tuner/live", theme, t.live_mode, false, |s| {
                    let lm = !s.client.ext.tuner.live_mode;
                    s.client.ext.tuner.live_mode = lm;
                    s.proto.tuner_action("setLiveMode", json!({ "liveMode": lm }));
                })),
        )
        .child(spacer())
        .child(
            row()
                .center_y()
                .gap(4.0)
                .child(text("A4").font(theme.ui_font(11.0, 600.0)).color(theme.modal_text_secondary()))
                .child(skinned_button(
                    "tuner/ref-dec",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("−"),
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        let rf = ((s.client.ext.tuner.reference_hz - 0.1) * 10.0).round() / 10.0;
                        let rf = rf.clamp(400.0, 480.0);
                        s.client.ext.tuner.reference_hz = rf;
                        s.proto.tuner_action("setReference", json!({ "referenceFrequency": rf }));
                    },
                ))
                .child(
                    text(format!("{:.1} Hz", t.reference_hz))
                        .font(theme.ui_font(11.5, 700.0))
                        .color(theme.modal_text()),
                )
                .child(skinned_button(
                    "tuner/ref-inc",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("+"),
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        let rf = ((s.client.ext.tuner.reference_hz + 0.1) * 10.0).round() / 10.0;
                        let rf = rf.clamp(400.0, 480.0);
                        s.client.ext.tuner.reference_hz = rf;
                        s.proto.tuner_action("setReference", json!({ "referenceFrequency": rf }));
                    },
                )),
        );

    body = body.child(controls);

    el().key("tuner/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| {
            s.tuner_modal_open = false;
            s.proto.tuner_action("stop", json!({}));
        })
        .child(body)
}

// ── Metronome Modal (metronome-modal.html + metronome.ts) ──────────────────────

pub fn build_metronome_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let mt = &s.client.ext.metronome;

    let time_sigs: &[(&str, i32, i32)] = &[
        ("2/4", 2, 4),
        ("3/4", 3, 4),
        ("4/4", 4, 4),
        ("5/4", 5, 4),
        ("6/8", 6, 8),
        ("7/8", 7, 8),
        ("9/8", 9, 8),
        ("12/8", 12, 8),
    ];
    let sounds: Vec<(String, String)> = if !mt.click_types.is_empty() {
        mt.click_types.clone()
    } else {
        vec![
            ("click".into(), "Click".into()),
            ("woodblock".into(), "Woodblock".into()),
            ("beep".into(), "Synth Beep".into()),
            ("drum".into(), "Drum Kit".into()),
        ]
    };
    let subdivs: &[&str] = &["1/4", "1/8", "1/8T", "1/16", "1/16T", "1/32"];

    let mut ts_row = row().gap(4.0).wrap();
    for &(label, num, den) in time_sigs {
        let active = mt.time_sig_num == num && mt.time_sig_den == den;
        ts_row = ts_row.child(skinned_button(
            &format!("metro/ts/{label}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                let m = &mut s.client.ext.metronome;
                m.time_sig_num = num;
                m.time_sig_den = den;
                m.beat_pattern = (0..num)
                    .map(|i| if i == 0 { "accent" } else { "normal" }.to_string())
                    .collect();
                s.proto.send_metronome(m);
            },
        ));
    }

    let mut sound_row = row().gap(4.0).wrap();
    for (id, label) in &sounds {
        let active = mt.click_type.eq_ignore_ascii_case(id);
        let id_c = id.clone();
        sound_row = sound_row.child(skinned_button(
            &format!("metro/snd/{id}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label.as_str()),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                s.client.ext.metronome.click_type = id_c.clone();
                s.proto.send_metronome(&s.client.ext.metronome);
            },
        ));
    }

    let mut sub_row = row().gap(4.0);
    for &sub in subdivs {
        let active = mt.subdivision == sub;
        sub_row = sub_row.child(skinned_button(
            &format!("metro/sub/{sub}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(sub),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                s.client.ext.metronome.subdivision = sub.to_string();
                s.proto.send_metronome(&s.client.ext.metronome);
            },
        ));
    }

    // Clickable Beat Accent Grid (H -> M -> L -> S)
    let mut beat_grid = row().w_full().gap(6.0).justify_center();
    let beat_count = mt.beat_pattern.len().max(mt.time_sig_num.max(1) as usize);
    for i in 0..beat_count {
        let lvl = mt.beat_pattern.get(i).map(|s| s.as_str()).unwrap_or("normal");
        let is_now = mt.enabled && mt.current_beat == i as i32;
        let (code, bar_h, bar_col) = match lvl {
            "accent" => ("H", 38.0, theme.accent()),
            "medium" => ("M", 26.0, theme.warning()),
            "silent" => ("S", 6.0, set_alpha(theme.modal_text_muted(), 0.25)),
            _ => ("L", 18.0, theme.info_col()),
        };
        beat_grid = beat_grid.child(
            col()
                .key(format!("metro/beat/{i}"))
                .w(42.0)
                .h(66.0)
                .padding(4.0)
                .items_center()
                .justify_end()
                .gap(4.0)
                .radius(6.0)
                .fill(if is_now { set_alpha(bar_col, 0.22) } else { theme.input() })
                .border(1.0, if is_now { bar_col } else { theme.modal_border() })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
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
                })
                .child(el().w(24.0).h(bar_h).radius(4.0).fill(bar_col))
                .child(
                    text(format!("{} {code}", i + 1))
                        .font(theme.ui_font(9.0, 700.0))
                        .color(theme.modal_text_secondary()),
                ),
        );
    }

    let vol_knob = rotary_knob(
        "metro/vol",
        theme,
        &s.assets,
        36.0,
        ((mt.volume_db + 60.0) / 72.0).clamp(0.0, 1.0) as f32,
        0.75,
        "VOLUME",
        &format!("{:.1}dB", mt.volume_db),
        None,
        |s, norm| {
            s.client.ext.metronome.volume_db = (norm as f64) * 72.0 - 60.0;
            s.proto.send_metronome(&s.client.ext.metronome);
        },
    );
    let pan_knob = rotary_knob(
        "metro/pan",
        theme,
        &s.assets,
        36.0,
        ((mt.pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32,
        0.5,
        "PAN",
        if mt.pan.abs() < 0.05 { "C" } else if mt.pan < 0.0 { "L" } else { "R" },
        None,
        |s, norm| {
            s.client.ext.metronome.pan = (norm as f64) * 2.0 - 1.0;
            s.proto.send_metronome(&s.client.ext.metronome);
        },
    );

    let card = col()
        .key("metro/card")
        .w(560.0)
        .padding(16.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(icon_el(&s.assets, "ui-metronome", 16.0, theme.accent()))
                .child(text("Metronome").font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button(
                    "metro/play",
                    theme,
                    &s.assets,
                    if mt.enabled { ButtonLook::Primary } else { ButtonLook::Edged },
                    Some(if mt.enabled { "ui-stop" } else { "ui-play" }),
                    Some(if mt.enabled { "Stop" } else { "Start" }),
                    None,
                    26.0,
                    11.5,
                    false,
                    |s| s.proto.toggle_metronome(&mut s.client),
                ))
                .child(skinned_button(
                    "metro/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    13.0,
                    false,
                    |s| s.metronome_modal_open = false,
                )),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(16.0)
                .padding(12.0)
                .radius(8.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(vol_knob)
                .child(pan_knob)
                .child(spacer())
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(
                            row()
                                .center_y()
                                .gap(6.0)
                                .child(skinned_button("metro/bpm-5", theme, &s.assets, ButtonLook::Tool, None, Some("-5"), Some(28.0), 26.0, 11.0, false, |s| {
                                    let b = s.client.ext.metronome.bpm - 5.0;
                                    s.proto.set_metronome_bpm(&mut s.client, b);
                                }))
                                .child(skinned_button("metro/bpm-1", theme, &s.assets, ButtonLook::Tool, None, Some("-1"), Some(26.0), 26.0, 11.0, false, |s| {
                                    let b = s.client.ext.metronome.bpm - 1.0;
                                    s.proto.set_metronome_bpm(&mut s.client, b);
                                }))
                                .child(
                                    text(format!("{:.1} BPM", mt.bpm))
                                        .font(theme.title_font(22.0))
                                        .color(theme.accent()),
                                )
                                .child(skinned_button("metro/bpm+1", theme, &s.assets, ButtonLook::Tool, None, Some("+1"), Some(26.0), 26.0, 11.0, false, |s| {
                                    let b = s.client.ext.metronome.bpm + 1.0;
                                    s.proto.set_metronome_bpm(&mut s.client, b);
                                }))
                                .child(skinned_button("metro/bpm+5", theme, &s.assets, ButtonLook::Tool, None, Some("+5"), Some(28.0), 26.0, 11.0, false, |s| {
                                    let b = s.client.ext.metronome.bpm + 5.0;
                                    s.proto.set_metronome_bpm(&mut s.client, b);
                                })),
                        )
                        .child(skinned_button(
                            "metro/tap",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            None,
                            Some("TAP TEMPO"),
                            Some(112.0),
                            26.0,
                            11.0,
                            false,
                            |s| {
                                if let Some(bpm) = s.client.ext.metronome.record_tap() {
                                    s.proto.set_metronome_bpm(&mut s.client, bpm);
                                }
                            },
                        )),
                ),
        )
        .child(
            col()
                .gap(4.0)
                .child(text("TIME SIGNATURE").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(ts_row),
        )
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(
                    col()
                        .gap(4.0)
                        .child(text("SOUND").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                        .child(sound_row),
                )
                .child(
                    col()
                        .gap(4.0)
                        .child(text("SUBDIVISION").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                        .child(sub_row),
                ),
        )
        .child(
            col()
                .gap(4.0)
                .child(text("BEAT ACCENT GRID (CLICK TO CYCLE H / M / L / S)").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(beat_grid),
        );

    el().key("metro/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.metronome_modal_open = false)
        .child(card)
}

// ── MIDI & Automation Modal (midi-modal.html + automationPanel.ts) ─────────────

pub fn build_midi_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let auto = &s.client.ext.automation;
    let tab_btn = |idx: usize, label: &'static str| {
        let active = s.midi_modal_tab == idx;
        skinned_button(
            &format!("midi/tab/{idx}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            26.0,
            11.0,
            false,
            move |s| s.midi_modal_tab = idx,
        )
    };

    let body = match s.midi_modal_tab {
        0 => {
            let sysex_disp = s.client.ext.setting_bool("midi.controllerDisplay.presetName", true);
            let send_pc = s.client.ext.setting_bool("midi.setlistOut.enabled", false);

            let mut list = col().w_full().gap(4.0);
            if auto.slots.is_empty() {
                list = list.child(
                    el().w_full()
                        .py(28.0)
                        .center()
                        .child(
                            text("No MIDI automation mappings yet. Right-click any knob or switch to MIDI Learn.")
                                .font(theme.ui_font(12.0, 500.0))
                                .color(theme.modal_text_muted()),
                        ),
                );
            } else {
                for slot in &auto.slots {
                    let sid1 = slot.slot_id.clone();
                    let sid2 = slot.slot_id.clone();
                    let learning = auto.midi_learn_slot_id == slot.slot_id;
                    list = list.child(
                        row()
                            .key(format!("midi/slot/{}", slot.slot_id))
                            .w_full()
                            .px(10.0)
                            .py(7.0)
                            .gap(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.modal_bg_raised())
                            .border(1.0, if learning { theme.accent() } else { theme.modal_border() })
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(text(slot.label.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.modal_text()).truncate())
                                    .child(text(slot.address.as_str()).font(theme.ui_font(9.5, 400.0)).color(theme.modal_text_muted()).truncate()),
                            )
                            .child(
                                text(if slot.midi_desc.is_empty() { "Unmapped" } else { slot.midi_desc.as_str() })
                                    .font(theme.ui_font(11.0, 600.0))
                                    .color(if slot.midi_desc.is_empty() { theme.modal_text_muted() } else { theme.accent() }),
                            )
                            .child(skinned_button(
                                &format!("midi/learn/{}", slot.slot_id),
                                theme,
                                &s.assets,
                                if learning { ButtonLook::Primary } else { ButtonLook::Edged },
                                None,
                                Some(if learning { "Listening…" } else { "Learn" }),
                                None,
                                24.0,
                                10.5,
                                false,
                                move |s| {
                                    if s.client.ext.automation.midi_learn_slot_id == sid1 {
                                        s.client.ext.automation.midi_learn_slot_id.clear();
                                        s.proto.send("cancelMidiLearn", json!({}));
                                    } else {
                                        s.client.ext.automation.midi_learn_slot_id = sid1.clone();
                                        s.proto.send("armMidiLearn", json!({ "slotId": sid1 }));
                                    }
                                },
                            ))
                            .child(skinned_button(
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
                                move |s| s.proto.send("removeAutomationSlot", json!({ "slotId": sid2 })),
                            )),
                    );
                }
            }

            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .padding(10.0)
                        .gap(18.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.modal_bg_raised())
                        .border(1.0, theme.modal_border())
                        .child(
                            row()
                                .center_y()
                                .gap(8.0)
                                .child(toggle_switch("midi/sysex", theme, sysex_disp, false, move |s| {
                                    s.proto.set_app_setting(&mut s.client, "midi.controllerDisplay.presetName", json!(!sysex_disp));
                                }))
                                .child(text("Show preset name on MIDI controller display").font(theme.ui_font(11.0, 500.0)).color(theme.modal_text())),
                        )
                        .child(
                            row()
                                .center_y()
                                .gap(8.0)
                                .child(toggle_switch("midi/pc", theme, send_pc, false, move |s| {
                                    s.proto.set_app_setting(&mut s.client, "midi.setlistOut.enabled", json!(!send_pc));
                                }))
                                .child(text("Send Program Change on setlist slot").font(theme.ui_font(11.0, 500.0)).color(theme.modal_text())),
                        )
                        .child(spacer())
                        .child(skinned_button("midi/add-slot", theme, &s.assets, ButtonLook::Primary, Some("ui-plus"), Some("Add Mapping"), None, 24.0, 10.0, s.selected_node_id.is_empty(), |s| {
                            let nid = s.selected_node_id.clone();
                            let slot_id = format!("node:{nid}:bypass");
                            s.proto.send("setAutomationSlot", json!({ "slotId": slot_id, "label": format!("{nid} Bypass"), "address": slot_id }));
                        })),
                )
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list))
        }
        1 => {
            let mut list = col().w_full().gap(4.0);
            for slot in &auto.slots {
                let sid = slot.slot_id.clone();
                let learning = auto.key_learn_slot_id == slot.slot_id;
                list = list.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(7.0)
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.modal_bg_raised())
                        .border(1.0, theme.modal_border())
                        .child(text(slot.label.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.modal_text()).grow(1.0))
                        .child(text(if slot.key_desc.is_empty() { "No key" } else { slot.key_desc.as_str() }).font(theme.ui_font(11.0, 600.0)).color(theme.accent()))
                        .child(skinned_button(
                            &format!("midi/klearn/{}", slot.slot_id),
                            theme,
                            &s.assets,
                            if learning { ButtonLook::Primary } else { ButtonLook::Edged },
                            None,
                            Some(if learning { "Press key…" } else { "Assign Key" }),
                            None,
                            24.0,
                            10.5,
                            false,
                            move |s| s.proto.send("armKeyLearn", json!({ "slotId": sid })),
                        )),
                );
            }
            if auto.slots.is_empty() {
                list = list.child(
                    el().w_full().py(28.0).center().child(
                        text("Create automation slots in Mappings to assign computer keyboard shortcuts.")
                            .font(theme.ui_font(12.0, 500.0))
                            .color(theme.modal_text_muted()),
                    ),
                );
            }
            col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list)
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
                        .gap(12.0)
                        .radius(4.0)
                        .fill(theme.input())
                        .child(text(e.midi_type.as_str()).font(theme.ui_font(11.0, 700.0)).color(theme.accent()))
                        .child(text(format!("Ch {}", e.channel)).font(theme.ui_font(11.0, 500.0)).color(theme.modal_text()))
                        .child(text(format!("Data1: {}   Data2: {}", e.data1, e.data2)).font(theme.ui_font(11.0, 500.0)).color(theme.modal_text_secondary())),
                );
            }
            if auto.midi_log.is_empty() {
                rows = rows.child(
                    el().w_full().py(28.0).center().child(
                        text("Enable MIDI logging and move a MIDI controller to inspect incoming events.")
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
                        .child(text("Enable MIDI logging").font(theme.ui_font(11.5, 600.0)).color(theme.modal_text()))
                        .child(spacer())
                        .child(skinned_button("midi/log-clr", theme, &s.assets, ButtonLook::Tool, None, Some("Clear"), None, 24.0, 11.0, false, |s| {
                            s.client.ext.automation.midi_log.clear();
                        })),
                )
                .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(rows))
        }
    };

    let card = col()
        .key("midi/card")
        .w(660.0)
        .h(460.0)
        .padding(16.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("MIDI & Automation").font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(tab_btn(0, "Mappings"))
                .child(tab_btn(1, "Keyboard"))
                .child(tab_btn(2, "MIDI Log"))
                .child(skinned_button("midi/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(26.0), 26.0, 13.0, false, |s| {
                    s.close_all_popovers();
                })),
        )
        .child(body);

    el().key("midi/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.close_all_popovers())
        .child(card)
}

// ── Docked Looper Strip (footer-bar.html #looper-strip + looper/strip.ts) ──────

pub fn build_looper_strip(s: &AppState, theme: &Theme) -> El {
    let l = &s.client.ext.looper;
    let is_rec = l.state == "recording" || l.state == "overdubbing";
    let main_label = match l.state.as_str() {
        "recording" => "PLAY",
        "playing" => "DUB",
        "overdubbing" => "PLAY",
        "stopped" => "PLAY",
        _ => "REC",
    };

    // Multi-layer waveform display canvas
    let wave_w = 240.0_f32;
    let wave_h = 30.0_f32;
    let mut sh = Shape::new().view_box(wave_w, wave_h);
    let mid = wave_h * 0.5;
    sh = sh.line([0.0, mid], [wave_w, mid], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.14));
    let layer_cols = [theme.accent(), theme.info_col(), theme.success(), theme.warning()];
    for (idx, layer) in l.layers.iter().enumerate() {
        if layer.muted || layer.peaks.is_empty() {
            continue;
        }
        let col = set_alpha(layer_cols[idx % layer_cols.len()], 0.72);
        let n = layer.peaks.len().max(1);
        for (i, &pk) in layer.peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * wave_w;
            let amp = (pk.clamp(0.0, 1.0)) * (wave_h * 0.44);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.5, LineCap::Butt, col);
        }
    }
    if l.length_sec > 0.01 {
        let px = ((l.position_sec / l.length_sec).clamp(0.0, 1.0) as f32) * wave_w;
        sh = sh.line([px, 0.0], [px, wave_h], 2.0, LineCap::Butt, if is_rec { theme.error() } else { Color::WHITE });
    }

    let status_text = if l.count_in_beats_left > 0 {
        format!("Count-in: {}", l.count_in_beats_left)
    } else {
        format!("{} · {:.1}s / {:.1}s · {} layers", l.state.to_uppercase(), l.position_sec, l.length_sec, l.layer_count)
    };

    let main_strip = row()
        .w_full()
        .h(46.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .child(skinned_button(
            "loop/rec-play-dub",
            theme,
            &s.assets,
            if is_rec { ButtonLook::Unsaved } else { ButtonLook::Primary },
            Some(if l.playing { "ui-play" } else { "ui-loop" }),
            Some(main_label),
            None,
            28.0,
            11.0,
            false,
            |s| {
                if !s.client.ext.looper.enabled {
                    s.proto.set_looper(json!({ "enabled": true }));
                }
                s.proto.looper_cmd("recPlayDub");
            },
        ))
        .child(skinned_button("loop/stop", theme, &s.assets, ButtonLook::Tool, Some("ui-stop"), None, Some(26.0), 26.0, 12.0, false, |s| s.proto.looper_cmd("stop")))
        .child(skinned_button("loop/undo", theme, &s.assets, ButtonLook::Tool, Some("ui-undo"), None, Some(26.0), 26.0, 12.0, !l.can_undo, |s| s.proto.looper_cmd("undo")))
        .child(skinned_button("loop/redo", theme, &s.assets, ButtonLook::Tool, Some("ui-redo"), None, Some(26.0), 26.0, 12.0, !l.can_redo, |s| s.proto.looper_cmd("redo")))
        .child(skinned_button("loop/clear", theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(26.0), 26.0, 12.0, l.layer_count == 0, |s| s.proto.looper_cmd("clear")))
        .child(
            row()
                .h(34.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, if is_rec { theme.error() } else { theme.border() })
                .child(canvas(sh).size(wave_w, wave_h))
                .child(text(status_text).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary())),
        )
        .child(skinned_button(
            "loop/start-mode",
            theme,
            &s.assets,
            if l.start_mode == "armed" { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(if l.start_mode == "armed" { "Armed" } else { "Press" }),
            None,
            24.0,
            10.5,
            false,
            |s| {
                let next = if s.client.ext.looper.start_mode == "armed" { "press" } else { "armed" };
                s.client.ext.looper.start_mode = next.to_string();
                s.proto.set_looper(json!({ "start": next }));
            },
        ))
        .child(skinned_button(
            "loop/len-mode",
            theme,
            &s.assets,
            if l.length_mode == "bars" { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(if l.length_mode == "bars" { "Bars" } else { "Free" }),
            None,
            24.0,
            10.5,
            false,
            |s| {
                let next = if s.client.ext.looper.length_mode == "bars" { "free" } else { "bars" };
                s.client.ext.looper.length_mode = next.to_string();
                s.proto.set_looper(json!({ "length": next, "bars": s.client.ext.looper.bars }));
            },
        ))
        .child(spacer())
        .child(
            row()
                .w(128.0)
                .h(24.0)
                .px(6.0)
                .center_y()
                .radius(5.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(
                    text_input(&s.looper_title_edit, theme.ui_font(11.0, 500.0))
                        .label("Loop title")
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.looper_title_edit),
                ),
        )
        .child(skinned_button("loop/save", theme, &s.assets, ButtonLook::Tool, Some("ui-save"), Some("Save"), None, 24.0, 10.5, l.layer_count == 0, |s| {
            let title = s.looper_title_edit.text.trim().to_string();
            s.proto.send("saveLooperProject", json!({ "title": if title.is_empty() { "Untitled Loop" } else { &title } }));
        }))
        .child(skinned_button(
            "loop/projects",
            theme,
            &s.assets,
            if s.looper_projects_open { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(&format!("Projects ({})", l.projects.len())),
            None,
            24.0,
            10.5,
            false,
            |s| {
                s.looper_projects_open = !s.looper_projects_open;
                if s.looper_projects_open {
                    s.proto.send("listLooperProjects", json!({}));
                }
            },
        ))
        .child(skinned_button(
            "loop/layers",
            theme,
            &s.assets,
            if s.looper_layers_open { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("Layers"),
            None,
            24.0,
            10.5,
            false,
            |s| s.looper_layers_open = !s.looper_layers_open,
        ))
        .child(skinned_button("loop/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.0, false, |s| {
            s.looper_strip_open = false;
        }));

    let mut container = col()
        .w_full()
        .fill(theme.bar())
        .border(1.0, theme.border());

    if l.recoverable {
        container = container.child(
            row()
                .w_full()
                .px(12.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .fill(set_alpha(theme.warning(), 0.16))
                .child(text("An unsaved looper session is available to recover.").font(theme.ui_font(11.0, 600.0)).color(theme.warning()))
                .child(spacer())
                .child(skinned_button("loop/recov", theme, &s.assets, ButtonLook::Primary, None, Some("Recover"), None, 22.0, 10.0, false, |s| {
                    s.proto.send("recoverLooperSession", json!({}));
                }))
                .child(skinned_button("loop/disc", theme, &s.assets, ButtonLook::Tool, None, Some("Discard"), None, 22.0, 10.0, false, |s| {
                    s.proto.send("discardLooperRecovery", json!({}));
                })),
        );
    }

    container = container.child(main_strip);

    if s.looper_projects_open {
        let mut pcol = col().w_full().px(12.0).py(8.0).gap(5.0).fill(theme.surface());
        pcol = pcol.child(text("SAVED LOOPER PROJECTS").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_muted()));
        if l.projects.is_empty() {
            pcol = pcol.child(text("No saved looper projects yet.").font(theme.ui_font(11.0, 500.0)).color(theme.text_muted()));
        } else {
            for pr in &l.projects {
                let pid1 = pr.id.clone();
                let pid2 = pr.id.clone();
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
                        .child(text(pr.title.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).grow(1.0).truncate())
                        .child(text(format!("{} layers · {:.1}s", pr.layer_count, pr.length_sec)).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                        .child(skinned_button(&format!("loop/pload/{}", pr.id), theme, &s.assets, ButtonLook::Primary, None, Some("Load"), None, 22.0, 10.0, false, move |s| {
                            s.proto.send("loadLooperProject", json!({ "id": pid1 }));
                            s.looper_projects_open = false;
                        }))
                        .child(skinned_button(&format!("loop/pdel/{}", pr.id), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(22.0), 22.0, 10.0, false, move |s| {
                            s.proto.send("deleteLooperProject", json!({ "id": pid2 }));
                        })),
                );
            }
        }
        container = container.child(pcol);
    }

    if s.looper_layers_open {
        let mut layers_col = col()
            .w_full()
            .px(12.0)
            .py(8.0)
            .gap(6.0)
            .fill(theme.surface());
        layers_col = layers_col.child(
            row()
                .w_full()
                .center_y()
                .child(text(format!("LOOPER LAYERS ({})", l.layers.len())).font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                .child(spacer())
                .child(skinned_button("loop/reamp-all", theme, &s.assets, ButtonLook::Edged, None, Some("Re-amp all with current rig"), None, 22.0, 10.0, l.layers.is_empty(), |s| {
                    s.proto.send("retoneLooperLayer", json!({ "layerIds": "all", "presetId": s.client.active_preset_id }));
                })),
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
            let muted = layer.muted;
            let solo = layer.solo;
            let level = layer.level;
            let mut lrow = row()
                .key(format!("loop/layer/{}", layer.id))
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(el().size(8.0, 18.0).radius(3.0).fill(layer_cols[idx % layer_cols.len()]))
                .child(text(layer.title.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.text()).w(110.0).truncate())
                .child(skinned_button(&format!("loop/reamp/{}", layer.id), theme, &s.assets, ButtonLook::Soft, None, Some(if layer.preset_name.is_empty() { "Re-amp" } else { layer.preset_name.as_str() }), None, 22.0, 10.0, false, move |s| {
                    s.proto.send("retoneLooperLayer", json!({ "layerIds": [lid1], "presetId": s.client.active_preset_id }));
                }));
            if layer.has_original {
                lrow = lrow.child(skinned_button(&format!("loop/rev/{}", layer.id), theme, &s.assets, ButtonLook::Tool, None, Some("Revert Tone"), None, 22.0, 9.5, false, move |s| {
                    s.proto.send("retoneLooperLayer", json!({ "layerIds": [lid6], "revert": true }));
                }));
            }
            lrow = lrow
                .child(spacer())
                .child(skinned_button(&format!("loop/lvl-/{}", layer.id), theme, &s.assets, ButtonLook::Tool, None, Some("−"), Some(20.0), 20.0, 10.0, false, move |s| {
                    s.proto.set_looper_layer(json!({ "layerId": lid7, "level": (level - 0.1).clamp(0.0, 1.5) }));
                }))
                .child(text(format!("{:.0}%", level * 100.0)).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary()))
                .child(skinned_button(&format!("loop/lvl+/{}", layer.id), theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(20.0), 20.0, 10.0, false, move |s| {
                    s.proto.set_looper_layer(json!({ "layerId": lid8, "level": (level + 0.1).clamp(0.0, 1.5) }));
                }))
                .child(skinned_button(&format!("loop/m/{}", layer.id), theme, &s.assets, if muted { ButtonLook::Unsaved } else { ButtonLook::Tool }, None, Some("M"), Some(24.0), 22.0, 10.0, false, move |s| {
                    s.proto.set_looper_layer(json!({ "layerId": lid2, "muted": !muted }));
                }))
                .child(skinned_button(&format!("loop/s/{}", layer.id), theme, &s.assets, if solo { ButtonLook::Active } else { ButtonLook::Tool }, None, Some("S"), Some(24.0), 22.0, 10.0, false, move |s| {
                    s.proto.set_looper_layer(json!({ "layerId": lid3, "solo": !solo }));
                }))
                .child(skinned_button(&format!("loop/wav/{}", layer.id), theme, &s.assets, ButtonLook::Tool, None, Some("WAV"), None, 22.0, 10.0, false, move |s| {
                    s.proto.send("exportLooperLayer", json!({ "layerId": lid4, "as": "wetWav" }));
                }))
                .child(skinned_button(&format!("loop/del/{}", layer.id), theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(22.0), 22.0, 10.0, false, move |s| {
                    s.proto.remove_looper_layer(&lid5);
                }));
            layers_col = layers_col.child(lrow);
        }
        if l.layers.is_empty() {
            layers_col = layers_col.child(text("No layers recorded yet. Press REC to capture your first loop.").font(theme.ui_font(11.0, 500.0)).color(theme.text_muted()));
        }
        container = container.child(layers_col);
    }

    container
}

/// Right-click MIDI Learn context menu (`midiLearnMenu.ts`).
pub fn build_midi_learn_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some((slot_id, label, x, y)) = s.midi_learn_menu.clone() else {
        return el();
    };
    let sid1 = slot_id.clone();
    let sid2 = slot_id.clone();
    let sid3 = slot_id.clone();
    let lbl1 = label.clone();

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
            .child(
                text(text_str)
                    .font(theme.ui_font(11.5, 500.0))
                    .color(if danger { theme.error() } else { theme.modal_text() }),
            )
    };

    let card = col()
        .key("midi-learn-menu/card")
        .w(218.0)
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
        .child(item("mlm/learn", "MIDI Learn…", false, Box::new(move |s| {
            s.proto.send("setAutomationSlot", json!({ "slotId": sid1, "label": lbl1, "address": sid1 }));
            s.client.ext.automation.midi_learn_slot_id = sid1.clone();
            s.proto.send("armMidiLearn", json!({ "slotId": sid1 }));
            s.client.toast = Some("MIDI Learn armed — move a MIDI controller".to_string());
        })))
        .child(item("mlm/open", "Open MIDI Mappings…", false, Box::new(|s| {
            s.midi_modal_open = true;
            s.midi_modal_tab = 0;
        })))
        .child(item("mlm/clear", "Clear MIDI mapping", true, Box::new(move |s| {
            s.proto.send("removeAutomationSlot", json!({ "slotId": sid2 }));
            let _ = &sid3;
        })));

    let mx = x.clamp(8.0, (s.viewport[0] - 230.0).max(8.0));
    let my = y.clamp(8.0, (s.viewport[1] - 130.0).max(8.0));

    el().key("midi-learn-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.midi_learn_menu = None)
        .child(card.absolute(mx, my))
}

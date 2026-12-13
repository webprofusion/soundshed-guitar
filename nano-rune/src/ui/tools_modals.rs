#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model_ext::{
    INTONATION_MAX_FRET, IntonationQuality, format_intonation_cents, fret_reading,
    intonation_advice, string_advice,
};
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

fn quality_color(q: IntonationQuality, theme: &Theme) -> Color {
    match q {
        IntonationQuality::Excellent => theme.success(),
        IntonationQuality::Good => argb(0xFF4AC8CF),
        IntonationQuality::Fair => theme.warning(),
        IntonationQuality::Poor => theme.error(),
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
    let in_tune = t.detected && active_cents.abs() <= 3.0;
    let close = t.detected && active_cents.abs() <= 10.0;

    let indicator_col = if !t.detected {
        theme.modal_text_muted()
    } else if in_tune {
        theme.success()
    } else if close {
        theme.warning()
    } else {
        theme.error()
    };

    // Main center + adjacent labels: switch to fret-mode (`fret-1 | fret | fret+1`) when open string is set!
    let (prev_label, main_label, octave_label, next_label) = if let Some(fr) = &fret_readout {
        let prev = if fr.fret > 0 { format!("{}", fr.fret - 1) } else { String::new() };
        let next = if fr.fret < INTONATION_MAX_FRET { format!("{}", fr.fret + 1) } else { String::new() };
        let main = if fr.fret == 0 { "Open".to_string() } else { format!("{}", fr.fret) };
        (prev, main, "FRET".to_string(), next)
    } else {
        let primary_note = t.note_name.split('/').next().unwrap_or(t.note_name.as_str()).trim();
        let note_idx = NOTE_NAMES.iter().position(|&n| n.eq_ignore_ascii_case(primary_note));
        let prev_note = note_idx.map(|i| NOTE_NAMES[(i + 11) % 12]).unwrap_or("").to_string();
        let next_note = note_idx.map(|i| NOTE_NAMES[(i + 1) % 12]).unwrap_or("").to_string();
        let main = if t.detected { t.note_name.clone() } else { "--".to_string() };
        let oct = if t.detected { format!("{}", t.octave) } else { String::new() };
        (prev_note, main, oct, next_note)
    };

    // Pitch track canvas (-50..+50 cents)
    let track_w = 450.0_f32;
    let track_h = 46.0_f32;
    let mut sh = Shape::new().view_box(track_w, track_h);
    let mid_x = track_w * 0.5;
    let mid_y = track_h * 0.5;
    sh = sh.line([16.0, mid_y], [track_w - 16.0, mid_y], 3.0, LineCap::Round, set_alpha(theme.modal_text(), 0.14));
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
    if t.detected {
        let norm = ((cents + 50.0) / 100.0) as f32;
        let nx = 16.0 + norm * (track_w - 32.0);
        sh = sh.line([mid_x, mid_y], [nx, mid_y], 4.0, LineCap::Round, set_alpha(indicator_col, 0.5));
        sh = fill_circle(sh, [nx, mid_y], 9.0, indicator_col);
        sh = fill_circle(sh, [nx, mid_y], 4.0, Color::WHITE);
    }

    let readout = if !t.detected {
        "Play a string…".to_string()
    } else if fret_readout.is_some() {
        format_intonation_cents(active_cents)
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
            |s| {
                s.client.ext.tuner.intonation_mode = !s.client.ext.tuner.intonation_mode;
                s.client.ext.tuner.intonation.reference_hz = s.client.ext.tuner.reference_hz;
            },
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
                s.client.ext.tuner.intonation.reset_readings();
                s.client.ext.tuner_cent_history.clear();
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
                    text(prev_label)
                        .font(theme.ui_font(18.0, 600.0))
                        .color(set_alpha(theme.modal_text_muted(), 0.55)),
                )
                .child(
                    row()
                        .items_end()
                        .gap(4.0)
                        .child(
                            text(main_label)
                                .font(theme.title_font(44.0))
                                .color(if in_tune { theme.success() } else { theme.modal_text() }),
                        )
                        .child(if !octave_label.is_empty() {
                            text(octave_label)
                                .font(theme.ui_font(if fret_readout.is_some() { 11.0 } else { 16.0 }, 700.0))
                                .color(theme.modal_text_secondary())
                                .pb(8.0)
                        } else {
                            el()
                        }),
                )
                .child(
                    text(next_label)
                        .font(theme.ui_font(18.0, 600.0))
                        .color(set_alpha(theme.modal_text_muted(), 0.55)),
                ),
        );

    let mut body = col()
        .key("tuner/card")
        .w(520.0)
        .max_h((s.viewport[1] - 48.0).max(380.0))
        .padding(16.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(note_stage);

    // 1:1 WebView Guided Intonation Check panel (`tunerIntonationView.ts`)
    if t.intonation_mode {
        let it = &t.intonation;
        let cur_str = it.current_string();
        let candidate = it.candidate();
        let in_fret_phase = cur_str.is_some();

        let hint_msg = if !in_fret_phase {
            if let Some((cname, _, ccents)) = &candidate {
                format!(
                    "Heard {} ({}). Set it as the open string, or retune and play it again.",
                    cname,
                    format_intonation_cents(*ccents)
                )
            } else {
                "Tune an open string, pick it gently and let it ring, then set it as the reference.".to_string()
            }
        } else {
            let sname = cur_str.map(|st| st.name.as_str()).unwrap_or("");
            if it.off_string {
                format!(
                    "That note isn't on the {sname} string (below it, or past fret {INTONATION_MAX_FRET}). Play this string, or start a new one."
                )
            } else {
                format!(
                    "Play the {sname} string at any fret, picking gently and letting it ring; the 12th is the usual check. The fret is found from the pitch."
                )
            }
        };

        let mut int_panel = col()
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(text(hint_msg).font(theme.ui_font(11.0, 400.0)).color(theme.modal_text_secondary()));

        // Phase action row ("Set <Note> as open string" OR "New string" + "Clear results")
        let mut action_row = row().w_full().center_y().gap(6.0);
        if !in_fret_phase {
            let set_lbl = candidate
                .as_ref()
                .map(|(n, _, _)| format!("Set {n} as open string"))
                .unwrap_or_else(|| "Set open string".to_string());
            action_row = action_row.child(skinned_button(
                "tuner/int-open",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(&set_lbl),
                None,
                26.0,
                11.0,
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
                Some("New string"),
                None,
                26.0,
                11.0,
                false,
                |s| {
                    s.client.ext.tuner.intonation.new_string();
                },
            ));
        }
        action_row = action_row.child(spacer());
        if !it.strings.is_empty() {
            action_row = action_row.child(skinned_button(
                "tuner/int-clear",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some("Clear results"),
                None,
                24.0,
                10.5,
                false,
                |s| {
                    s.client.ext.tuner.intonation.clear();
                },
            ));
        }
        int_panel = int_panel.child(action_row);

        // Live steady measurement banner in "fret" phase
        if in_fret_phase {
            if let Some(m) = &it.measurement {
                let qcol = quality_color(m.quality, theme);
                let fret_lbl = if m.fret == 0 {
                    "Open".to_string()
                } else {
                    format!("Fret {}", m.fret)
                };
                let adv = intonation_advice(m.fret, m.cents);
                let mut mcard = col()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(4.0)
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, set_alpha(qcol, 0.55))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(10.0)
                            .child(text(fret_lbl).font(theme.ui_font(12.5, 700.0)).color(theme.modal_text()))
                            .child(text(format_intonation_cents(m.cents)).font(theme.ui_font(12.5, 700.0)).color(qcol))
                            .child(spacer())
                            .child(
                                el().px(7.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .fill(set_alpha(qcol, 0.18))
                                    .child(text(m.quality.label()).font(theme.ui_font(10.0, 700.0)).color(qcol)),
                            ),
                    );
                if !adv.is_empty() {
                    mcard = mcard.child(text(adv).font(theme.ui_font(10.5, 500.0)).color(theme.modal_text_secondary()));
                }
                int_panel = int_panel.child(mcard);
            } else {
                int_panel = int_panel.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(7.0)
                        .gap(10.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(text("Fret –").font(theme.ui_font(12.0, 700.0)).color(theme.modal_text_muted()))
                        .child(spacer())
                        .child(text("Waiting for a steady note").font(theme.ui_font(10.5, 500.0)).color(theme.modal_text_muted())),
                );
            }
        }

        // Per-string checked frets summary + saddle & nut diagnosis
        if !it.strings.is_empty() {
            let mut str_list = col().w_full().max_h(160.0).gap(6.0).scroll(ScrollSpec::default());
            for (s_idx, st) in it.strings.iter().enumerate() {
                let is_cur = it.current_index == Some(s_idx);
                let mut fret_chips = row().gap(5.0).center_y();
                if st.frets.is_empty() {
                    fret_chips = fret_chips.child(
                        text("No frets checked yet")
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                    );
                } else {
                    for fr in &st.frets {
                        let qcol = quality_color(fr.quality, theme);
                        fret_chips = fret_chips.child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(set_alpha(qcol, 0.16))
                                .border(1.0, set_alpha(qcol, 0.45))
                                .child(
                                    text(format!("{} {}", fr.fret, format_intonation_cents(fr.cents)))
                                        .font(theme.ui_font(10.0, 700.0))
                                        .color(qcol),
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
                    .radius(6.0)
                    .fill(if is_cur { theme.accent_tint() } else { theme.input() })
                    .border(1.0, if is_cur { set_alpha(theme.accent(), 0.5) } else { theme.modal_border() })
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(
                                text(st.name.as_str())
                                    .font(theme.ui_font(11.5, 700.0))
                                    .color(if is_cur { theme.accent() } else { theme.modal_text() })
                                    .w(30.0),
                            )
                            .child(fret_chips),
                    );
                if !diag.is_empty() {
                    srow = srow.child(
                        text(diag.join(" "))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.modal_text_secondary()),
                    );
                }
                str_list = str_list.child(srow);
            }
            int_panel = int_panel.child(str_list);
        }

        body = body.child(int_panel);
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
                        s.client.ext.tuner.intonation.reference_hz = rf;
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
                        s.client.ext.tuner.intonation.reference_hz = rf;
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
            s.client.ext.tuner.intonation.reset_readings();
            s.client.ext.tuner_cent_history.clear();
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

fn find_or_create_slot_for_target(
    s: &mut AppState,
    address: &str,
    node_selector: &str,
    preset_id: &str,
    label: &str,
) -> String {
    if let Some(existing) = s.client.ext.automation.slots.iter().find(|sl| {
        sl.address == address
            && sl.node_selector == node_selector
            && sl.preset_id == preset_id
    }) {
        return existing.slot_id.clone();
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
    slot_id
}

fn midi_mode_label(mode: i32) -> &'static str {
    match mode {
        1 => "Rel",
        2 => "Toggle",
        3 => "Pickup",
        _ => "Abs",
    }
}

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
            let pc_ch = (s.client.ext.setting_f64("midi.setlistOut.channel", 1.0).round() as i64).clamp(1, 16);
            let send_bank = s.client.ext.setting_bool("midi.setlistOut.bankSelect", true);

            let mut list = col().w_full().gap(4.0);
            if auto.slots.is_empty() {
                list = list.child(
                    el().w_full()
                        .py(28.0)
                        .center()
                        .child(
                            text("No MIDI automation mappings yet. Click '+ Add Mapping' or right-click any knob to MIDI Learn.")
                                .font(theme.ui_font(12.0, 500.0))
                                .color(theme.modal_text_muted()),
                        ),
                );
            } else {
                for slot in &auto.slots {
                    let sid1 = slot.slot_id.clone();
                    let sid2 = slot.slot_id.clone();
                    let sid_mode = slot.slot_id.clone();
                    let sid_test = slot.slot_id.clone();
                    let lbl_mode = slot.label.clone();
                    let addr_mode = slot.address.clone();
                    let sel_mode = slot.node_selector.clone();
                    let pid_mode = slot.preset_id.clone();
                    let cur_mode = slot.midi_mode;
                    let ev_type = slot.midi_event_type;
                    let ev_ch = slot.midi_channel;
                    let ev_cc = slot.midi_controller;
                    let has_midi = !slot.midi_desc.is_empty();
                    let next_test_val = if slot.value > 0.5 { 0.0 } else { 1.0 };
                    let learning = auto.midi_learn_slot_id == slot.slot_id;
                    let scope_badge = if slot.preset_id.is_empty() { "Global" } else { "Preset" };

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
                                        .child(text(slot.label.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.modal_text()).truncate())
                                        .child(
                                            el().px(4.0)
                                                .py(1.0)
                                                .radius(3.0)
                                                .fill(set_alpha(theme.modal_text(), 0.08))
                                                .child(text(scope_badge).font(theme.ui_font(8.5, 700.0)).color(theme.modal_text_muted())),
                                        ),
                                )
                                .child(text(slot.address.as_str()).font(theme.ui_font(9.5, 400.0)).color(theme.modal_text_muted()).truncate()),
                        )
                        .child(
                            text(if slot.midi_desc.is_empty() { "Unmapped" } else { slot.midi_desc.as_str() })
                                .font(theme.ui_font(10.5, 600.0))
                                .color(if slot.midi_desc.is_empty() { theme.modal_text_muted() } else { theme.accent() }),
                        );

                    if has_midi {
                        srow = srow.child(skinned_button(
                            &format!("midi/mode/{}", slot.slot_id),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(midi_mode_label(cur_mode)),
                            None,
                            22.0,
                            9.5,
                            false,
                            move |s| {
                                let next_m = (cur_mode + 1) % 4;
                                let mut payload = json!({
                                    "slotId": sid_mode,
                                    "label": lbl_mode,
                                    "address": addr_mode,
                                    "midiMap": {
                                        "eventType": ev_type,
                                        "channel": ev_ch,
                                        "controller": ev_cc,
                                        "mode": next_m,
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
                        ));
                    }

                    srow = srow
                        .child(skinned_button(
                            &format!("midi/test/{}", slot.slot_id),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("Test"),
                            None,
                            22.0,
                            9.5,
                            false,
                            move |s| {
                                s.proto.send("setAutomationValue", json!({ "slotId": sid_test, "value": next_test_val }));
                            },
                        ))
                        .child(skinned_button(
                            &format!("midi/learn/{}", slot.slot_id),
                            theme,
                            &s.assets,
                            if learning { ButtonLook::Primary } else { ButtonLook::Edged },
                            None,
                            Some(if learning { "Listening…" } else { "Learn" }),
                            None,
                            24.0,
                            10.0,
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
                        ));
                    list = list.child(srow);
                }
            }

            let mut settings_bar = col()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(
                    row()
                        .w_full()
                        .gap(14.0)
                        .center_y()
                        .child(
                            row()
                                .center_y()
                                .gap(6.0)
                                .child(toggle_switch("midi/sysex", theme, sysex_disp, false, move |s| {
                                    s.proto.set_app_setting(&mut s.client, "midi.controllerDisplay.presetName", json!(!sysex_disp));
                                }))
                                .child(text("Controller preset display").font(theme.ui_font(10.5, 500.0)).color(theme.modal_text())),
                        )
                        .child(
                            row()
                                .center_y()
                                .gap(6.0)
                                .child(toggle_switch("midi/pc", theme, send_pc, false, move |s| {
                                    s.proto.set_app_setting(&mut s.client, "midi.setlistOut.enabled", json!(!send_pc));
                                }))
                                .child(text("Send PC on setlist").font(theme.ui_font(10.5, 500.0)).color(theme.modal_text())),
                        )
                        .child(spacer())
                        .child(skinned_button(
                            "midi/add-slot",
                            theme,
                            &s.assets,
                            if s.midi_add_target_open { ButtonLook::Active } else { ButtonLook::Primary },
                            Some("ui-plus"),
                            Some(if s.midi_add_target_open { "Close Picker" } else { "Add Mapping" }),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.midi_add_target_open = !s.midi_add_target_open;
                                if s.midi_add_target_open {
                                    s.midi_add_target_search = rune::TextEdit::new("");
                                    if s.client.ext.automation.registry.is_empty() {
                                        s.proto.send("getAutomation", json!({}));
                                    }
                                }
                            },
                        )),
                );

            if send_pc {
                settings_bar = settings_bar.child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(10.0)
                        .child(text("MIDI OUT CH").font(theme.ui_font(9.5, 700.0).tracking(0.6)).color(theme.modal_text_muted()))
                        .child(skinned_button("midi/ch-dec", theme, &s.assets, ButtonLook::Tool, None, Some("−"), Some(22.0), 22.0, 10.0, pc_ch <= 1, move |s| {
                            s.proto.set_app_setting(&mut s.client, "midi.setlistOut.channel", json!((pc_ch - 1).max(1)));
                        }))
                        .child(text(format!("Ch {pc_ch}")).font(theme.ui_font(10.5, 700.0)).color(theme.modal_text()))
                        .child(skinned_button("midi/ch-inc", theme, &s.assets, ButtonLook::Tool, None, Some("+"), Some(22.0), 22.0, 10.0, pc_ch >= 16, move |s| {
                            s.proto.set_app_setting(&mut s.client, "midi.setlistOut.channel", json!((pc_ch + 1).min(16)));
                        }))
                        .child(
                            row()
                                .center_y()
                                .gap(6.0)
                                .pl(12.0)
                                .child(toggle_switch("midi/bank-sel", theme, send_bank, false, move |s| {
                                    s.proto.set_app_setting(&mut s.client, "midi.setlistOut.bankSelect", json!(!send_bank));
                                }))
                                .child(text("Send Bank Select (CC0/CC32)").font(theme.ui_font(10.5, 500.0)).color(theme.modal_text_secondary())),
                        ),
                );
            }

            let mut out_col = col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(settings_bar);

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
                        ("GLOBAL", "Input Trim", "global.inputTrim"),
                        ("GLOBAL", "Output Trim", "global.outputTrim"),
                        ("GLOBAL", "Tuner Toggle", "global.tuner"),
                        ("PRESET", "Previous Preset", "preset.previous"),
                        ("PRESET", "Next Preset", "preset.next"),
                        ("SCENE", "Select Scene 1", "scene.select1"),
                        ("SCENE", "Select Scene 2", "scene.select2"),
                        ("SCENE", "Select Scene 3", "scene.select3"),
                        ("SCENE", "Select Scene 4", "scene.select4"),
                        ("SETLIST", "Setlist Pad 1", "setlist.preset1"),
                        ("SETLIST", "Setlist Pad 2", "setlist.preset2"),
                        ("SETLIST", "Setlist Pad 3", "setlist.preset3"),
                        ("SETLIST", "Setlist Pad 4", "setlist.preset4"),
                        ("SETLIST", "Setlist Bank Up", "setlist.bankUp"),
                        ("SETLIST", "Setlist Bank Down", "setlist.bankDown"),
                        ("LOOPER", "Looper Rec / Play / Dub", "looper.recPlayDub"),
                        ("LOOPER", "Looper Stop", "looper.stop"),
                        ("LOOPER", "Looper Undo", "looper.undo"),
                        ("LOOPER", "Looper Clear", "looper.clear"),
                    ] {
                        targets.push((grp.to_string(), lbl.to_string(), addr.to_string(), String::new()));
                    }
                }
                if let Some(preset) = &s.client.active_preset {
                    for n in &preset.graph.nodes {
                        if n.id == crate::model::INPUT_NODE_ID {
                            targets.push(("CHAIN".into(), "Input Gain".into(), "node.input.gainDb".into(), String::new()));
                            continue;
                        }
                        if n.id == crate::model::OUTPUT_NODE_ID {
                            targets.push(("CHAIN".into(), "Output Gain".into(), "node.output.gainDb".into(), String::new()));
                            continue;
                        }
                        let disp = s.client.node_display_name(n);
                        let sel = format!("id:{}", n.id);
                        targets.push((
                            "EFFECT".into(),
                            format!("{disp} · Bypass / Enabled"),
                            format!("node.{}.enabled", n.node_type),
                            sel.clone(),
                        ));
                        if let Some(et) = s.client.find_effect_type(&n.node_type) {
                            for p in &et.parameters {
                                targets.push((
                                    "PARAM".into(),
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
                    let pid_c = if is_preset_scope { active_pid.clone() } else { String::new() };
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
                                let sid = find_or_create_slot_for_target(s, &addr_c, &sel_c, &pid_c, &lbl_c);
                                s.client.ext.automation.midi_learn_slot_id = sid.clone();
                                s.proto.send("armMidiLearn", json!({ "slotId": sid }));
                                s.midi_add_target_open = false;
                                s.client.toast = Some(format!("Added '{lbl_c}' — move a MIDI controller to learn"));
                            })
                            .child(
                                el().px(5.0)
                                    .py(1.0)
                                    .radius(3.0)
                                    .fill(set_alpha(theme.accent(), 0.16))
                                    .child(text(grp).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
                            )
                            .child(text(lbl).font(theme.ui_font(11.0, 600.0)).color(theme.modal_text()).grow(1.0).truncate())
                            .child(text(addr).font(theme.ui_font(9.5, 400.0)).color(theme.modal_text_muted()).truncate()),
                    );
                }
                if shown == 0 {
                    pick_list = pick_list.child(
                        text("No matching automation targets.").font(theme.ui_font(11.0, 500.0)).color(theme.modal_text_muted()).py(12.0),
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
                                                .label("Search targets")
                                                .placeholder("Search global, looper, setlist, or chain params…", theme.modal_text_muted())
                                                .color(theme.modal_text())
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .on_edit(|s: &mut AppState| &mut s.midi_add_target_search),
                                        ),
                                )
                                .child(skinned_button("midi/sc-glob", theme, &s.assets, if !is_preset_scope { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Global"), None, 24.0, 10.0, false, |s| {
                                    s.midi_add_target_scope = "global".to_string();
                                }))
                                .child(skinned_button("midi/sc-pre", theme, &s.assets, if is_preset_scope { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Per-Preset"), None, 24.0, 10.0, active_pid.is_empty(), |s| {
                                    s.midi_add_target_scope = "preset".to_string();
                                })),
                        )
                        .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(pick_list)),
                );
            }

            out_col.child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(list))
        }
        1 => {
            let mut list = col().w_full().gap(4.0);
            for slot in &auto.slots {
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
                    .child(text(slot.label.as_str()).font(theme.ui_font(11.5, 600.0)).color(theme.modal_text()).grow(1.0))
                    .child(text(if has_key { slot.key_desc.as_str() } else { "No key" }).font(theme.ui_font(11.0, 600.0)).color(if has_key { theme.accent() } else { theme.modal_text_muted() }))
                    .child(skinned_button(
                        &format!("midi/klearn/{}", slot.slot_id),
                        theme,
                        &s.assets,
                        if learning { ButtonLook::Primary } else { ButtonLook::Edged },
                        None,
                        Some(if learning { "Press key… (Cancel)" } else { "Assign Key" }),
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
                    s.proto.send("getLooperProjects", json!({}));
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
                    s.proto.send("dismissLooperRecovery", json!({}));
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
                            s.proto.send("loadLooperProject", json!({ "projectId": pid1 }));
                            s.looper_projects_open = false;
                        }))
                        .child(skinned_button(&format!("loop/pdel/{}", pr.id), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(22.0), 22.0, 10.0, false, move |s| {
                            s.proto.send("deleteLooperProject", json!({ "projectId": pid2 }));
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
    let addr2 = address.clone();
    let sel2 = node_selector.clone();
    let existing_slot_id = s
        .client
        .ext
        .automation
        .slots
        .iter()
        .find(|sl| sl.address == address && sl.node_selector == node_selector)
        .map(|sl| sl.slot_id.clone());
    let has_existing = existing_slot_id.is_some();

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

    let mut card = col()
        .key("midi-learn-menu/card")
        .w(232.0)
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
        .child(item("mlm/learn", "MIDI Learn (Global)…", false, Box::new(move |s| {
            let sid = find_or_create_slot_for_target(s, &addr1, &sel1, "", &lbl1);
            s.client.ext.automation.midi_learn_slot_id = sid.clone();
            s.proto.send("armMidiLearn", json!({ "slotId": sid }));
            s.client.toast = Some("MIDI Learn armed — move a MIDI controller".to_string());
        })))
        .child(item("mlm/open", "Open MIDI Mappings…", false, Box::new(|s| {
            s.midi_modal_open = true;
            s.midi_modal_tab = 0;
        })));
    if has_existing {
        let ex_id = existing_slot_id.unwrap_or_default();
        card = card.child(item("mlm/clear", "Clear MIDI mapping", true, Box::new(move |s| {
            let _ = (&addr2, &sel2);
            s.proto.send("removeAutomationSlot", json!({ "slotId": ex_id }));
        })));
    }

    let mx = x.clamp(8.0, (s.viewport[0] - 230.0).max(8.0));
    let my = y.clamp(8.0, (s.viewport[1] - 130.0).max(8.0));

    el().key("midi-learn-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.midi_learn_menu = None)
        .child(card.absolute(mx, my))
}

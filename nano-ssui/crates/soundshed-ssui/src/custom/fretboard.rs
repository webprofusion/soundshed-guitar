//! Custom rendering islands for Jam tools:
//! - Interactive 6/7/8-string 24-fret Scale Guide fretboard with capo, live pitch highlight & audition
//! - Mini chord box diagram
//! - 12-spoke chromatic live chord wheel
//! - Practice Tool waveform scrubber with A/B loop overlay

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::custom::widgets::fill_circle;
use crate::model_ext::ScaleGuideDot as ScaleDot;
use crate::theme::{Theme, argb, set_alpha};
use rune::{Color, Cursor, Drag, El, LineCap, Phase, Shape, Tx, canvas, col, el, text};
use serde_json::json;

const CHROMATIC: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

pub fn compute_local_scale_dots(key: &str, scale: &str, mode: &str, chord: &str) -> Vec<ScaleDot> {
    let root_pc = CHROMATIC
        .iter()
        .position(|&n| n.eq_ignore_ascii_case(key))
        .unwrap_or(9) as i32;
    let intervals: &[i32] = if mode == "chord" {
        match chord {
            "minor" | "m" => &[0, 3, 7],
            "7" | "dom7" => &[0, 4, 7, 10],
            "maj7" => &[0, 4, 7, 11],
            "m7" => &[0, 3, 7, 10],
            "sus2" => &[0, 2, 7],
            "sus4" => &[0, 5, 7],
            "dim" => &[0, 3, 6],
            "aug" => &[0, 4, 8],
            "5" | "power" => &[0, 7],
            _ => &[0, 4, 7],
        }
    } else {
        match scale {
            "major" | "ionian" => &[0, 2, 4, 5, 7, 9, 11],
            "minor" | "aeolian" | "natural_minor" => &[0, 2, 3, 5, 7, 8, 10],
            "pentatonic_major" => &[0, 2, 4, 7, 9],
            "blues" => &[0, 3, 5, 6, 7, 10],
            "dorian" => &[0, 2, 3, 5, 7, 9, 10],
            "phrygian" => &[0, 1, 3, 5, 7, 8, 10],
            "lydian" => &[0, 2, 4, 6, 7, 9, 11],
            "mixolydian" => &[0, 2, 4, 5, 7, 9, 10],
            "harmonic_minor" => &[0, 2, 3, 5, 7, 8, 11],
            _ => &[0, 3, 5, 7, 10],
        }
    };
    let open_midi = [40, 45, 50, 55, 59, 64]; // E2 A2 D3 G3 B3 E4
    let mut out = Vec::new();
    for (string, &base) in open_midi.iter().enumerate() {
        for fret in 0..=24 {
            let midi = base + fret;
            let iv = (midi - root_pc).rem_euclid(12);
            if let Some(deg_idx) = intervals.iter().position(|&x| x == iv) {
                let pc = midi.rem_euclid(12) as usize;
                let iv_name = match iv {
                    0 => "R",
                    1 => "b2",
                    2 => "2",
                    3 => "b3",
                    4 => "3",
                    5 => "4",
                    6 => "b5",
                    7 => "5",
                    8 => "b6",
                    9 => "6",
                    10 => "b7",
                    _ => "7",
                };
                out.push(ScaleDot {
                    string: string as i32,
                    fret,
                    midi,
                    note: CHROMATIC[pc].to_string(),
                    interval: iv_name.to_string(),
                    degree: format!("{}", deg_idx + 1),
                    is_root: iv == 0,
                    is_chord_tone: matches!(iv, 0 | 3 | 4 | 7 | 10 | 11),
                    in_position: true,
                    order: deg_idx as i32 + 1,
                    finger: 0,
                });
            }
        }
    }
    out
}

pub fn build_fretboard(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let dots = if !sg.dots.is_empty() {
        sg.dots.clone()
    } else {
        compute_local_scale_dots(&sg.key, &sg.scale, &sg.mode, &sg.chord)
    };

    let lh = sg.left_handed;
    let num_strings = sg.string_labels.len().clamp(4, 8);
    let neck_w = s.dynamic_widths.get("sg_neck").copied().unwrap_or(920.0).max(520.0);
    let neck_h = 224.0_f32;
    let pad_l = 40.0_f32;
    let pad_r = 16.0_f32;
    let pad_y = 24.0_f32;
    let pad_bottom = 40.0_f32;
    let frets = sg.neck_frets.clamp(12, 30) as usize;
    let fret_w = (neck_w - pad_l - pad_r) / frets as f32;
    let str_gap = (neck_h - pad_y - pad_bottom) / (num_strings - 1).max(1) as f32;
    let strings_bottom = pad_y + (num_strings - 1) as f32 * str_gap;
    let strings_mid = pad_y + ((num_strings - 1) as f32 * 0.5) * str_gap;
    let fx = |v: f32| if lh { neck_w - v } else { v };
    let heard = &s.client.ext.tuner;

    let mut sh = Shape::new().view_box(neck_w, neck_h);
    let nut_x = fx(pad_l);
    sh = sh.line(
        [nut_x, pad_y - 4.0],
        [nut_x, strings_bottom + 4.0],
        5.0,
        LineCap::Butt,
        set_alpha(theme.text(), 0.72),
    );
    for f in 1..=frets {
        let raw_x = pad_l + f as f32 * fret_w;
        let x = fx(raw_x);
        let mid_x = fx(raw_x - fret_w * 0.5);
        sh = sh.line([x, pad_y], [x, strings_bottom], 1.2, LineCap::Butt, set_alpha(theme.text(), 0.24));
        if matches!(f % 12, 3 | 5 | 7 | 9) && f != 12 && f != 24 {
            sh = fill_circle(sh, [mid_x, strings_mid], 4.8, set_alpha(theme.text(), 0.14));
        } else if f % 12 == 0 {
            sh = fill_circle(sh, [mid_x, pad_y + str_gap * 1.5], 4.6, set_alpha(theme.text(), 0.18));
            sh = fill_circle(sh, [mid_x, strings_bottom - str_gap * 1.5], 4.6, set_alpha(theme.text(), 0.18));
        }
    }
    if sg.capo > 0 && (sg.capo as usize) <= frets {
        let cx = fx(pad_l + (sg.capo as f32 - 0.5) * fret_w);
        sh = sh.line(
            [cx, pad_y - 8.0],
            [cx, strings_bottom + 8.0],
            7.0,
            LineCap::Round,
            set_alpha(theme.accent(), 0.75),
        );
    }
    for vis_row in 0..num_strings {
        let y = pad_y + vis_row as f32 * str_gap;
        let thick = 1.0 + vis_row as f32 * 0.4;
        sh = sh.line(
            [fx(pad_l), y],
            [fx(neck_w - pad_r), y],
            thick,
            LineCap::Butt,
            set_alpha(theme.text_secondary(), 0.55),
        );
    }

    let mut fretboard = el()
        .role("region")
        .label(format!("Interactive guitar fretboard ({} {})", sg.key, sg.scale))
        .w_full()
        .h(neck_h)
        .radius(10.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .on_layout(|s: &mut AppState, r| {
            let mw = r[2].max(520.0);
            if (s.dynamic_widths.get("sg_neck").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("sg_neck".to_string(), mw);
            }
        })
        .child(canvas(sh).w_full().h(neck_h));

    for (st, lbl) in sg.string_labels.iter().take(num_strings).enumerate() {
        let vis_row = (num_strings - 1).saturating_sub(st);
        let y = pad_y + vis_row as f32 * str_gap - 8.0;
        let lx = if lh { neck_w - 20.0 } else { 8.0 };
        fretboard = fretboard.child(
            text(lbl.as_str())
                .font(theme.ui_font(10.0, 700.0))
                .color(theme.text_muted())
                .absolute(lx, y),
        );
    }

    for f in [0usize, 3, 5, 7, 9, 12, 15, 17, 19, 21, 24]
        .into_iter()
        .filter(|f| *f <= frets)
    {
        let raw_x = if f == 0 { pad_l - 14.0 } else { pad_l + (f as f32 - 0.5) * fret_w };
        let x = fx(raw_x) - 5.0;
        fretboard = fretboard.child(
            text(format!("{f}"))
                .font(theme.ui_font(9.0, 600.0))
                .color(theme.text_muted())
                .absolute(x, strings_bottom + 16.0),
        );
    }

    let dot_d = (fret_w * 0.62).clamp(16.0, 22.0);
    let heard_note_pc = if sg.listen_enabled && heard.detected {
        CHROMATIC.iter().position(|&n| n.eq_ignore_ascii_case(&heard.note_name))
    } else {
        None
    };
    for d in &dots {
        if d.fret < 0 || d.fret as usize > frets || d.string < 0 || d.string as usize >= num_strings {
            continue;
        }
        let raw_x = if d.fret == 0 {
            pad_l - 13.0
        } else {
            pad_l + (d.fret as f32 - 0.5) * fret_w
        };
        let x = fx(raw_x);
        let vis_row = (num_strings - 1).saturating_sub(d.string as usize);
        let y = pad_y + vis_row as f32 * str_gap;
        let is_heard_live = heard_note_pc.is_some_and(|hpc| (d.midi.rem_euclid(12) as usize) == hpc);
        let is_playing_note = sg.note_sounding(d.string, d.fret);
        let dim = sg.position > 0 && !d.in_position && !is_playing_note && !is_heard_live;
        let fill = if dim {
            set_alpha(theme.text_muted(), 0.3)
        } else if is_playing_note {
            Color::WHITE
        } else if is_heard_live {
            theme.success()
        } else if d.is_root {
            theme.accent()
        } else if d.is_chord_tone {
            theme.warning()
        } else {
            argb(0xFFEDEEF2)
        };
        let order_s = if d.order > 0 { format!("{}", d.order) } else { d.degree.clone() };
        let finger_s = if d.finger > 0 { format!("{}", d.finger) } else { d.note.clone() };
        let label = match sg.dots_mode.as_str() {
            "intervals" if !d.interval.is_empty() => d.interval.as_str(),
            "degrees" if !d.degree.is_empty() => d.degree.as_str(),
            "order" => order_s.as_str(),
            "fingers" => finger_s.as_str(),
            _ => d.note.as_str(),
        };
        let midi = d.midi;
        let vol = sg.play_volume;
        fretboard = fretboard.child(
            el().key(format!("sg/dot/{}/{}", d.string, d.fret))
                .role("button")
                .label(format!("Play {} string {} fret {}", d.note, d.string + 1, d.fret))
                .absolute(x - dot_d * 0.5, y - dot_d * 0.5)
                .size(dot_d, dot_d)
                .radius(dot_d * 0.5)
                .center()
                .fill(fill)
                .border(
                    if dim { 0.0 } else if is_playing_note || is_heard_live { 2.5 } else { 1.4 },
                    if is_playing_note {
                        theme.accent()
                    } else if d.is_root {
                        Color::WHITE
                    } else {
                        argb(0xFF2A2D35)
                    },
                )
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.scale_guide_play_note(midi, vol);
                })
                .child(
                    text(label)
                        .font(theme.ui_font(if dot_d < 18.0 { 7.5 } else { 8.5 }, 800.0))
                        .color(if dim { set_alpha(theme.text_muted(), 0.8) } else { argb(0xFF12141A) }),
                ),
        );
    }

    fretboard
}

pub fn build_chord_box(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    if sg.current_chord_frets.is_empty() {
        return el();
    }
    let cb_w = 104.0_f32;
    let cb_h = 92.0_f32;
    let nstr = sg.current_chord_frets.len().clamp(4, 6);
    let min_f = sg.current_chord_frets.iter().copied().filter(|&f| f > 0).min().unwrap_or(1);
    let base_f = if min_f > 3 { min_f } else { 1 };
    let mut csh = Shape::new().view_box(cb_w, cb_h);
    let x0 = 16.0_f32;
    let y0 = 18.0_f32;
    let gw = cb_w - 28.0;
    let gh = cb_h - 28.0;
    let sx = gw / (nstr - 1).max(1) as f32;
    let fy = gh / 4.0;
    for si in 0..nstr {
        let x = x0 + si as f32 * sx;
        csh = csh.line([x, y0], [x, y0 + gh], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.4));
    }
    for fi in 0..=4 {
        let y = y0 + fi as f32 * fy;
        csh = csh.line(
            [x0, y],
            [x0 + gw, y],
            if fi == 0 && base_f == 1 { 3.0 } else { 1.0 },
            LineCap::Butt,
            set_alpha(theme.text(), if fi == 0 && base_f == 1 { 0.8 } else { 0.3 }),
        );
    }
    for (si, &fr) in sg.current_chord_frets.iter().take(nstr).enumerate() {
        let x = x0 + si as f32 * sx;
        if fr > 0 {
            let rel = (fr - base_f).clamp(0, 3);
            let y = y0 + (rel as f32 + 0.5) * fy;
            csh = fill_circle(csh, [x, y], 5.0, theme.accent());
        } else if fr == 0 {
            csh = fill_circle(csh, [x, y0 - 8.0], 3.5, theme.info_col());
        }
    }
    col()
        .role("img")
        .label("Chord fingering box diagram")
        .padding(6.0)
        .gap(2.0)
        .items_center()
        .radius(8.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(
            text(if base_f > 1 { format!("CHORD ({base_f}fr)") } else { "CHORD BOX".to_string() })
                .font(theme.ui_font(8.0, 700.0))
                .color(theme.text_muted()),
        )
        .child(canvas(csh).size(cb_w, cb_h))
}

pub fn build_chord_wheel(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let wheel_sz = 92.0_f32;
    let wcx = wheel_sz * 0.5;
    let wcy = wheel_sz * 0.5;
    let root_pc = sg.key_pitch_class() as usize;
    let mut wsh = Shape::new().view_box(wheel_sz, wheel_sz);
    wsh = fill_circle(wsh, [wcx, wcy], 18.0, set_alpha(theme.text(), 0.06));
    let total_e: f32 = sg.live_chroma.iter().sum::<f32>().max(0.001);
    for i in 0..12usize {
        let pc = (root_pc + i) % 12;
        let ang = (i as f32 / 12.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let share = (sg.live_chroma[pc] / total_e).clamp(0.0, 1.0);
        let len = 18.0 + (share / 0.30).clamp(0.0, 1.0) * 22.0;
        let col = if i == 0 {
            theme.accent()
        } else if share > 0.10 {
            theme.warning()
        } else {
            set_alpha(theme.text_muted(), 0.35)
        };
        wsh = wsh.line(
            [wcx + ang.cos() * 18.0, wcy + ang.sin() * 18.0],
            [wcx + ang.cos() * len, wcy + ang.sin() * len],
            if share > 0.08 { 2.8 } else { 1.4 },
            LineCap::Round,
            col,
        );
    }
    el().role("img")
        .label("Chromatic pitch wheel")
        .size(wheel_sz, wheel_sz)
        .center()
        .child(canvas(wsh).size(wheel_sz, wheel_sz))
        .child(text(sg.key.as_str()).font(theme.ui_font(11.0, 800.0)).color(theme.accent()))
}

pub fn build_practice_waveform(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;
    let wf_w = s.dynamic_widths.get("pt_wave").copied().unwrap_or(760.0).max(260.0);
    let wf_h = 74.0_f32;
    let dur = pt.duration_sec.max(0.001);
    let pos_frac = (pt.position_sec / dur).clamp(0.0, 1.0) as f32;

    let mut sh = Shape::new().view_box(wf_w, wf_h);
    let mid_y = wf_h * 0.5;
    sh = sh.line([0.0, mid_y], [wf_w, mid_y], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.12));

    if pt.loop_end_sec > pt.loop_start_sec + 0.1 {
        let ax = (pt.loop_start_sec / dur).clamp(0.0, 1.0) as f32 * wf_w;
        let bx = (pt.loop_end_sec / dur).clamp(0.0, 1.0) as f32 * wf_w;
        sh = sh.line([ax, 0.0], [ax, wf_h], 2.0, LineCap::Butt, theme.accent());
        sh = sh.line([bx, 0.0], [bx, wf_h], 2.0, LineCap::Butt, theme.accent());
    }

    let peaks = &pt.waveform_peaks;
    if !peaks.is_empty() {
        let n = peaks.len();
        let step = wf_w / n as f32;
        for (i, &amp) in peaks.iter().enumerate() {
            let x = i as f32 * step + step * 0.5;
            let hh = (amp.clamp(0.02, 1.0) * (wf_h * 0.44)).max(1.5);
            let played = (i as f32 / n as f32) <= pos_frac;
            let col = if played {
                theme.accent()
            } else {
                set_alpha(theme.text_secondary(), 0.42)
            };
            sh = sh.line([x, mid_y - hh], [x, mid_y + hh], (step - 0.5).max(1.0), LineCap::Round, col);
        }
    }

    let play_x = pos_frac * wf_w;
    sh = sh.line([play_x, 0.0], [play_x, wf_h], 2.0, LineCap::Butt, Color::WHITE);

    el().key("pt/waveform")
        .role("slider")
        .label("Practice track playback position")
        .range_value(pt.position_sec, 0.0, pt.duration_sec.max(1.0))
        .a11y_value(format!("{:.1}s / {:.1}s", pt.position_sec, pt.duration_sec))
        .focusable(true)
        .w_full()
        .h(wf_h)
        .radius(8.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .cursor(Cursor::Pointer)
        .on_layout(|s: &mut AppState, r| {
            let mw = r[2].max(260.0);
            if (s.dynamic_widths.get("pt_wave").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("pt_wave".to_string(), mw);
            }
        })
        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
            if matches!(d.phase, Phase::Down | Phase::Move) {
                let frac = (d.x / wf_w).clamp(0.0, 1.0) as f64;
                let target = frac * s.client.ext.practice.duration_sec;
                s.client.ext.practice.position_sec = target;
                s.proto.practice_cmd("seekPracticeTool", json!({ "positionSec": target }));
            }
        })
        .child(canvas(sh).w_full().h(wf_h))
}

//! Custom rendering islands for Tools:
//! - Chromatic Tuner pitch track (-50..+50 cents needle/ball indicator)
//! - Looper layer mini-waveform strip

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::custom::widgets::fill_circle;
use crate::model_ext::fret_reading;
use crate::theme::{Theme, set_alpha};
use rune::{Color, El, LineCap, Shape, canvas, el};

pub fn build_tuner_pitch_track(s: &AppState, theme: &Theme) -> El {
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

    let track_w = 450.0_f32;
    let track_h = 46.0_f32;
    let mut sh = Shape::new().view_box(track_w, track_h);
    let mid_x = track_w * 0.5;
    let mid_y = track_h * 0.5;
    sh = sh.line(
        [16.0, mid_y],
        [track_w - 16.0, mid_y],
        3.0,
        LineCap::Round,
        set_alpha(theme.modal_text(), 0.14),
    );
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
        sh = sh.line(
            [x, mid_y - half],
            [x, mid_y + half],
            if tick == 0 { 2.5 } else { 1.2 },
            LineCap::Round,
            col,
        );
    }
    if t.detected {
        let norm = ((cents + 50.0) / 100.0) as f32;
        let nx = 16.0 + norm * (track_w - 32.0);
        sh = sh.line([mid_x, mid_y], [nx, mid_y], 4.0, LineCap::Round, set_alpha(indicator_col, 0.5));
        sh = fill_circle(sh, [nx, mid_y], 9.0, indicator_col);
        sh = fill_circle(sh, [nx, mid_y], 4.0, Color::WHITE);
    }

    el().role("meter")
        .label("Pitch offset in cents")
        .range_value(cents, -50.0, 50.0)
        .a11y_value(if t.detected { format!("{cents:+.1} cents") } else { "No signal".into() })
        .size(track_w, track_h)
        .child(canvas(sh).size(track_w, track_h))
}

pub fn build_looper_waveform_strip(peaks: &[f32], playhead: f32, active: bool, theme: &Theme) -> El {
    let w = 220.0_f32;
    let h = 24.0_f32;
    let mid = h * 0.5;
    let mut sh = Shape::new().view_box(w, h);
    sh = sh.line([0.0, mid], [w, mid], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.12));
    if !peaks.is_empty() {
        let n = peaks.len();
        let step = w / n as f32;
        for (i, &p) in peaks.iter().enumerate() {
            let x = i as f32 * step + step * 0.5;
            let hh = (p.clamp(0.05, 1.0) * (h * 0.44)).max(1.0);
            let col = if active { theme.accent() } else { set_alpha(theme.text_muted(), 0.5) };
            sh = sh.line([x, mid - hh], [x, mid + hh], (step - 0.4).max(1.0), LineCap::Round, col);
        }
    }
    let px = playhead.clamp(0.0, 1.0) * w;
    sh = sh.line([px, 0.0], [px, h], 1.5, LineCap::Butt, Color::WHITE);

    el().role("img")
        .label("Looper layer waveform")
        .size(w, h)
        .radius(4.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(canvas(sh).size(w, h))
}

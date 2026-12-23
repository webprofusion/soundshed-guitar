//! The trim waveform of New Riff and Edit Riff: markers to drag, the shaded cut and the playhead.

use super::wave_draw::*;
use super::*;
use crate::model_ext::RiffCaptureState;

/// The part of a press-and-drag that `Drag::data` keeps: a held marker, or where a sweep began.
const HOLD_START: f32 = -1.0;
const HOLD_END: f32 = -2.0;

/// How far through the trimmed window a preview has played, 0..1.
fn preview_ratio(c: &RiffCaptureState, repeat: bool) -> Option<f64> {
    let window = c.trim_sec();
    let elapsed = c.preview_at?.elapsed().as_secs_f64();

    if window <= 0.0 {
        None
    } else if repeat {
        Some((elapsed % window) / window)
    } else {
        Some((elapsed / window).min(1.0))
    }
}

/// How far into the 64-bar buffer the recording is, 0..1.
fn recorded_ratio(c: &RiffCaptureState, host_rate: f64) -> f64 {
    let rate = if c.sample_rate > 0.0 { c.sample_rate } else { host_rate };
    let bar_sec = (60.0 / c.tempo_bpm.max(1.0)) * (4.0 / c.time_sig_den.max(1) as f64) * c.time_sig_num as f64;

    if rate <= 0.0 || bar_sec <= 0.0 {
        return 1.0;
    }

    (c.captured_samples / rate / (bar_sec * 64.0)).clamp(0.0, 1.0)
}

pub(super) fn riff_waveform(s: &AppState, theme: &Theme, key: &str, w: f32, h: f32, empty: &str) -> El {
    let c = &s.client.ext.riffs.capture;
    let recording = c.active;
    let has_audio = !c.waveform_peaks.is_empty() && (c.has_audio || recording);
    let range = (has_audio && !recording).then_some((c.start_ratio, c.end_ratio));
    let playhead = if recording {
        Some(recorded_ratio(c, s.client.telemetry.sample_rate))
    } else {
        preview_ratio(c, s.jam_riff_repeat)
            .zip(range)
            .map(|(at, (a, b))| a + at * (b - a))
    };

    let colors = WaveColors::of(theme);
    let ink = if recording {
        colors.trace_recording
    } else {
        colors.trace
    };
    let peaks: &[f32] = if has_audio { &c.waveform_peaks } else { &[] };
    let mut sh = trace(&colors, &[peaks], w, h, ink);

    if let Some((a, b)) = range {
        let (ax, bx) = (a as f32 * w, b as f32 * w);
        sh = band(sh, 0.0, ax, h, colors.shade);
        sh = band(sh, bx, w, h, colors.shade);
        sh = edges(sh, ax, bx, w, h, false, colors.range);
    }

    if let Some(at) = playhead {
        let x = (at as f32 * w).clamp(1.0, w - 1.0);

        if recording {
            sh = band(sh, x, w, h, colors.shade_unrecorded);
        }

        sh = upright(sh, x, h, 2.0, None, if recording { ink } else { colors.range });
    }

    let mut wave = el()
        .key(key)
        .label(tr("riffs.riffTrimWaveform"))
        .w(w)
        .h(h)
        .clip_rounded(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(canvas(sh).size(w, h));

    if !has_audio {
        let label = if c.armed || recording {
            tr("riffs.waitingForSignal")
        } else {
            empty
        };
        wave = wave.child(
            el().absolute(0.0, 0.0)
                .w(w)
                .h(h)
                .center()
                .child(text(label).font(theme.ui_font(11.5, 500.0)).color(colors.empty_text)),
        );
    }

    let Some((a, b)) = range else {
        return wave;
    };

    // The markers only show the resize cursor; the press goes to the waveform under them.
    for x in [a as f32 * w, b as f32 * w] {
        wave = wave.child(
            el().absolute((x - GRAB).clamp(0.0, w - 2.0 * GRAB), 0.0)
                .size(2.0 * GRAB, h)
                .cursor(Cursor::ResizeEw),
        );
    }

    wave.on_drag(|s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
        let c = &mut s.client.ext.riffs.capture;
        let width = d.w.max(1.0);
        let at = (d.x / width).clamp(0.0, 1.0);

        match d.phase {
            Phase::Down => {
                d.data = match held_edge(d.x, c.start_ratio as f32 * width, c.end_ratio as f32 * width) {
                    Some(false) => HOLD_START,
                    Some(true) => HOLD_END,
                    None => at,
                }
            }
            Phase::Move if d.data == HOLD_START => {
                let end = c.end_ratio;
                c.set_trim((at as f64).min(end), end);
            }
            Phase::Move if d.data == HOLD_END => {
                let start = c.start_ratio;
                c.set_trim(start, (at as f64).max(start));
            }
            // A sweep over the waveform marks a new range; a click alone changes nothing.
            Phase::Move if d.dx.abs() > 3.0 => c.set_trim(d.data as f64, at as f64),
            Phase::Move => {}
            Phase::Up => s.send_riff_preview_region(false),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recording_head_moves_through_the_64_bar_buffer() {
        let c = RiffCaptureState {
            tempo_bpm: 120.0,
            captured_samples: 48000.0 * 64.0,
            ..Default::default()
        };
        // 64 bars of 4/4 at 120 BPM last 128 s.
        assert!((recorded_ratio(&c, 48000.0) - 0.5).abs() < 1e-6);
        assert_eq!(recorded_ratio(&c, 0.0), 1.0, "an unknown rate shades nothing");
    }
}

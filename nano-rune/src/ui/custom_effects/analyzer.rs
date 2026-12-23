//! The Signal Analyzer's readings and pictures (`paramsPanel/panel.ts`, `telemetry.ts`).

use super::*;
use rune::{GridTrack, Pixels};

const SPECTROGRAM_H: f32 = 170.0;
const BARK_H: f32 = 92.0;
/// How many frames of the spectrogram there are across it.
const SPECTROGRAM_FRAMES: usize = 160;
const EMPTY: &str = "—";

fn hsl(hue: f32, saturation: f32, lightness: f32) -> [u8; 3] {
    let (s, l) = (saturation / 100.0, lightness / 100.0);
    let a = s * l.min(1.0 - l);
    let channel = |n: f32| {
        let k = (n + hue / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    [channel(0.0), channel(8.0), channel(4.0)]
}

/// The spectrogram as a picture: a column for each frame, newest at the right, the lowest bin at
/// the foot.
fn spectrogram_rgba(rows: &[Vec<f32>], min_db: f64, max_db: f64) -> Option<(u32, u32, Vec<u8>)> {
    let bins = rows.first().map_or(0, Vec::len);

    if bins == 0 {
        return None;
    }

    let mut rgba = [8, 10, 18, 235].repeat(SPECTROGRAM_FRAMES * bins);
    let shown = &rows[rows.len().saturating_sub(SPECTROGRAM_FRAMES)..];

    for (x, frame) in shown.iter().enumerate() {
        for (bin, &db) in frame.iter().take(bins).enumerate() {
            let t = ((f64::from(db) - min_db) / (max_db - min_db).max(1.0)).clamp(0.0, 1.0) as f32;

            if t > 0.001 {
                let at = ((bins - 1 - bin) * SPECTROGRAM_FRAMES + x) * 4;
                let ink = hsl(
                    230.0 - (t * 190.0).round(),
                    76.0 + (t * 18.0).round(),
                    12.0 + (t * 56.0).round(),
                );
                rgba[at..at + 3].copy_from_slice(&ink);
                rgba[at + 3] = 255;
            }
        }
    }

    Some((SPECTROGRAM_FRAMES as u32, bins as u32, rgba))
}

/// The layout the engine runs the analyzer in, and what it hears when that differs.
fn channel_mode(az: &AnalyzerState, configured: i32) -> (&'static str, String) {
    let stereo = tr("common.stereo");

    match configured {
        1 => (tr("common.mono"), String::new()),
        2 if az.active_channels == 1 => (stereo, tr("dsp.oneSideSilent").to_string()),
        2 if az.stereo => (stereo, String::new()),
        2 => (stereo, tr("dsp.sidesIdentical").to_string()),
        _ => {
            let mode = if az.stereo { stereo } else { tr("common.mono") };
            let hint = if az.active_channels > 0 {
                format!("{} ch", az.active_channels)
            } else {
                String::new()
            };
            (mode, hint)
        }
    }
}

pub(super) fn build_signal_analyzer_panel(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    // This analyzer's readings ("" from an engine that sends no id), and a dash until they come.
    let none = AnalyzerState::default();
    let analyzers = &s.client.ext.analyzers;
    let reading = analyzers.get(&node.id).or_else(|| analyzers.get(""));
    let az = reading.unwrap_or(&none);
    let ranges = &s.client.ext.analyzer;
    let range = |r: &[f64; 4], fallback: f64| if r[1] > r[0] { (r[0], r[1]) } else { (fallback, 0.0) };
    let live = |v: String| if reading.is_some() { v } else { EMPTY.to_string() };
    let lufs = |v: f64| {
        if reading.is_some() && az.loudness_valid && v > -119.0 {
            tr_args("common.lufs", &[("value", &format!("{v:.1}"))])
        } else {
            EMPTY.to_string()
        }
    };
    let configured = s.levels().nodes.get(&node.id).map_or(0, |l| l.channel_count);
    let (mode, hint) = channel_mode(az, configured);

    let label_ink = argb(0xA8C2CBDE);
    let label_ink = if theme.is_light() {
        theme.text_muted()
    } else {
        label_ink
    };
    let tile = |label: &str, value: String, hint: Option<String>| {
        let hint = hint.map(|h| {
            // Its line is kept when there is nothing in it, so the pictures below stay put.
            row()
                .h(12.0)
                .child(text(h).font(theme.ui_font(10.0, 400.0)).color(label_ink).truncate())
        });
        let tile = col()
            .min_w(0.0)
            .px(10.0)
            .py(8.0)
            .gap(4.0)
            .child(
                text(label.to_uppercase())
                    .font(theme.ui_font(10.0, 400.0).tracking(0.8))
                    .color(label_ink)
                    .truncate(),
            )
            .child(text(value).font(theme.ui_font(12.0, 700.0)).color(theme.text()))
            .children(hint);
        apply_control_box(tile, &theme.skin.plot, Some(theme.corner(12.0)))
    };
    let tiles = [
        tile(tr("common.peakDbfs"), live(format!("{:.1} dBFS", az.peak_dbfs)), None),
        tile(tr("common.rmsDbfs"), live(format!("{:.1} dBFS", az.rms_dbfs)), None),
        tile(tr("common.peakFs"), live(format!("{:.1} %", az.peak_percent)), None),
        tile(tr("common.rmsFs"), live(format!("{:.1} %", az.rms_percent)), None),
        tile(tr("common.rmsDbu"), live(format!("{:.1} dBu", az.rms_dbu)), None),
        tile(tr("common.rmsDbv"), live(format!("{:.1} dBV", az.rms_dbv)), None),
        tile(tr("common.rmsVrms"), live(format!("{:.3} Vrms", az.rms_volts)), None),
        tile(tr("common.momentaryLufs"), lufs(az.momentary_lufs), None),
        tile(tr("effects.shortTermLufs"), lufs(az.short_term_lufs), None),
        tile(tr("common.integratedLufs"), lufs(az.integrated_lufs), None),
        tile(
            tr("common.channels"),
            live(mode.to_string()),
            Some(if reading.is_some() { hint } else { String::new() }),
        ),
    ];

    let plot_w = s
        .dynamic_widths
        .get("analyzer_plot")
        .copied()
        .unwrap_or(560.0)
        .max(120.0);
    // Tiles at least 130 wide, as many to a row as fit.
    let columns = (((plot_w + 16.0 + 8.0) / 138.0) as usize).clamp(1, tiles.len());
    let grid = el()
        .w_full()
        .grid_columns(&vec![GridTrack::fr(1.0); columns])
        .gap(8.0)
        .children(tiles);

    let (spec_min, spec_max) = range(&ranges.spectrogram_range, -120.0);
    let picture = spectrogram_rgba(&az.spectrogram_rows, spec_min, spec_max).map(|(w, h, rgba)| {
        el().w_full()
            .h(SPECTROGRAM_H)
            .pixels_fit(&Pixels::from_rgba(w, h, rgba), SurfaceFit::Stretch)
    });
    let dark = argb(0xEB080A12);
    let framed = |body: El| {
        let frame = col().w_full().padding(8.0).gap(6.0).child(body);
        apply_control_box(frame, &theme.skin.plot, Some(theme.corner(14.0)))
    };
    let spectrogram = framed(
        el().w_full()
            .h(SPECTROGRAM_H)
            .fill(dark)
            .clip_rounded(theme.corner(10.0))
            .label(tr("effects.liveSpectrogram"))
            .on_layout_tx(|s: &mut AppState, r, tx| {
                if (s.dynamic_widths.get("analyzer_plot").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                    s.dynamic_widths.insert("analyzer_plot".to_string(), r[2]);
                } else {
                    tx.live_only();
                }
            })
            .children(picture),
    );

    let (bark_min, bark_max) = range(&ranges.bark_range, -96.0);
    let bars = az.bark_bands.len().max(1) as f32;
    let bar_w = ((plot_w - (bars - 1.0)) / bars).max(1.0);
    let mut bark = Shape::new().view_box(plot_w, BARK_H);

    for (i, &db) in az.bark_bands.iter().enumerate() {
        let t = ((f64::from(db) - bark_min) / (bark_max - bark_min).max(1.0)).clamp(0.0, 1.0) as f32;
        let [r, g, b] = hsl(
            232.0 - (t * 168.0).round(),
            76.0 + (t * 14.0).round(),
            14.0 + (t * 58.0).round(),
        );
        bark = bark.rect(
            [i as f32 * (bar_w + 1.0), BARK_H * (1.0 - t), bar_w, BARK_H * t],
            Color::srgba_u8(r, g, b, 255),
        );
    }

    let bark = framed(
        col()
            .w_full()
            .gap(6.0)
            .child(
                text(tr_upper("effects.barkPerception"))
                    .font(theme.ui_font(10.0, 400.0).tracking(0.8))
                    .color(label_ink),
            )
            .child(
                el().w_full()
                    .h(BARK_H)
                    .fill(dark)
                    .clip_rounded(theme.corner(10.0))
                    .label(tr("effects.barkBandPerception"))
                    .child(canvas(bark).absolute(0.0, 0.0).size(plot_w, BARK_H)),
            ),
    );

    let updated = text(if reading.is_some() {
        tr("effects.updatedLive")
    } else {
        tr("effects.waitingForLiveAnalyzerData")
    })
    .font(theme.ui_font(10.0, 400.0))
    .color(label_ink);
    let body = col()
        .w_full()
        .pt(6.0)
        .gap(12.0)
        .child(grid)
        .child(spectrogram)
        .child(bark);
    crate::ui::plots::plot_card(theme, tr("effects.signalAnalyzer"), Some(updated), body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_channels_reading_says_when_a_side_is_idle() {
        let az = |active_channels, stereo| AnalyzerState {
            active_channels,
            stereo,
            ..Default::default()
        };
        assert_eq!(channel_mode(&az(2, true), 2), (tr("common.stereo"), String::new()));
        assert_eq!(channel_mode(&az(1, false), 2).1, tr("dsp.oneSideSilent"));
        assert_eq!(channel_mode(&az(2, false), 2).1, tr("dsp.sidesIdentical"));
        assert_eq!(channel_mode(&az(2, true), 1), (tr("common.mono"), String::new()));
        assert_eq!(channel_mode(&az(2, true), 0), (tr("common.stereo"), "2 ch".to_string()));
    }

    #[test]
    fn a_spectrogram_frame_is_a_column_from_the_foot_up() {
        let (w, h, rgba) = spectrogram_rgba(&[vec![0.0, -120.0]], -120.0, 0.0).unwrap();
        assert_eq!((w, h), (SPECTROGRAM_FRAMES as u32, 2));
        // The quiet bin over the loud one keeps the ground's colour.
        assert_eq!(rgba[..4], [8, 10, 18, 235]);
        assert_eq!(rgba[SPECTROGRAM_FRAMES * 4 + 3], 255);
        assert!(spectrogram_rgba(&[], -120.0, 0.0).is_none());
    }
}

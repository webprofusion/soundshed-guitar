//! How the Jam page draws a waveform (`core/ui/ts/waveform/render.ts`): peaks, a range with handles,
//! the playhead. The colours are the web UI's `--waveform-*` variables.

use super::*;
use crate::ui::widgets::fill_circle;

/// How near a press must be to an edge to take hold of it, in points.
pub(super) const GRAB: f32 = 9.0;

pub(super) struct WaveColors {
    pub background: Color,
    pub divider: Color,
    pub center: Color,
    pub empty_text: Color,
    pub trace: Color,
    pub trace_recording: Color,
    pub playhead: Color,
    pub range: Color,
    pub range_tint: Color,
    pub candidate_tint: Color,
    pub shade: Color,
    pub shade_unrecorded: Color,
}

impl WaveColors {
    pub(super) fn of(theme: &Theme) -> Self {
        if theme.is_light() {
            Self {
                background: argb(0x0A111318),
                divider: argb(0x33111318),
                center: argb(0x14111318),
                empty_text: argb(0x8C111318),
                trace: argb(0xEB4876A8),
                trace_recording: argb(0xEBC63C2D),
                playhead: argb(0xC7111318),
                range: argb(0xF2B07408),
                range_tint: argb(0x26E0A020),
                candidate_tint: argb(0x244876A8),
                shade: argb(0x1A111318),
                shade_unrecorded: argb(0x2E111318),
            }
        } else {
            Self {
                background: argb(0x0FFFFFFF),
                divider: argb(0x38FFFFFF),
                center: argb(0x1AFFFFFF),
                empty_text: argb(0x8CFFFFFF),
                trace: argb(0xF265BAFF),
                trace_recording: argb(0xF2FF6450),
                playhead: argb(0xD9FFFFFF),
                range: argb(0xF2FFCC66),
                range_tint: argb(0x29FFCC66),
                candidate_tint: argb(0x2965BAFF),
                shade: argb(0x33000000),
                shade_unrecorded: argb(0x59000000),
            }
        }
    }
}

/// The peaks, one lane or two under each other, over the background and its divider.
pub(super) fn trace(colors: &WaveColors, lanes: &[&[f32]], w: f32, h: f32, ink: Color) -> Shape {
    let mut sh = Shape::new()
        .view_box(w, h)
        .fill(box_points(0.0, w, h), colors.background)
        .line([0.0, h * 0.5], [w, h * 0.5], 1.0, LineCap::Butt, colors.divider);
    let lane_h = h / lanes.len().max(1) as f32;
    let max_amp = lane_h * 0.5 - 4.0;

    for (i, peaks) in lanes.iter().enumerate() {
        let mid = lane_h * (i as f32 + 0.5);
        let step = w / peaks.len().max(1) as f32;

        if lanes.len() > 1 {
            sh = sh.line([0.0, mid], [w, mid], 1.0, LineCap::Butt, colors.center);
        }

        for (n, pk) in peaks.iter().enumerate() {
            let x = (n as f32 + 0.5) * step;
            let amp = (pk * max_amp).clamp(1.0, max_amp);
            sh = sh.line(
                [x, mid - amp],
                [x, mid + amp],
                (step * 0.7).max(1.0),
                LineCap::Butt,
                ink,
            );
        }
    }

    sh
}

fn box_points(x0: f32, x1: f32, h: f32) -> Vec<[f32; 2]> {
    vec![[x0, 0.0], [x1, 0.0], [x1, h], [x0, h]]
}

pub(super) fn band(sh: Shape, x0: f32, x1: f32, h: f32, color: Color) -> Shape {
    if x1 - x0 < 0.5 {
        sh
    } else {
        sh.fill(box_points(x0, x1, h), color)
    }
}

/// An upright line, with gaps when `dash` gives the drawn and the empty length.
pub(super) fn upright(mut sh: Shape, x: f32, h: f32, width: f32, dash: Option<(f32, f32)>, color: Color) -> Shape {
    let Some((on, off)) = dash else {
        return sh.line([x, 0.0], [x, h], width, LineCap::Butt, color);
    };
    let mut y = 0.0;

    while y < h {
        sh = sh.line([x, y], [x, (y + on).min(h)], width, LineCap::Butt, color);
        y += on + off;
    }

    sh
}

/// A range's two edges with their round handles; dashed while it belongs to nothing yet.
pub(super) fn edges(mut sh: Shape, a: f32, b: f32, w: f32, h: f32, dashed: bool, color: Color) -> Shape {
    for x in [a.clamp(1.0, w - 1.0), b.clamp(1.0, w - 1.0)] {
        sh = upright(sh, x, h, 2.0, dashed.then_some((4.0, 3.0)), color);
        sh = fill_circle(sh, [x.clamp(4.0, w - 4.0), h * 0.5], 4.0, color);
    }

    sh
}

/// Which edge a press at `x` holds, if any: false the start, true the end. Between two close edges
/// the nearer, and with both in one place the side pressed, so neither gets stuck.
pub(super) fn held_edge(x: f32, a: f32, b: f32) -> Option<bool> {
    let (to_a, to_b) = ((x - a).abs(), (x - b).abs());

    if to_a.min(to_b) > GRAB {
        None
    } else {
        Some(to_b < to_a || (to_a == to_b && x >= a))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_takes_the_nearer_edge() {
        assert_eq!(held_edge(102.0, 100.0, 300.0), Some(false));
        assert_eq!(held_edge(297.0, 100.0, 300.0), Some(true));
        assert_eq!(held_edge(200.0, 100.0, 300.0), None);
        assert_eq!(held_edge(98.0, 100.0, 100.0), Some(false));
        assert_eq!(held_edge(103.0, 100.0, 100.0), Some(true));
    }
}

//! The multi-band effects' plot (`core/ui/ts/multibandPlot.ts`, `multibandPanel.ts`): the four bands
//! over the live spectrum in and out, how hard each works, its level, and the crossovers to drag.

use super::*;
use crate::ui::plots::{draw_spectrum, plot_card};

const PAD: f32 = 8.0;
const PLOT_H: f32 = 200.0;
const STRIP_H: f32 = 16.0;
const STRIP_GAP: f32 = 6.0;
const PLOT_BOTTOM: f32 = PLOT_H - PAD - STRIP_H - STRIP_GAP;
const DEPTH_SCALE_DB: f64 = 24.0;
const LEVEL_MIN_DB: f64 = -60.0;
/// How close a pointer has to be to a crossover to take it.
const GRAB: f32 = 9.0;
/// Crossover ranges and defaults, as the engine declares them.
const CROSSOVERS: [(&str, f64, f64, f64); 3] = [
    ("crossover1", 40.0, 1000.0, 200.0),
    ("crossover2", 150.0, 5000.0, 800.0),
    ("crossover3", 600.0, 12000.0, 3000.0),
];

/// A crossover is at least a third of an octave above the one below it.
fn min_split() -> f64 {
    2.0_f64.cbrt()
}

/// The crossovers the engine will use, each pushed clear of the one below.
fn ordered_crossovers(node: &GraphNode) -> [f64; 3] {
    let mut splits = CROSSOVERS.map(|(key, min, max, default)| node.param(key, default).clamp(min, max));

    for i in 1..splits.len() {
        splits[i] = splits[i].max(splits[i - 1] * min_split());
    }

    splits
}

/// Where a crossover lands when dragged to `freq`: in its own range and clear of its neighbours.
fn dragged_crossover(index: usize, freq: f64, splits: &[f64; 3]) -> f64 {
    let (_, mut low, mut high, _) = CROSSOVERS[index];

    if index > 0 {
        low = low.max(splits[index - 1] * min_split());
    }

    if index + 1 < splits.len() {
        high = high.min(splits[index + 1] / min_split());
    }

    let hz = freq.max(low).min(low.max(high));

    if hz < 1000.0 {
        hz.round()
    } else {
        (hz / 10.0).round() * 10.0
    }
}

fn format_hz(hz: f64) -> String {
    if hz >= 10_000.0 {
        format!("{:.0}k", hz / 1000.0)
    } else if hz >= 1000.0 {
        format!("{:.1}k", hz / 1000.0)
    } else {
        format!("{hz:.0}")
    }
}

/// The plot's own colours (`core/ui/css/multiband.css`).
struct Colours {
    depth_fill: Color,
    depth_edge: Color,
    crossover: Color,
    label: Color,
    level: Color,
    level_over: Color,
    strip: Color,
    knee: Color,
    unheard: Color,
    solo: Color,
}

impl Colours {
    fn new(light: bool, is_dist: bool) -> Self {
        let pick = |dark: u32, on_light: u32| argb(if light { on_light } else { dark });
        let (depth_fill, depth_edge, level_over) = if is_dist {
            (
                pick(0x47E24848, 0x33B02424),
                pick(0xF2F06464, 0xF2B02424),
                pick(0xD9F06464, 0xD9B02424),
            )
        } else {
            (
                pick(0x4DE88048, 0x38B5521E),
                pick(0xF2F0965A, 0xF2B5521E),
                pick(0xD9F0965A, 0xD9B5521E),
            )
        };
        Self {
            depth_fill,
            depth_edge,
            level_over,
            crossover: pick(0x61FFFFFF, 0x59111318),
            label: pick(0xB8F0F0F8, 0xB8111318),
            level: pick(0x6BF0F0F8, 0x6B3A4A60),
            strip: pick(0x47000000, 0x14111318),
            knee: pick(0x4D48A8E0, 0x381E6EAA),
            unheard: pick(0x80000000, 0xA6E8ECF2),
            solo: pick(0xF2F0C850, 0xF2966400),
        }
    }
}

pub(super) fn build_multiband_plot(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
    is_dist: bool,
) -> El {
    let w = s
        .dynamic_widths
        .get("multiband_plot")
        .copied()
        .unwrap_or(560.0)
        .max(120.0);
    let plot_w = w - PAD * 2.0;
    let log_span = (20_000.0_f64 / 20.0).ln();
    let to_x = move |hz: f64| PAD + ((hz.max(1.0) / 20.0).ln() / log_span) as f32 * plot_w;
    let to_hz = move |x: f32| 20.0 * (f64::from((x - PAD) / plot_w) * log_span).exp();
    let colours = Colours::new(theme.is_light(), is_dist);
    let splits = ordered_crossovers(node);
    let param = |key: String, fallback: f64| {
        let default = info.find_param(&key).map_or(fallback, |p| p.default_value);
        node.param(&key, default)
    };

    let mut sh = Shape::new().view_box(w, PLOT_H);

    for hz in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
        let x = to_x(hz);
        sh = sh.line([x, PAD], [x, PLOT_BOTTOM], 1.0, LineCap::Butt, theme.plot_grid());
    }

    let area = [PAD, PAD, plot_w, PLOT_BOTTOM - PAD];
    let freqs = &s.client.spectrum_freqs;
    sh = draw_spectrum(
        sh,
        freqs,
        &s.client.spectrum_bins,
        &to_x,
        area,
        Some(theme),
        theme.plot_spectrum_line(),
    );
    // The output as a line only: the shading stays the input's.
    sh = draw_spectrum(
        sh,
        freqs,
        &s.client.output_spectrum_bins,
        &to_x,
        area,
        None,
        theme.plot_curve(),
    );

    let edges = [PAD, to_x(splits[0]), to_x(splits[1]), to_x(splits[2]), PAD + plot_w];
    let names = [
        tr("common.low"),
        tr("common.lowMid"),
        tr("common.highMid"),
        tr("common.high"),
    ];
    let any_solo = (1..=4).any(|n| param(format!("solo{n}"), 0.0) >= 0.5);
    let strip_top = PLOT_BOTTOM + STRIP_GAP;
    let mut labels: Vec<El> = Vec::new();

    for band in 0..4 {
        let n = band + 1;
        let (left, right) = (edges[band], edges[band + 1]);
        let col_w = (right - left).max(0.0);
        let live = s.client.ext.multiband_bands.get(band);
        let on = param(format!("on{n}"), 1.0) >= 0.5;
        let soloed = param(format!("solo{n}"), 0.0) >= 0.5;
        let heard = !any_solo || soloed;
        let depth_db = live.map_or(0.0, |b| b.gr_db).clamp(0.0, DEPTH_SCALE_DB);
        let depth_db = if on { depth_db } else { 0.0 };
        let depth = (depth_db / DEPTH_SCALE_DB) as f32 * (PLOT_BOTTOM - PAD) * 0.5;

        // How hard the band works hangs from the top, over half the plot at full scale.
        if depth_db > 0.05 {
            sh = sh
                .rect([left + 1.0, PAD, (col_w - 2.0).max(0.0), depth], colours.depth_fill)
                .rect(
                    [left + 1.0, PAD + depth - 1.5, (col_w - 2.0).max(0.0), 2.0],
                    colours.depth_edge,
                );
        }

        if !heard {
            sh = sh.rect([left, PAD, col_w, PLOT_BOTTOM - PAD], colours.unheard);
        }

        let line = |shown: String, colour: Color, top: f32| {
            row().absolute(left, top).w(col_w).justify_center().child(
                text(shown)
                    .font(theme.ui_font(10.0, 400.0))
                    .color(set_alpha(colour, if on && heard { 1.0 } else { 0.55 })),
            )
        };

        if col_w > 36.0 {
            let name = names[band];
            let marked = if soloed {
                tr_args("common.solo2", &[("name", &name)])
            } else if on {
                name.to_string()
            } else {
                tr_args("common.off2", &[("name", &name)])
            };
            // The mark only where it fits.
            let fits = marked.chars().count() as f32 * 5.6 <= col_w - 4.0;
            labels.push(line(
                if fits { marked } else { name.to_string() },
                if soloed { colours.solo } else { colours.label },
                PAD + 3.0,
            ));
        }

        if depth_db >= 0.5 && col_w > 30.0 {
            let sign = if is_dist { "+" } else { "\u{2212}" };
            labels.push(line(
                format!("{sign}{depth_db:.1} dB"),
                colours.depth_edge,
                (PAD + 16.0).max(PAD + depth + 3.0),
            ));
        }

        // The band's level against where its curve starts to act.
        let to_strip = |db: f64| {
            let t = ((db - LEVEL_MIN_DB) / -LEVEL_MIN_DB).clamp(0.0, 1.0) as f32;
            left + 2.0 + t * (col_w - 4.0).max(0.0)
        };
        sh = sh.rect([left + 1.0, strip_top, (col_w - 2.0).max(0.0), STRIP_H], colours.strip);
        let threshold = if is_dist {
            // The engine's, which knows the nominal level; from Drive until the first one comes.
            live.and_then(|b| b.threshold_db)
                .unwrap_or_else(|| -6.0 - param(format!("drive{n}"), [18.0, 28.0, 36.0, 30.0][band]))
        } else {
            param(format!("threshold{n}"), -24.0)
        };

        if !is_dist {
            let knee = param(format!("knee{n}"), 6.0);
            let from = to_strip(threshold - knee / 2.0);
            sh = sh.rect(
                [from, strip_top, to_strip(threshold + knee / 2.0) - from, STRIP_H],
                colours.knee,
            );
        }

        if let Some(level) = live.map(|b| b.level_db).filter(|&db| db > LEVEL_MIN_DB) {
            let level_x = to_strip(level);
            let threshold_x = if on { to_strip(threshold) } else { level_x };
            sh = sh.rect(
                [
                    left + 2.0,
                    strip_top + 3.0,
                    level_x.min(threshold_x) - left - 2.0,
                    STRIP_H - 6.0,
                ],
                colours.level,
            );

            if level_x > threshold_x {
                sh = sh.rect(
                    [threshold_x, strip_top + 3.0, level_x - threshold_x, STRIP_H - 6.0],
                    colours.level_over,
                );
            }
        }

        sh = sh.rect([to_strip(threshold) - 1.0, strip_top, 2.0, STRIP_H], theme.plot_curve());
    }

    let mut stage = el().w_full().h(PLOT_H).on_layout_tx(|s: &mut AppState, r, tx| {
        if (s.dynamic_widths.get("multiband_plot").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
            s.dynamic_widths.insert("multiband_plot".to_string(), r[2]);
        } else {
            tx.live_only();
        }
    });
    stage = apply_control_box(stage, &theme.skin.plot, None)
        .child(canvas(sh).absolute(0.0, 0.0).size(w, PLOT_H))
        .children(labels);

    for (index, hz) in splits.into_iter().enumerate() {
        let x = to_x(hz);
        let key = CROSSOVERS[index].0;
        let nid = node.id.clone();
        let line_h = strip_top + STRIP_H - PAD;
        let grab = GRAB;
        let dragged = s.active_crossover == Some(index);
        let ink = |rest: Color| if dragged { theme.plot_curve() } else { rest };
        let line_w = if dragged { 2.0 } else { 1.0 };
        stage = stage.child(
            el().key(format!("mb/xo/{}/{index}", node.id))
                .absolute(x - grab, PAD)
                .w(grab * 2.0)
                .h(line_h)
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        d.data = x;
                        s.active_crossover = Some(index);
                    }
                    Phase::Move => {
                        let hz = dragged_crossover(index, to_hz(d.data + d.dx / s.stage_zoom.drawn()), &splits);
                        s.proto.set_node_param(&mut s.client, &nid, key, hz);
                    }
                    Phase::Up => s.active_crossover = None,
                })
                .child(
                    el().absolute(grab - line_w / 2.0, 0.0)
                        .w(line_w)
                        .h(line_h)
                        .fill(ink(colours.crossover)),
                )
                .child(
                    el().absolute(grab - 3.0, PLOT_BOTTOM - PAD - 14.0)
                        .w(6.0)
                        .h(10.0)
                        .fill(ink(colours.label)),
                )
                .child(
                    row()
                        .absolute(grab - 20.0, PLOT_BOTTOM - PAD - 28.0)
                        .w(40.0)
                        .justify_center()
                        .child(
                            text(format_hz(hz))
                                .font(theme.ui_font(10.0, 400.0))
                                .color(ink(colours.label)),
                        ),
                ),
        );
    }

    let range_font = theme.control_text_style(&theme.skin.card_range);
    let range_ink = argb(theme.skin.card_range.colour);
    let key = |colour: Color, h: f32, name: &str| {
        row()
            .gap(4.0)
            .center_y()
            .child(el().w(10.0).h(h).radius(1.0).fill(colour))
            .child(text(name.to_uppercase()).font(range_font).color(range_ink))
    };
    let legend = row()
        .gap(10.0)
        .center_y()
        .child(key(theme.plot_spectrum_line(), 3.0, tr("effects.in")))
        .child(key(theme.plot_curve(), 3.0, tr("common.out2")))
        .child(key(
            colours.depth_edge,
            6.0,
            if is_dist {
                tr("effects.drive")
            } else {
                tr("effects.reduction")
            },
        ));
    plot_card(theme, tr("effects.bands"), Some(legend), stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(params: &[(&str, f64)]) -> GraphNode {
        GraphNode {
            params: params.iter().map(|(k, v)| ((*k).to_string(), *v)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn crossovers_keep_a_third_of_an_octave_apart() {
        assert_eq!(ordered_crossovers(&node(&[])), [200.0, 800.0, 3000.0]);
        let splits = ordered_crossovers(&node(&[("crossover1", 900.0), ("crossover2", 300.0)]));
        assert!((splits[1] - 900.0 * min_split()).abs() < 1e-9);
    }

    #[test]
    fn a_dragged_crossover_stops_at_its_neighbours() {
        let splits = [200.0, 800.0, 3000.0];
        assert_eq!(dragged_crossover(0, 5000.0, &splits), (800.0 / min_split()).round());
        assert_eq!(dragged_crossover(1, 10.0, &splits), (200.0 * min_split()).round());
        // Whole hertz below 1 kHz, tens above.
        assert_eq!(dragged_crossover(1, 1234.0, &splits), 1230.0);
        assert_eq!(dragged_crossover(1, 456.4, &splits), 456.0);
    }
}

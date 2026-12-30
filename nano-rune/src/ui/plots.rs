use crate::app_state::AppState;
use crate::i18n::{tr, tr_args};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb, mix, set_alpha};
use rune::{Color, El, LineCap, Shape, canvas, col, el, row, spacer, text};

pub(crate) const MIN_FREQ: f64 = 20.0;
pub(crate) const MAX_FREQ: f64 = 20_000.0;
pub(crate) const EQ_PAD: f32 = 8.0;

pub(crate) fn freq_to_x_pad(freq: f64, pad: f32, inner_w: f32) -> f32 {
    let f = freq.clamp(MIN_FREQ, MAX_FREQ);
    let t = (f.ln() - MIN_FREQ.ln()) / (MAX_FREQ.ln() - MIN_FREQ.ln());
    pad + (t as f32) * inner_w
}

/// The frequencies under a plot, each centred on its line.
pub(crate) fn build_log_axis_row(plot_w: f32, pad: f32, theme: &Theme) -> El {
    let inner_w = (plot_w - pad * 2.0).max(1.0);
    let markers: &[(f64, &str)] = &[
        (50.0, "50Hz"),
        (100.0, "100"),
        (200.0, "200"),
        (500.0, "500"),
        (1000.0, "1kHz"),
        (2000.0, "2k"),
        (5000.0, "5k"),
        (10000.0, "10k"),
    ];
    let mut bar = el().w_full().h(13.0);

    for &(f, lbl) in markers {
        let x = freq_to_x_pad(f, pad, inner_w);
        let approx_w = (lbl.len() as f32) * 5.2;
        let lx = (x - approx_w * 0.5).clamp(0.0, (plot_w - approx_w).max(0.0));
        bar = bar.child(
            text(lbl)
                .font(theme.ui_font(8.5, 500.0))
                .color(theme.text_muted())
                .absolute(lx, 0.0),
        );
    }

    bar
}

/// Decides whether the selected node has a dedicated response/transfer visualisation.
pub fn build_effect_visualisation(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> Option<El> {
    let cat = s.assets.presentation.alias_category(&info.category);
    let name_lc = info.name.to_lowercase();

    // 1. Parametric EQ (interactive response curve + draggable band handles; exclude Pitch-Tracking EQ and Graphic EQ,
    //    since Graphic EQ draws its curve unified behind its vertical faders inside custom_effects.rs)
    if !node
        .node_type
        .eq_ignore_ascii_case(crate::model_ext::GUID_EQ_PITCH_TRACKING)
        && !node.node_type.eq_ignore_ascii_case(GUID_GRAPHIC_EQ)
        && !name_lc.contains("graphic")
        && (node.node_type.eq_ignore_ascii_case(GUID_PARAMETRIC_EQ) || name_lc.contains("parametric") || cat == "eq")
    {
        return Some(crate::ui::eq_plot::build_node_eq_plot(s, node, info, theme));
    }

    // 2. Simple Cab / Pickup Match (frequency response from engine — WebView does not draw this on IR Cab)
    if node.node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB)
        || node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PICKUP_MATCH)
        || name_lc.contains("pickup")
    {
        return Some(build_frequency_response_card(s, node, info, theme));
    }

    None
}

fn build_frequency_response_card(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let plot_w = s.dynamic_widths.get("freq_resp").copied().unwrap_or(560.0).max(240.0);
    let is_simple_cab = node.node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB);
    let plot_h = 140.0_f32;
    let (db_min, db_max) = if is_simple_cab {
        (-36.0_f64, 18.0_f64)
    } else {
        (-24.0, 24.0)
    };
    let db_span = (db_max - db_min).max(1.0);
    let inner_w = (plot_w - EQ_PAD * 2.0).max(40.0);
    let inner_h = (plot_h - EQ_PAD * 2.0).max(40.0);
    let map_db_y = |db: f64| -> f32 {
        let norm = ((db_max - db.clamp(db_min, db_max)) / db_span).clamp(0.0, 1.0);
        EQ_PAD + (norm as f32) * inner_h
    };

    let grid_col = theme.plot_grid();
    let curve_col = theme.plot_curve();
    let mut sh = Shape::new().view_box(plot_w, plot_h);

    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        let x = freq_to_x_pad(f, EQ_PAD, inner_w);
        sh = sh.line([x, EQ_PAD], [x, plot_h - EQ_PAD], 1.0, LineCap::Butt, grid_col);
    }

    for step in -3..=2 {
        let db = f64::from(step) * 12.0;

        if (db_min..=db_max).contains(&db) {
            let y = map_db_y(db);
            sh = sh.line([EQ_PAD, y], [plot_w - EQ_PAD, y], 1.0, LineCap::Butt, grid_col);
        }
    }

    sh = draw_spectrum(
        sh,
        &s.client.spectrum_freqs,
        &s.client.spectrum_bins,
        &|hz| freq_to_x_pad(hz, EQ_PAD, inner_w),
        [EQ_PAD, EQ_PAD, inner_w, inner_h],
        Some(theme),
        theme.plot_spectrum_line(),
    );

    let mut pts: Vec<[f32; 2]> = Vec::new();

    if let Some(rc) = s
        .client
        .response_curve
        .as_ref()
        .filter(|rc| rc.node_id == node.id && rc.freqs_hz.len() >= 4)
    {
        for (&f, &db) in rc.freqs_hz.iter().zip(rc.mags_db.iter()) {
            if (MIN_FREQ..=MAX_FREQ).contains(&f) {
                pts.push([freq_to_x_pad(f, EQ_PAD, inner_w), map_db_y(db)]);
            }
        }
    }

    if pts.len() >= 2 {
        sh = sh.stroke(pts, 2.0, curve_col);
    }

    let mut plot_box = el()
        .w_full()
        .h(plot_h)
        .clip_rounded(theme.skin.plot.radius)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let mw = r[2].max(240.0);

            if (s.dynamic_widths.get("freq_resp").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("freq_resp".to_string(), mw);
            } else {
                tx.live_only();
            }
        })
        .child(canvas(sh).absolute(0.0, 0.0).size(plot_w, plot_h));
    plot_box = apply_control_box(plot_box, &theme.skin.plot, None);

    if is_simple_cab {
        let range = tr_args("effects.db", &[("max", &db_max), ("min", &db_min)]);
        let card = plot_card(
            theme,
            tr("common.cabinetResponse"),
            Some(range_text(theme, &range)),
            plot_box,
        );
        let tools = crate::ui::custom_effects::build_simple_cab_tools(s, node, info, theme);
        return col().w_full().gap(8.0).child(card).child(tools);
    }

    let range = tr_args("pickup.db", &[("max", &db_max)]);
    plot_card(
        theme,
        tr("common.pickupConversion"),
        Some(range_text(theme, &range)),
        plot_box,
    )
}

/// An inset card with a small title, and what stands at its other end (`.eq-visualizer`).
pub(crate) fn plot_card(theme: &Theme, title: &str, right: Option<El>, body: El) -> El {
    let header = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .child(
            text(title.to_uppercase())
                .font(theme.control_text_style(&theme.skin.card_title))
                .color(argb(theme.skin.card_title.colour)),
        )
        .child(spacer())
        .children(right);
    let card = col()
        .w_full()
        .padding(theme.skin.card_padding.max(10.0))
        .gap(6.0)
        .child(header)
        .child(body);
    apply_control_box(card, &theme.skin.card, None)
}

/// Levels up a plot of this height: `range` dB at its top, as far under 0 at its foot.
#[derive(Clone, Copy)]
pub(crate) struct DbAxis {
    pub height: f32,
    pub range: f64,
}

impl DbAxis {
    pub fn inner(self) -> f32 {
        self.height - EQ_PAD * 2.0
    }

    pub fn y(self, db: f64) -> f32 {
        EQ_PAD + ((self.range - db.clamp(-self.range, self.range)) / (2.0 * self.range)) as f32 * self.inner()
    }

    pub fn db(self, y: f32) -> f64 {
        let down = f64::from((y - EQ_PAD) / self.inner()).clamp(0.0, 1.0);
        self.range - down * 2.0 * self.range
    }
}

/// The values by a handle while it is dragged.
pub(crate) fn drag_tip(theme: &Theme, tip: &str, x: f32, y: f32, plot_w: f32) -> El {
    let width = (tip.len() as f32 * 6.2 + 14.0).max(60.0);
    let left = (x - width * 0.5).clamp(4.0, (plot_w - width - 4.0).max(4.0));
    let top = if y > 32.0 { y - 30.0 } else { y + 14.0 };
    el().absolute(left, top)
        .px(7.0)
        .py(3.0)
        .radius(4.0)
        .fill(argb(0xDD10131A))
        .border(1.0, set_alpha(theme.text(), 0.25))
        .child(text(tip).font(theme.ui_font(9.5, 600.0)).color(Color::WHITE))
}

/// The ring round the handle of the band last tapped, or the one whose controls show.
pub(crate) fn picked_ring(x: f32, y: f32, colour: rune::Color) -> El {
    el().absolute(x - 12.0, y - 12.0)
        .size(24.0, 24.0)
        .radius(12.0)
        .border(1.5, colour)
}

pub(crate) fn draw_dashed_h_line(mut sh: Shape, x0: f32, x1: f32, y: f32, col: rune::Color) -> Shape {
    let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let mut x = lo;

    while x < hi {
        let end = (x + 3.0).min(hi);
        sh = sh.line([x, y], [end, y], 1.5, LineCap::Butt, col);
        x += 6.0;
    }

    sh
}

/// A response over its grid, with another one dashed behind it (`drawResponsePlot`).
pub(crate) fn response_shape(
    theme: &Theme,
    size: [f32; 2],
    range_db: (f64, f64),
    freqs: &[f64],
    curve: &[f64],
    reference: Option<&[f64]>,
) -> Shape {
    let [w, h] = size;
    let (inner_w, inner_h) = (w - EQ_PAD * 2.0, h - EQ_PAD * 2.0);
    let (min, max) = range_db;
    let to_y = |db: f64| EQ_PAD + ((max - db.clamp(min, max)) / (max - min)) as f32 * inner_h;
    let grid = theme.plot_grid();
    let mut sh = Shape::new().view_box(w, h);

    for step in (min / 12.0).ceil() as i32..=(max / 12.0).floor() as i32 {
        let y = to_y(f64::from(step) * 12.0);
        sh = sh.line([EQ_PAD, y], [w - EQ_PAD, y], 1.0, LineCap::Butt, grid);
    }

    for f in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0,
    ] {
        let x = freq_to_x_pad(f, EQ_PAD, inner_w);
        sh = sh.line([x, EQ_PAD], [x, h - EQ_PAD], 1.0, LineCap::Butt, grid);
    }

    let points = |values: &[f64]| -> Vec<[f32; 2]> {
        freqs
            .iter()
            .zip(values)
            .filter(|(f, db)| (MIN_FREQ..=MAX_FREQ).contains(*f) && db.is_finite())
            .map(|(&f, &db)| [freq_to_x_pad(f, EQ_PAD, inner_w), to_y(db)])
            .collect()
    };

    if let Some(reference) = reference.map(points).filter(|p| p.len() > 1) {
        let dashes = rune::StrokeStyle::new().with_dash_array([4.0, 3.0]);
        sh = sh.stroke_styled(reference, false, 1.0, dashes, theme.plot_spectrum_line());
    }

    let curve = points(curve);

    if curve.len() > 1 {
        sh = sh.stroke(curve, 2.0, theme.plot_curve());
    }

    sh
}

pub(crate) fn range_text(theme: &Theme, range: &str) -> El {
    text(range)
        .font(theme.control_text_style(&theme.skin.card_range))
        .color(argb(theme.skin.card_range.colour))
}

/// The live spectrum behind a plot (`drawSpectrum` in `core/ui/ts/eqPlot.ts`): its top edge, and
/// the shading under it when a theme is given. `area` is the plot's left, top, width and height.
pub(crate) fn draw_spectrum(
    mut sh: Shape,
    freqs: &[f64],
    bins: &[f64],
    to_x: &dyn Fn(f64) -> f32,
    area: [f32; 4],
    shade: Option<&Theme>,
    line: rune::Color,
) -> Shape {
    const FLOOR_DB: f64 = -90.0;
    const CEILING_DB: f64 = -6.0;
    const STEPS: usize = 6;

    if bins.len() < 2 || freqs.len() != bins.len() {
        return sh;
    }

    let [left, top, width, height] = area;
    let bottom = top + height;
    let points: Vec<[f32; 2]> = freqs
        .iter()
        .zip(bins)
        .map(|(&hz, &db)| {
            let level = ((db - FLOOR_DB) / (CEILING_DB - FLOOR_DB)).clamp(0.0, 1.0) as f32;
            [to_x(hz).clamp(left, left + width), bottom - level * height]
        })
        .collect();

    if let Some(theme) = shade {
        let (from, to) = (theme.plot_spectrum_top(), argb(theme.t().eq_curve_spectrum_fill_bottom));

        for step in 0..STEPS {
            let at = |s: usize| top + height * s as f32 / STEPS as f32;
            let (y0, y1) = (at(step), at(step + 1));

            if points.iter().all(|p| p[1] >= y1) {
                continue;
            }

            let mut slice: Vec<[f32; 2]> = points.iter().map(|p| [p[0], p[1].clamp(y0, y1)]).collect();
            slice.push([points[points.len() - 1][0], y1]);
            slice.push([points[0][0], y1]);
            sh = sh.fill_crisp(slice, mix(from, to, (step as f32 + 0.5) / STEPS as f32));
        }
    }

    sh.stroke(points, 1.0, line)
}

pub(crate) fn parse_hz_from_label(name: &str) -> Option<f64> {
    let clean = name.trim().to_lowercase();

    if let Some(num) = clean.strip_suffix("khz") {
        return num.trim().parse::<f64>().ok().map(|v| v * 1000.0);
    }

    if let Some(num) = clean.strip_suffix("hz") {
        return num.trim().parse::<f64>().ok();
    }

    if let Some(num) = clean.strip_suffix('k') {
        return num.trim().parse::<f64>().ok().map(|v| v * 1000.0);
    }

    clean.parse::<f64>().ok().filter(|&v| (20.0..=20_000.0).contains(&v))
}

//! The EQ curve with its handles (`eqCurve.ts`): one plot for the Global EQ, the backing track's EQ
//! and an EQ in the signal path. A handle per band moves its frequency and gain. The band last
//! tapped is ringed and has a pair of handles for its Q; until one is tapped there are none.

use crate::app_state::{AppState, EqDragState, EqHandleKind};
use crate::eq_bands::{BAND_COLORS, BandKind, EQ_BANDS, band_db, band_kind};
use crate::i18n::tr;
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb, set_alpha};
use crate::ui::eq_panel::{EqTarget, node_band_count, pick_band, picked_band, tapped_band};
use crate::ui::plots::{
    EQ_PAD, MAX_FREQ, MIN_FREQ, build_log_axis_row, draw_spectrum, freq_to_x_pad, parse_hz_from_label, plot_card,
    range_text,
};
use rune::{Color, Cursor, Drag, El, LineCap, Phase, Shape, Tx, canvas, col, el, text};

const PLOT_H: f32 = 140.0;
const INNER_H: f32 = PLOT_H - EQ_PAD * 2.0;
/// Wider than the ±12 dB a band moves by, so its handle stays inside the plot (`eqPlot.ts`).
const RANGE_DB: f64 = 18.0;
const SAMPLES: usize = 160;
const HANDLE: f32 = 16.0;
const WING: f32 = 10.0;

/// One band as the plot draws it.
#[derive(Clone)]
struct PlotBand {
    label: &'static str,
    kind: BandKind,
    /// None where the effect fixes the band's frequency.
    freq_key: Option<&'static str>,
    gain_key: &'static str,
    q_key: Option<&'static str>,
    freq: f64,
    gain: f64,
    q: f64,
    freq_range: (f64, f64),
    gain_range: (f64, f64),
    q_range: (f64, f64),
    default_freq: f64,
    default_q: f64,
}

impl PlotBand {
    /// What the band adds to the curve at `freq_hz`.
    fn db_at(&self, freq_hz: f64) -> f64 {
        band_db(freq_hz, self.freq, self.gain, self.q, self.kind)
    }

    /// Whether it changes the sound: a cut and a notch always do.
    fn shapes(&self) -> bool {
        !self.kind.has_gain() || self.gain.abs() >= 0.05
    }
}

/// The EQ a plot edits, by where its settings are.
#[derive(Clone)]
enum EqOwner {
    Dialog(EqTarget),
    Node(String),
}

impl EqOwner {
    /// What the picked bands and the plot's width are kept under.
    fn key(&self) -> &str {
        match self {
            Self::Dialog(target) => target.key_prefix(),
            Self::Node(id) => id,
        }
    }

    fn set_freq_and_gain(&self, s: &mut AppState, idx: usize, band: &PlotBand, freq: f64, gain: f64) {
        match self {
            Self::Dialog(target) if band.kind.has_gain() => target.set_freq_and_gain(s, idx, freq, gain),
            Self::Dialog(target) => target.set_freq(s, idx, freq),
            Self::Node(id) => {
                if let Some(key) = band.freq_key {
                    s.proto.set_node_param(&mut s.client, id, key, freq);
                }

                if band.kind.has_gain() {
                    s.proto.set_node_param(&mut s.client, id, band.gain_key, gain);
                }

                s.request_response_if_needed();
            }
        }
    }

    fn set_q(&self, s: &mut AppState, idx: usize, band: &PlotBand, q: f64) {
        match (self, band.q_key) {
            (Self::Dialog(target), _) => target.set_q(s, idx, q),
            (Self::Node(id), Some(key)) => {
                s.proto.set_node_param(&mut s.client, id, key, q);
                s.request_response_if_needed();
            }
            (Self::Node(_), None) => {}
        }
    }

    /// The band's Q now, which a wheel turn moves on from before the plot is drawn again.
    fn q(&self, s: &AppState, idx: usize, band: &PlotBand) -> f64 {
        match self {
            Self::Dialog(target) => target.band(s, idx).q,
            Self::Node(id) => s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(id))
                .zip(band.q_key)
                .map_or(band.q, |(node, key)| node.param(key, band.default_q)),
        }
    }

    fn reset(&self, s: &mut AppState, idx: usize, band: &PlotBand) {
        match self {
            Self::Dialog(target) => target.reset_band(s, idx),
            Self::Node(id) => {
                s.proto.set_node_param(&mut s.client, id, band.gain_key, 0.0);

                if let Some(key) = band.freq_key {
                    s.proto.set_node_param(&mut s.client, id, key, band.default_freq);
                }

                self.set_q(s, idx, band, band.default_q);
                s.request_response_if_needed();
            }
        }
    }

    /// What a drag is divided by: the signal path's panel can be drawn zoomed, a dialog is not.
    fn zoom(&self, s: &AppState) -> f32 {
        match self {
            Self::Dialog(_) => 1.0,
            Self::Node(_) => s.stage_zoom.drawn(),
        }
    }
}

fn dialog_bands(s: &AppState, target: EqTarget) -> Vec<PlotBand> {
    (0..target.band_count(s))
        .map(|idx| {
            let spec = &EQ_BANDS[idx];
            let band = target.band(s, idx);
            let kind = band_kind(idx, band.type_value);
            PlotBand {
                label: spec.short_label,
                kind,
                freq_key: Some(spec.freq_key),
                gain_key: spec.gain_key,
                q_key: Some(spec.q_key),
                freq: band.freq_hz,
                // A cut's and a notch's gain is not heard, and its handle stays on 0 dB.
                gain: if kind.has_gain() { band.gain_db } else { 0.0 },
                q: band.q,
                freq_range: (spec.fmin, spec.fmax),
                gain_range: (-12.0, 12.0),
                q_range: (0.1, 10.0),
                default_freq: spec.fdef,
                default_q: spec.qdef,
            }
        })
        .collect()
}

/// The bands of an EQ in the signal path: the parametric EQ's, or those another EQ names as it does.
fn node_bands(info: &EffectTypeInfo, node: &GraphNode) -> Vec<PlotBand> {
    let make = |label, freq_key, gain_key, q_key: Option<&'static str>, freq: f64, q: f64, kind: BandKind| {
        let param = |key: &str| info.find_param(key);
        let range = |key: &str, other| param(key).map_or(other, |p| (p.min_value, p.max_value));
        let q_key = q_key.filter(|k| param(k).is_some());
        let default_freq = param(freq_key).map_or(freq, |p| p.default_value);
        let default_q = q_key.and_then(param).map_or(q, |p| p.default_value);
        PlotBand {
            label,
            kind,
            freq_key: param(freq_key).map(|_| freq_key),
            gain_key,
            q_key,
            freq: node.param(freq_key, default_freq),
            gain: if kind.has_gain() {
                node.param(gain_key, 0.0)
            } else {
                0.0
            },
            q: q_key.map_or(default_q, |k| node.param(k, default_q)),
            freq_range: range(freq_key, (MIN_FREQ, MAX_FREQ)),
            gain_range: range(gain_key, (-RANGE_DB, RANGE_DB)),
            q_range: q_key.map_or((0.1, 10.0), |k| range(k, (0.1, 10.0))),
            default_freq,
            default_q,
        }
    };

    if let Some(count) = node_band_count(node) {
        return EQ_BANDS[..count]
            .iter()
            .enumerate()
            .map(|(idx, b)| {
                let kind = band_kind(idx, b.type_key.map_or(0.0, |k| node.param(k, 0.0)));
                make(
                    b.short_label,
                    b.freq_key,
                    b.gain_key,
                    Some(b.q_key),
                    b.fdef,
                    b.qdef,
                    kind,
                )
            })
            .collect();
    }

    let candidates = [
        (
            "L",
            "lowFreq",
            "lowGain",
            Some("lowQ"),
            100.0,
            0.707,
            BandKind::LowShelf,
        ),
        (
            "LM",
            "lowMidFreq",
            "lowMidGain",
            Some("lowMidQ"),
            400.0,
            1.0,
            BandKind::Bell,
        ),
        (
            "HM",
            "highMidFreq",
            "highMidGain",
            Some("highMidQ"),
            2000.0,
            1.0,
            BandKind::Bell,
        ),
        (
            "H",
            "highFreq",
            "highGain",
            Some("highQ"),
            6000.0,
            0.707,
            BandKind::HighShelf,
        ),
        (
            "B1",
            "band1Freq",
            "band1Gain",
            Some("band1Q"),
            120.0,
            1.0,
            BandKind::LowShelf,
        ),
        (
            "B2",
            "band2Freq",
            "band2Gain",
            Some("band2Q"),
            500.0,
            1.0,
            BandKind::Bell,
        ),
        (
            "B3",
            "band3Freq",
            "band3Gain",
            Some("band3Q"),
            2000.0,
            1.0,
            BandKind::Bell,
        ),
        (
            "B4",
            "band4Freq",
            "band4Gain",
            Some("band4Q"),
            6000.0,
            1.0,
            BandKind::HighShelf,
        ),
    ];

    candidates
        .into_iter()
        .filter(|(_, _, gain_key, ..)| info.find_param(gain_key).is_some())
        .map(|(label, freq_key, gain_key, q_key, freq, q, kind)| make(label, freq_key, gain_key, q_key, freq, q, kind))
        .collect()
}

/// The Global EQ's curve, or the backing track's.
pub fn build_dialog_eq_plot(s: &AppState, theme: &Theme, target: EqTarget) -> El {
    let bands = dialog_bands(s, target);
    let db_at = |hz: f64| bands.iter().map(|b| b.db_at(hz)).sum();
    // The live spectrum is the Global EQ's own; the backing track has none.
    let spectrum = target == EqTarget::Global;
    build_plot(
        s,
        theme,
        EqOwner::Dialog(target),
        &bands,
        sampled(db_at),
        None,
        spectrum,
    )
}

/// The curve of an EQ in the signal path: the engine's own once it has answered for this node.
pub fn build_node_eq_plot(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let bands = node_bands(info, node);
    let engine = s
        .client
        .response_curve
        .as_ref()
        .filter(|rc| rc.node_id == node.id && rc.freqs_hz.len() >= 8);
    let on_curve = |mags: &[f64]| -> Curve {
        let freqs = engine.map_or(&[][..], |rc| &rc.freqs_hz);
        freqs.iter().copied().zip(mags.iter().copied()).collect()
    };

    let curve = match engine {
        Some(rc) => on_curve(&rc.mags_db),
        None if bands.is_empty() => sampled(|hz| fixed_bands_db(info, node, hz)),
        None => sampled(|hz| bands.iter().map(|b| b.db_at(hz)).sum()),
    };

    let shading = engine.map(|rc| {
        let whole = |mags: &&Vec<f64>| mags.len() == rc.freqs_hz.len();
        s.client
            .response_bands_db
            .iter()
            .filter(whole)
            .map(|m| on_curve(m))
            .collect()
    });
    build_plot(s, theme, EqOwner::Node(node.id.clone()), &bands, curve, shading, true)
}

/// Frequency and level, from low to high.
type Curve = Vec<(f64, f64)>;

fn sampled(db_at: impl Fn(f64) -> f64) -> Curve {
    (0..SAMPLES)
        .map(|i| {
            let hz = MIN_FREQ * (MAX_FREQ / MIN_FREQ).powf(i as f64 / (SAMPLES - 1) as f64);
            (hz, db_at(hz))
        })
        .collect()
}

/// An EQ whose bands are only gains, each named for its frequency.
fn fixed_bands_db(info: &EffectTypeInfo, node: &GraphNode, hz: f64) -> f64 {
    info.parameters
        .iter()
        .filter(|p| p.unit == "dB")
        .filter_map(|p| Some((p, parse_hz_from_label(&p.name)?)))
        .map(|(p, fc)| band_db(hz, fc, node.param(&p.key, p.default_value), 1.8, BandKind::Bell))
        .sum()
}

fn band_colour(idx: usize) -> Color {
    argb(BAND_COLORS[idx % BAND_COLORS.len()])
}

fn width_key(owner: &EqOwner) -> String {
    match owner {
        EqOwner::Dialog(target) => format!("eq-plot/{}", target.key_prefix()),
        EqOwner::Node(_) => "eq-plot/node".to_string(),
    }
}

/// `shading` is each band's own part of the curve where the engine gave it, else it is worked out here.
fn build_plot(
    s: &AppState,
    theme: &Theme,
    owner: EqOwner,
    bands: &[PlotBand],
    curve: Curve,
    shading: Option<Vec<Curve>>,
    spectrum: bool,
) -> El {
    let key = owner.key().to_string();
    let width_key = width_key(&owner);
    let plot_w = s
        .dynamic_widths
        .get(&width_key)
        .copied()
        .unwrap_or(match owner {
            EqOwner::Dialog(EqTarget::Global) => s.dialog_w(920.0) - 60.0,
            EqOwner::Dialog(EqTarget::Practice) => s.fit_w(920.0) - 60.0,
            EqOwner::Node(_) => 560.0,
        })
        .max(160.0);
    let inner_w = (plot_w - EQ_PAD * 2.0).max(40.0);
    let tapped = tapped_band(s, &key, bands.len());
    // With too many bands to show all their controls one always shows, tapped or not.
    let ringed = picked_band(s, &key, bands.len()).or(tapped);
    let to_x = |hz: f64| freq_to_x_pad(hz, EQ_PAD, inner_w);
    let points = |curve: &Curve| -> Vec<[f32; 2]> {
        curve
            .iter()
            .filter(|(hz, _)| (MIN_FREQ..=MAX_FREQ).contains(hz))
            .map(|&(hz, db)| [to_x(hz), db_to_y(db)])
            .collect()
    };

    let grid = theme.plot_grid();
    let zero_y = db_to_y(0.0);
    let mut sh = Shape::new().view_box(plot_w, PLOT_H);

    for hz in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0,
    ] {
        let x = to_x(hz);
        sh = sh.line([x, EQ_PAD], [x, PLOT_H - EQ_PAD], 1.0, LineCap::Butt, grid);
    }

    for db in [-18.0, -9.0, 0.0, 9.0, 18.0] {
        let y = db_to_y(db);
        sh = sh.line([EQ_PAD, y], [plot_w - EQ_PAD, y], 1.0, LineCap::Butt, grid);
    }

    if spectrum {
        sh = draw_spectrum(
            sh,
            &s.client.spectrum_freqs,
            &s.client.spectrum_bins,
            &to_x,
            [EQ_PAD, EQ_PAD, inner_w, INNER_H],
            Some(theme),
            theme.plot_spectrum_line(),
        );
    }

    for (idx, band) in bands.iter().enumerate().filter(|(_, b)| b.shapes()) {
        let own = match &shading {
            Some(curves) => curves.get(idx).map(points).unwrap_or_default(),
            None => points(&sampled(|hz| band.db_at(hz))),
        };

        if let (Some(first), Some(last)) = (own.first(), own.last()) {
            let mut area = own.clone();
            area.extend([[last[0], zero_y], [first[0], zero_y]]);
            sh = sh.fill(area, set_alpha(band_colour(idx), 0.08));
            sh = sh.stroke(own, 1.0, set_alpha(band_colour(idx), 0.25));
        }
    }

    let line = points(&curve);

    if line.len() >= 2 {
        sh = sh.stroke(line, 2.0, theme.plot_curve());
    }

    // The tapped band's Q, dashed out from its handle to the pair that sets it.
    let wings = tapped.and_then(|idx| Some((idx, bands.get(idx).filter(|b| b.q_key.is_some())?)));

    if let Some((idx, band)) = wings {
        let (lo, hi) = q_wing_freqs(band.freq, band.q);
        let colour = set_alpha(band_colour(idx), 0.38);
        sh = draw_dashed_h_line(sh, to_x(lo), to_x(hi), db_to_y(band.gain), colour);
    }

    let mut plot = el()
        .key(format!("eq-plot/{key}"))
        .w_full()
        .h(PLOT_H)
        .clip_rounded(theme.skin.plot.radius)
        .on_layout_tx(move |s: &mut AppState, r, tx| {
            let w = r[2].max(160.0);

            if (s.dynamic_widths.get(&width_key).copied().unwrap_or(0.0) - w).abs() > 0.5 {
                s.dynamic_widths.insert(width_key.clone(), w);
            } else {
                tx.live_only();
            }
        })
        .child(canvas(sh).size(plot_w, PLOT_H).absolute(0.0, 0.0));
    plot = apply_control_box(plot, &theme.skin.plot, None);
    let at = PlotAt { owner, plot_w, inner_w };

    // Under the handles, so a band's own stays on top when its Q is very narrow.
    if let Some((idx, band)) = wings {
        plot = plot
            .child(q_handle(s, theme, &at, idx, band, false))
            .child(q_handle(s, theme, &at, idx, band, true));
    }

    for (idx, band) in bands.iter().enumerate() {
        plot = plot
            .children((ringed == Some(idx)).then(|| picked_ring(to_x(band.freq), db_to_y(band.gain), band_colour(idx))))
            .child(band_handle(s, theme, &at, idx, band));
    }

    // Whichever EQ is being dragged: the dialog can be over the signal path's own plot.
    if let Some(drag) = s.eq_drag_state.as_ref().filter(|d| d.eq == key)
        && let Some(band) = bands.get(drag.band_idx)
    {
        plot = plot.child(drag_tip(
            theme,
            &drag.tooltip,
            to_x(band.freq),
            db_to_y(band.gain),
            plot_w,
        ));
    }

    plot_card(
        theme,
        tr("common.eqCurve"),
        Some(range_text(theme, tr("effects.18Db"))),
        col()
            .w_full()
            .gap(4.0)
            .child(plot)
            .child(build_log_axis_row(plot_w, EQ_PAD, theme)),
    )
}

/// Where a handle is put, and what it changes.
struct PlotAt {
    owner: EqOwner,
    plot_w: f32,
    inner_w: f32,
}

impl PlotAt {
    fn place(&self, handle: El, x: f32, y: f32, size: f32) -> El {
        handle.size(size, size).absolute(
            (x - size * 0.5).clamp(0.0, self.plot_w - size),
            (y - size * 0.5).clamp(0.0, PLOT_H - size),
        )
    }
}

fn dragging(s: &AppState, at: &PlotAt, idx: usize, kind: EqHandleKind) -> bool {
    s.eq_drag_state
        .as_ref()
        .is_some_and(|d| d.eq == at.owner.key() && d.band_idx == idx && d.kind == kind)
}

/// One of the tapped band's pair of squares, dragged to set its Q; a double click puts it back.
fn q_handle(s: &AppState, theme: &Theme, at: &PlotAt, idx: usize, band: &PlotBand, right: bool) -> El {
    let kind = if right {
        EqHandleKind::QRight
    } else {
        EqHandleKind::QLeft
    };
    let (lo, hi) = q_wing_freqs(band.freq, band.q);
    let (x, y) = (
        freq_to_x_pad(if right { hi } else { lo }, EQ_PAD, at.inner_w),
        db_to_y(band.gain),
    );
    let dragged = dragging(s, at, idx, kind);
    let (owner, band, plot_w, inner_w) = (at.owner.clone(), band.clone(), at.plot_w, at.inner_w);
    let handle = el()
        .key(format!("eq-q/{}/{idx}/{}", owner.key(), if right { "r" } else { "l" }))
        .radius(2.0)
        .fill(set_alpha(band_colour(idx), if dragged { 0.7 } else { 0.38 }))
        .border(if dragged { 2.0 } else { 1.5 }, theme.plot_handle_stroke())
        .cursor(Cursor::ResizeEw)
        .on_drag(
            move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
                Phase::Down if drag.clicks >= 2 => {
                    owner.set_q(s, idx, &band, band.default_q);
                    s.eq_drag_state = None;
                }
                Phase::Down => {
                    s.eq_drag_state = Some(EqDragState {
                        eq: owner.key().to_string(),
                        band_idx: idx,
                        kind,
                        start_x: x,
                        start_y: y,
                        moved: false,
                        tooltip: format!("Q: {:.1}", band.q),
                    });
                }
                Phase::Move => {
                    let Some((from, _)) = drag_start(s, drag) else {
                        return;
                    };
                    let to = (from + drag.dx / owner.zoom(s)).clamp(EQ_PAD, plot_w - EQ_PAD);
                    let q = q_from_wing_freq(band.freq, x_to_freq(to, inner_w), right, band.q_range.0, band.q_range.1);
                    owner.set_q(s, idx, &band, q);

                    if let Some(d) = &mut s.eq_drag_state {
                        d.tooltip = format!("Q: {q:.1}");
                    }
                }
                Phase::Up => s.eq_drag_state = None,
            },
        );
    at.place(handle, x, y, if dragged { WING + 2.0 } else { WING })
}

/// Where the handle being dragged started, once the pointer has gone further than a tap wobbles.
fn drag_start(s: &mut AppState, drag: &Drag) -> Option<(f32, f32)> {
    const TAP_WOBBLE: f32 = 3.0;
    let d = s.eq_drag_state.as_mut()?;
    d.moved |= drag.dx.hypot(drag.dy) >= TAP_WOBBLE;
    d.moved.then_some((d.start_x, d.start_y))
}

/// A band's own handle: a tap picks the band, a drag moves it, the wheel turns its Q and a double
/// click puts it back.
fn band_handle(s: &AppState, theme: &Theme, at: &PlotAt, idx: usize, band: &PlotBand) -> El {
    let (x, y) = (freq_to_x_pad(band.freq, EQ_PAD, at.inner_w), db_to_y(band.gain));
    let dragged = dragging(s, at, idx, EqHandleKind::Main);
    let size = if dragged { HANDLE + 4.0 } else { HANDLE };
    let (owner, moved, plot_w, inner_w) = (at.owner.clone(), band.clone(), at.plot_w, at.inner_w);
    let mut handle = el()
        .key(format!("eq-handle/{}/{idx}", owner.key()))
        .radius(size * 0.5)
        .center()
        .fill(band_colour(idx))
        .border(if dragged { 2.0 } else { 1.5 }, theme.plot_handle_stroke())
        .cursor(Cursor::Grab)
        .on_drag(
            move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
                Phase::Down => {
                    pick_band(s, owner.key(), idx);

                    if drag.clicks >= 2 {
                        owner.reset(s, idx, &moved);
                        s.eq_drag_state = None;
                        return;
                    }

                    s.eq_drag_state = Some(EqDragState {
                        eq: owner.key().to_string(),
                        band_idx: idx,
                        kind: EqHandleKind::Main,
                        start_x: x,
                        start_y: y,
                        moved: false,
                        tooltip: band_tip(moved.label, moved.kind, moved.freq, moved.gain),
                    });
                }
                Phase::Move => {
                    let Some((from_x, from_y)) = drag_start(s, drag) else {
                        return;
                    };
                    let zoom = owner.zoom(s);
                    let freq = if moved.freq_key.is_some() {
                        let to = (from_x + drag.dx / zoom).clamp(EQ_PAD, plot_w - EQ_PAD);
                        let (min, max) = moved.freq_range;
                        x_to_freq(to, inner_w).clamp(min, max).round()
                    } else {
                        moved.freq
                    };
                    let gain = if moved.kind.has_gain() {
                        let (min, max) = moved.gain_range;
                        let db = y_to_db(from_y + drag.dy / zoom).clamp(min, max);

                        // Easy to leave at 0 dB.
                        if db.abs() < 0.3 {
                            0.0
                        } else {
                            (db * 10.0).round() / 10.0
                        }
                    } else {
                        0.0
                    };
                    owner.set_freq_and_gain(s, idx, &moved, freq, gain);

                    if let Some(d) = &mut s.eq_drag_state {
                        d.tooltip = band_tip(moved.label, moved.kind, freq, gain);
                    }
                }
                Phase::Up => s.eq_drag_state = None,
            },
        )
        .child(text(band.label).font(theme.ui_font(7.5, 700.0)).color(argb(0xFF10131A)));

    if band.q_key.is_some() {
        let (owner, turned) = (at.owner.clone(), band.clone());
        handle = handle.on_wheel(move |s: &mut AppState, wheel, _tx| {
            if wheel.dy == 0.0 {
                return false;
            }

            let step = if wheel.dy > 0.0 { 1.12 } else { 1.0 / 1.12 };
            let (min, max) = turned.q_range;
            // To 0.01: at 0.1 a step from 0.4 (to 0.448 or 0.357) rounds back to 0.4.
            let q = ((owner.q(s, idx, &turned) * step).clamp(min, max) * 100.0).round() / 100.0;
            owner.set_q(s, idx, &turned, q);
            true
        });
    }

    at.place(handle, x, y, size)
}

/// The values by a handle while it is dragged.
fn drag_tip(theme: &Theme, tip: &str, x: f32, y: f32, plot_w: f32) -> El {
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

fn db_to_y(db: f64) -> f32 {
    EQ_PAD + ((RANGE_DB - db.clamp(-RANGE_DB, RANGE_DB)) / (2.0 * RANGE_DB)) as f32 * INNER_H
}

fn y_to_db(y: f32) -> f64 {
    let down = f64::from((y - EQ_PAD) / INNER_H).clamp(0.0, 1.0);
    RANGE_DB - down * 2.0 * RANGE_DB
}

fn x_to_freq(x: f32, inner_w: f32) -> f64 {
    let along = f64::from((x - EQ_PAD) / inner_w.max(1.0)).clamp(0.0, 1.0);
    MIN_FREQ * (MAX_FREQ / MIN_FREQ).powf(along)
}

/// The ring round the handle of the band last tapped, or the one whose controls show.
fn picked_ring(x: f32, y: f32, colour: rune::Color) -> El {
    el().absolute(x - 12.0, y - 12.0)
        .size(24.0, 24.0)
        .radius(12.0)
        .border(1.5, colour)
}

/// What the tip by a dragged handle says.
fn band_tip(label: &str, kind: BandKind, freq_hz: f64, gain_db: f64) -> String {
    if kind.has_gain() {
        format!("{label}: {freq_hz:.0} Hz  {gain_db:+.1} dB")
    } else {
        format!("{label}: {freq_hz:.0} Hz")
    }
}

fn q_wing_freqs(fc: f64, q: f64) -> (f64, f64) {
    let q_clamped = q.max(0.1);
    let bw = 2.0 * (1.0 / (2.0 * q_clamped)).asinh() / std::f64::consts::LN_2;
    let half = 2.0_f64.powf(bw * 0.5);
    ((fc / half).max(MIN_FREQ), (fc * half).min(MAX_FREQ))
}

fn q_from_wing_freq(fc: f64, drag_freq: f64, is_right: bool, q_min: f64, q_max: f64) -> f64 {
    let ratio = if is_right {
        (drag_freq / fc.max(1.0)).max(1.05)
    } else {
        (fc / drag_freq.max(1.0)).max(1.05)
    };
    let bw = 2.0 * ratio.log2();
    let q = if bw > 0.001 {
        1.0 / (2.0 * (bw * std::f64::consts::LN_2 * 0.5).sinh())
    } else {
        q_max
    };
    (q.clamp(q_min, q_max) * 10.0).round() / 10.0
}

fn draw_dashed_h_line(mut sh: Shape, x0: f32, x1: f32, y: f32, col: rune::Color) -> Shape {
    let (lo, hi) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let mut x = lo;

    while x < hi {
        let end = (x + 3.0).min(hi);
        sh = sh.line([x, y], [end, y], 1.5, LineCap::Butt, col);
        x += 6.0;
    }

    sh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_q_handle_dragged_to_where_it_is_drawn_leaves_the_q_as_it_was() {
        for q in [0.3, 0.7, 1.0, 4.0] {
            let (lo, hi) = q_wing_freqs(1000.0, q);
            assert_eq!(q_from_wing_freq(1000.0, lo, false, 0.1, 10.0), q);
            assert_eq!(q_from_wing_freq(1000.0, hi, true, 0.1, 10.0), q);
        }
    }

    #[test]
    fn a_place_on_the_plot_reads_back_as_the_value_drawn_there() {
        assert!((y_to_db(db_to_y(-7.5)) + 7.5).abs() < 1e-3);
        assert!((x_to_freq(freq_to_x_pad(440.0, EQ_PAD, 500.0), 500.0) - 440.0).abs() < 0.1);
    }
}

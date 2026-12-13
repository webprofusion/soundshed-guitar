#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb, set_alpha};
use rune::{Cursor, Drag, El, LineCap, Phase, Shape, Tx, canvas, col, el, row, spacer, text};

const MIN_FREQ: f64 = 20.0;
const MAX_FREQ: f64 = 20_000.0;

fn freq_to_x(freq: f64, w: f32) -> f32 {
    let f = freq.clamp(MIN_FREQ, MAX_FREQ);
    let t = (f.ln() - MIN_FREQ.ln()) / (MAX_FREQ.ln() - MIN_FREQ.ln());
    (t as f32) * w
}

fn x_to_freq(x: f32, w: f32) -> f64 {
    let t = (x / w.max(1.0)).clamp(0.0, 1.0) as f64;
    (MIN_FREQ.ln() + t * (MAX_FREQ.ln() - MIN_FREQ.ln())).exp()
}

fn db_to_y(db: f64, range_db: f64, h: f32) -> f32 {
    let norm = ((range_db - db) / (2.0 * range_db)).clamp(0.0, 1.0);
    (norm as f32) * h
}

fn y_to_db(y: f32, range_db: f64, h: f32) -> f64 {
    let norm = (y / h.max(1.0)).clamp(0.0, 1.0) as f64;
    range_db - norm * 2.0 * range_db
}

/// Decides whether the selected node has a dedicated response/transfer visualisation.
pub fn build_effect_visualisation(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
) -> Option<El> {
    let cat = s.assets.presentation.alias_category(&info.category);
    let name_lc = info.name.to_lowercase();

    // 1. Parametric EQ (interactive response curve + draggable band handles)
    if node.node_type.eq_ignore_ascii_case(GUID_PARAMETRIC_EQ)
        || name_lc.contains("parametric")
        || (cat == "eq" && !name_lc.contains("graphic"))
    {
        return Some(build_eq_response_card(s, node, info, theme, true));
    }

    // 2. Graphic EQ (response curve + visual band bars)
    if node.node_type.eq_ignore_ascii_case(GUID_GRAPHIC_EQ) || name_lc.contains("graphic") {
        return Some(build_eq_response_card(s, node, info, theme, false));
    }

    // 3. IR Cabinet / Simple Cab / Pickup Match (frequency response from engine)
    if cat == "cab"
        || node.node_type.eq_ignore_ascii_case(GUID_IR_CAB)
        || node.node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB)
        || name_lc.contains("pickup")
        || s.client
            .response_curve
            .as_ref()
            .is_some_and(|rc| rc.node_id == node.id && !rc.freqs_hz.is_empty())
    {
        return Some(build_frequency_response_card(s, node, info, theme));
    }

    // 4. Dynamics / Compressor / Limiter / Gate transfer curve
    if cat == "dynamics" || name_lc.contains("comp") || name_lc.contains("gate") || name_lc.contains("limiter") {
        return Some(build_dynamics_transfer_card(node, info, theme));
    }

    None
}

struct EqBandSpec {
    label: &'static str,
    freq_key: &'static str,
    gain_key: &'static str,
    q_key: Option<&'static str>,
    default_freq: f64,
    default_q: f64,
    kind: BandKind,
}

#[derive(Clone, Copy)]
enum BandKind {
    LowShelf,
    Peak,
    HighShelf,
}

fn detect_eq_bands(info: &EffectTypeInfo) -> Vec<EqBandSpec> {
    let candidates = [
        ("L", "lowFreq", "lowGain", Some("lowQ"), 100.0, 0.707, BandKind::LowShelf),
        ("LM", "lowMidFreq", "lowMidGain", Some("lowMidQ"), 400.0, 1.0, BandKind::Peak),
        ("HM", "highMidFreq", "highMidGain", Some("highMidQ"), 2000.0, 1.0, BandKind::Peak),
        ("H", "highFreq", "highGain", Some("highQ"), 6000.0, 0.707, BandKind::HighShelf),
        ("B1", "band1Freq", "band1Gain", Some("band1Q"), 120.0, 1.0, BandKind::LowShelf),
        ("B2", "band2Freq", "band2Gain", Some("band2Q"), 500.0, 1.0, BandKind::Peak),
        ("B3", "band3Freq", "band3Gain", Some("band3Q"), 2000.0, 1.0, BandKind::Peak),
        ("B4", "band4Freq", "band4Gain", Some("band4Q"), 6000.0, 1.0, BandKind::HighShelf),
    ];
    let mut found = Vec::new();
    for (label, fk, gk, qk, df, dq, kind) in candidates {
        if info.find_param(gk).is_some() {
            found.push(EqBandSpec {
                label,
                freq_key: fk,
                gain_key: gk,
                q_key: qk.filter(|k| info.find_param(k).is_some()),
                default_freq: info.find_param(fk).map(|p| p.default_value).unwrap_or(df),
                default_q: qk
                    .and_then(|k| info.find_param(k))
                    .map(|p| p.default_value)
                    .unwrap_or(dq),
                kind,
            });
        }
    }
    found
}

/// Evaluates an approximate RBJ peaking/shelving biquad magnitude response in dB at `freq_hz`.
fn eval_band_db(freq_hz: f64, fc: f64, gain_db: f64, q: f64, kind: BandKind) -> f64 {
    if gain_db.abs() < 0.01 {
        return 0.0;
    }
    let ratio = (freq_hz / fc.max(10.0)).max(1e-4);
    let oct = ratio.log2();
    let bw = (1.0 / q.max(0.25)).clamp(0.15, 3.0);
    match kind {
        BandKind::Peak => gain_db / (1.0 + (2.0 * oct / bw).powi(2)),
        BandKind::LowShelf => {
            let s = 1.0 / (1.0 + (oct * 2.4).exp());
            gain_db * s
        }
        BandKind::HighShelf => {
            let s = 1.0 / (1.0 + (-oct * 2.4).exp());
            gain_db * s
        }
    }
}

fn build_eq_response_card(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
    interactive_handles: bool,
) -> El {
    let plot_w = 560.0_f32;
    let plot_h = 136.0_f32;
    let range_db = 18.0_f64;
    let bands = detect_eq_bands(info);

    // Prefer engine response curve if it matches this node and has points; else compute smooth live biquad preview.
    let engine_curve = s
        .client
        .response_curve
        .as_ref()
        .filter(|rc| rc.node_id == node.id && rc.freqs_hz.len() >= 8);

    let samples = 128usize;
    let mut curve_pts: Vec<[f32; 2]> = Vec::with_capacity(samples);
    if let Some(rc) = engine_curve {
        for (&f, &db) in rc.freqs_hz.iter().zip(rc.mags_db.iter()) {
            if f >= MIN_FREQ && f <= MAX_FREQ {
                curve_pts.push([freq_to_x(f, plot_w), db_to_y(db, range_db, plot_h)]);
            }
        }
    } else {
        for i in 0..samples {
            let x = (i as f32 / (samples - 1) as f32) * plot_w;
            let f = x_to_freq(x, plot_w);
            let mut db = 0.0;
            for b in &bands {
                let fc = node.param(b.freq_key, b.default_freq);
                let g = node.param(b.gain_key, 0.0);
                let q = b
                    .q_key
                    .map(|k| node.param(k, b.default_q))
                    .unwrap_or(b.default_q);
                db += eval_band_db(f, fc, g, q, b.kind);
            }
            // Graphic EQ fallback (keys like band31, band62, band125, ...)
            if bands.is_empty() {
                for p in &info.parameters {
                    if p.unit == "dB" {
                        if let Some(fc) = parse_hz_from_label(&p.name) {
                            let g = node.param(&p.key, p.default_value);
                            db += eval_band_db(f, fc, g, 1.8, BandKind::Peak);
                        }
                    }
                }
            }
            curve_pts.push([x, db_to_y(db, range_db, plot_h)]);
        }
    }

    let grid_col = theme.plot_grid();
    let curve_col = theme.plot_curve();
    let zero_y = plot_h * 0.5;

    let mut sh = Shape::new().view_box(plot_w, plot_h);

    // Frequency vertical grid lines
    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        let x = freq_to_x(f, plot_w);
        sh = sh.line([x, 0.0], [x, plot_h], 1.0, LineCap::Butt, grid_col);
    }
    // dB horizontal grid lines
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let y = db_to_y(db, range_db, plot_h);
        let col = if db == 0.0 {
            set_alpha(theme.text_muted(), 0.35)
        } else {
            grid_col
        };
        sh = sh.line([0.0, y], [plot_w, y], 1.0, LineCap::Butt, col);
    }

    // Optional live spectrum backdrop
    if s.client.spectrum_bins.len() >= 8 {
        let n = s.client.spectrum_bins.len();
        let mut spec_poly = Vec::with_capacity(n + 2);
        spec_poly.push([0.0, plot_h]);
        for (i, &db) in s.client.spectrum_bins.iter().enumerate() {
            let x = if let Some(&f) = s.client.spectrum_freqs.get(i) {
                freq_to_x(f, plot_w)
            } else {
                (i as f32 / (n - 1) as f32) * plot_w
            };
            let norm = ((db + 90.0) / 90.0).clamp(0.0, 1.0) as f32;
            spec_poly.push([x, plot_h - norm * plot_h]);
        }
        spec_poly.push([plot_w, plot_h]);
        sh = sh.fill(spec_poly, set_alpha(theme.plot_spectrum_top(), 0.35));
    }

    // Filled curve area to 0 dB centerline + crisp stroked response curve
    if curve_pts.len() >= 2 {
        let mut fill_poly = Vec::with_capacity(curve_pts.len() + 2);
        fill_poly.push([curve_pts[0][0], zero_y]);
        fill_poly.extend_from_slice(&curve_pts);
        fill_poly.push([curve_pts.last().unwrap()[0], zero_y]);
        sh = sh.fill(fill_poly, set_alpha(curve_col, 0.16));
        sh = sh.stroke(curve_pts, 2.2, curve_col);
    }

    let mut plot_box = el()
        .w_full()
        .h(plot_h)
        .clip_rounded(theme.skin.plot.radius)
        .child(canvas(sh).w_full().h(plot_h));
    plot_box = apply_control_box(plot_box, &theme.skin.plot, None);

    // Interactive draggable band handles for Parametric EQ
    if interactive_handles {
        let handle_colors = [0xFF61B4D6, 0xFFF0A24C, 0xFF8C79DB, 0xFF64C2AA];
        for (idx, b) in bands.iter().enumerate() {
            let fc = node.param(b.freq_key, b.default_freq);
            let g = node.param(b.gain_key, 0.0);
            let hx = freq_to_x(fc, plot_w);
            let hy = db_to_y(g, range_db, plot_h);
            let hcol = argb(handle_colors[idx % handle_colors.len()]);
            let nid = node.id.clone();
            let fk = b.freq_key.to_string();
            let gk = b.gain_key.to_string();
            let has_freq = info.find_param(b.freq_key).is_some();
            let f_bounds = info
                .find_param(b.freq_key)
                .map(|p| (p.min_value, p.max_value))
                .unwrap_or((MIN_FREQ, MAX_FREQ));
            let g_bounds = info
                .find_param(b.gain_key)
                .map(|p| (p.min_value, p.max_value))
                .unwrap_or((-range_db, range_db));

            let handle = el()
                .key(format!("eq-handle/{}/{}", node.id, b.gain_key))
                .size(16.0, 16.0)
                .radius(8.0)
                .center()
                .absolute((hx - 8.0).clamp(0.0, plot_w - 16.0), (hy - 8.0).clamp(0.0, plot_h - 16.0))
                .fill(hcol)
                .border(1.5, theme.plot_handle_stroke())
                .shadow(2.0, 6.0, argb(0x66000000))
                .cursor(Cursor::Grab)
                .on_drag(move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| {
                    match drag.phase {
                        Phase::Down => {
                            if drag.clicks >= 2 {
                                s.proto.set_node_param(&mut s.client, &nid, &gk, 0.0);
                                s.request_response_if_needed();
                            }
                            // Snapshot start position so cumulative drag.dx/dy never runs away!
                            s.eq_drag_start = Some((hx, hy));
                        }
                        Phase::Move => {
                            let (sx, sy) = s.eq_drag_start.unwrap_or((hx, hy));
                            if has_freq {
                                let nx = (sx + drag.dx).clamp(0.0, plot_w);
                                let nf = x_to_freq(nx, plot_w).clamp(f_bounds.0, f_bounds.1);
                                s.proto.set_node_param(&mut s.client, &nid, &fk, nf);
                            }
                            let ny = (sy + drag.dy).clamp(0.0, plot_h);
                            let ng = y_to_db(ny, range_db, plot_h).clamp(g_bounds.0, g_bounds.1);
                            s.proto.set_node_param(&mut s.client, &nid, &gk, ng);
                            s.request_response_if_needed();
                        }
                        Phase::Up => {
                            s.eq_drag_start = None;
                        }
                    }
                })
                .child(
                    text(b.label)
                        .font(theme.ui_font(7.5, 700.0))
                        .color(argb(0xFF10131A)),
                );
            plot_box = plot_box.child(handle);
        }
    }

    // Axis labels row under plot
    let axis_row = row()
        .w_full()
        .px(4.0)
        .justify_between()
        .child(text("50Hz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("200Hz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("1kHz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("5kHz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("16kHz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()));

    wrap_plot_card(theme, "FREQUENCY RESPONSE", "±18 dB", plot_box, axis_row)
}

fn build_frequency_response_card(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
) -> El {
    let plot_w = 560.0_f32;
    let plot_h = if node.node_type.eq_ignore_ascii_case(GUID_IR_CAB) {
        86.0_f32
    } else {
        122.0_f32
    };
    let range_db = 24.0_f64;

    let grid_col = theme.plot_grid();
    let curve_col = theme.plot_curve();
    let mut sh = Shape::new().view_box(plot_w, plot_h);

    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        let x = freq_to_x(f, plot_w);
        sh = sh.line([x, 0.0], [x, plot_h], 1.0, LineCap::Butt, grid_col);
    }
    for db in [-12.0, 0.0, 12.0] {
        let y = db_to_y(db, range_db, plot_h);
        sh = sh.line([0.0, y], [plot_w, y], 1.0, LineCap::Butt, grid_col);
    }

    let mut pts: Vec<[f32; 2]> = Vec::new();
    if let Some(rc) = s
        .client
        .response_curve
        .as_ref()
        .filter(|rc| rc.node_id == node.id && rc.freqs_hz.len() >= 4)
    {
        for (&f, &db) in rc.freqs_hz.iter().zip(rc.mags_db.iter()) {
            if f >= MIN_FREQ && f <= MAX_FREQ {
                pts.push([freq_to_x(f, plot_w), db_to_y(db, range_db, plot_h)]);
            }
        }
    } else {
        // Approximate cab bandpass contour while waiting for engine response
        let low_cut = node.param("lowCut", node.param("highPass", 80.0));
        let high_cut = node.param("highCut", node.param("lowPass", 7500.0));
        for i in 0..96 {
            let x = (i as f32 / 95.0) * plot_w;
            let f = x_to_freq(x, plot_w);
            let mut db = 0.0;
            if f < low_cut {
                db -= 18.0 * (low_cut / f).log2();
            }
            if f > high_cut {
                db -= 18.0 * (f / high_cut).log2();
            }
            db += 2.5 * (-((f / 140.0).log2()).powi(2) / 0.4).exp();
            db += 2.0 * (-((f / 2600.0).log2()).powi(2) / 0.6).exp();
            pts.push([x, db_to_y(db, range_db, plot_h)]);
        }
    }

    if pts.len() >= 2 {
        let mut poly = Vec::with_capacity(pts.len() + 2);
        poly.push([pts[0][0], plot_h]);
        poly.extend_from_slice(&pts);
        poly.push([pts.last().unwrap()[0], plot_h]);
        sh = sh.fill(poly, set_alpha(curve_col, 0.16));
        sh = sh.stroke(pts, 2.0, curve_col);
    }

    let mut plot_box = el()
        .w_full()
        .h(plot_h)
        .clip_rounded(theme.skin.plot.radius)
        .child(canvas(sh).w_full().h(plot_h));
    plot_box = apply_control_box(plot_box, &theme.skin.plot, None);

    let axis_row = row()
        .w_full()
        .px(4.0)
        .justify_between()
        .child(text("50Hz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("250Hz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("1kHz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("4kHz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text("16kHz").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()));

    let title = if info.name.to_lowercase().contains("cab") {
        "CABINET RESPONSE"
    } else {
        "FREQUENCY RESPONSE"
    };
    wrap_plot_card(theme, title, "±24 dB", plot_box, axis_row)
}

fn build_dynamics_transfer_card(node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let plot_w = 240.0_f32;
    let plot_h = 112.0_f32;
    let is_gate = info.name.to_lowercase().contains("gate");
    let thresh = node.param("threshold", if is_gate { -55.0 } else { -18.0 });
    let ratio = node.param("ratio", if is_gate { 8.0 } else { 4.0 }).max(1.0);
    let makeup = node.param("makeup", node.param("makeupGain", 0.0));

    let grid_col = theme.plot_grid();
    let curve_col = theme.plot_curve();
    let mut sh = Shape::new().view_box(plot_w, plot_h);

    // Grid + 1:1 unity diagonal
    for frac in [0.25, 0.5, 0.75] {
        sh = sh.line([plot_w * frac, 0.0], [plot_w * frac, plot_h], 1.0, LineCap::Butt, grid_col);
        sh = sh.line([0.0, plot_h * frac], [plot_w, plot_h * frac], 1.0, LineCap::Butt, grid_col);
    }
    sh = sh.line([0.0, plot_h], [plot_w, 0.0], 1.0, LineCap::Butt, set_alpha(theme.text_muted(), 0.3));

    // Compute transfer curve from -80 dB to 0 dB
    let mut pts = Vec::with_capacity(64);
    for i in 0..64 {
        let t = i as f64 / 63.0;
        let in_db = -80.0 + t * 80.0;
        let out_db = if is_gate {
            if in_db < thresh {
                (thresh - (thresh - in_db) * 2.5).max(-80.0)
            } else {
                in_db
            }
        } else if in_db > thresh {
            (thresh + (in_db - thresh) / ratio + makeup).clamp(-80.0, 0.0)
        } else {
            (in_db + makeup).clamp(-80.0, 0.0)
        };
        let x = (t as f32) * plot_w;
        let y = ((1.0 - (out_db + 80.0) / 80.0).clamp(0.0, 1.0) as f32) * plot_h;
        pts.push([x, y]);
    }
    sh = sh.stroke(pts, 2.2, curve_col);

    // Threshold marker
    let tx = (((thresh + 80.0) / 80.0).clamp(0.0, 1.0) as f32) * plot_w;
    sh = sh.line([tx, 0.0], [tx, plot_h], 1.2, LineCap::Butt, set_alpha(theme.accent(), 0.75));

    let mut plot_box = el()
        .w(plot_w)
        .h(plot_h)
        .clip_rounded(theme.skin.plot.radius)
        .child(canvas(sh).size(plot_w, plot_h));
    plot_box = apply_control_box(plot_box, &theme.skin.plot, None);

    let axis = row()
        .w(plot_w)
        .justify_between()
        .child(text("-80 dB").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()))
        .child(text(format!("Thresh {:.0} dB", thresh)).font(theme.ui_font(8.5, 600.0)).color(theme.accent()))
        .child(text("0 dB").font(theme.ui_font(8.5, 500.0)).color(theme.text_muted()));

    wrap_plot_card(
        theme,
        if is_gate { "GATE TRANSFER" } else { "COMPRESSION CURVE" },
        if is_gate { "EXPANDER" } else { "dB IN / OUT" },
        plot_box,
        axis,
    )
}

fn wrap_plot_card(theme: &Theme, title: &str, range: &str, plot_box: El, footer_row: El) -> El {
    let pad = theme.skin.card_padding.max(10.0);
    let mut card = col()
        .w_full()
        .padding(pad)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(title)
                        .font(theme.control_text_style(&theme.skin.card_title))
                        .color(argb(theme.skin.card_title.colour)),
                )
                .child(spacer())
                .child(
                    text(range)
                        .font(theme.control_text_style(&theme.skin.card_range))
                        .color(argb(theme.skin.card_range.colour)),
                ),
        )
        .child(plot_box)
        .child(footer_row);
    card = apply_control_box(card, &theme.skin.card, None);
    card
}

fn parse_hz_from_label(name: &str) -> Option<f64> {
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
    clean.parse::<f64>().ok().filter(|&v| v >= 20.0 && v <= 20_000.0)
}

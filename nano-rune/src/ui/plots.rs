use crate::app_state::{AppState, EqDragState, EqHandleKind};
use crate::i18n::{tr, tr_args};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb, mix, set_alpha};
use rune::{Cursor, Drag, El, LineCap, Phase, Shape, Tx, canvas, col, el, row, spacer, text};

const MIN_FREQ: f64 = 20.0;
const MAX_FREQ: f64 = 20_000.0;
const EQ_PAD: f32 = 8.0;

// Exact WebView band colors (core/ui/ts/eqCurve.ts:127-132)
const EQ_BAND_COLORS: [u32; 4] = [0xFFE8A838, 0xFF7ECF4A, 0xFF4AC8CF, 0xFFCF6AE8];

fn freq_to_x_pad(freq: f64, pad: f32, inner_w: f32) -> f32 {
    let f = freq.clamp(MIN_FREQ, MAX_FREQ);
    let t = (f.ln() - MIN_FREQ.ln()) / (MAX_FREQ.ln() - MIN_FREQ.ln());
    pad + (t as f32) * inner_w
}

fn x_to_freq_pad(x: f32, pad: f32, inner_w: f32) -> f64 {
    let t = ((x - pad) / inner_w.max(1.0)).clamp(0.0, 1.0) as f64;
    (MIN_FREQ.ln() + t * (MAX_FREQ.ln() - MIN_FREQ.ln())).exp()
}

fn db_to_y_pad(db: f64, range_db: f64, pad: f32, inner_h: f32) -> f32 {
    let norm = ((range_db - db.clamp(-range_db, range_db)) / (2.0 * range_db)).clamp(0.0, 1.0);
    pad + (norm as f32) * inner_h
}

fn y_to_db_pad(y: f32, range_db: f64, pad: f32, inner_h: f32) -> f64 {
    let norm = ((y - pad) / inner_h.max(1.0)).clamp(0.0, 1.0) as f64;
    range_db - norm * 2.0 * range_db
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

fn build_log_axis_row(plot_w: f32, pad: f32, theme: &Theme) -> El {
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
        return Some(build_eq_response_card(s, node, info, theme, true));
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
    LowCut,
    HighCut,
}

fn shape_to_low_kind(shape: i32) -> BandKind {
    match shape {
        1 => BandKind::Peak,
        2 => BandKind::LowCut,
        _ => BandKind::LowShelf,
    }
}

fn shape_to_high_kind(shape: i32) -> BandKind {
    match shape {
        1 => BandKind::Peak,
        2 => BandKind::HighCut,
        _ => BandKind::HighShelf,
    }
}

fn detect_eq_bands(info: &EffectTypeInfo) -> Vec<EqBandSpec> {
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
            BandKind::Peak,
        ),
        (
            "HM",
            "highMidFreq",
            "highMidGain",
            Some("highMidQ"),
            2000.0,
            1.0,
            BandKind::Peak,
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
            BandKind::Peak,
        ),
        (
            "B3",
            "band3Freq",
            "band3Gain",
            Some("band3Q"),
            2000.0,
            1.0,
            BandKind::Peak,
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

/// Evaluates an approximate RBJ peaking/shelving/cut biquad magnitude response in dB at `freq_hz`.
fn eval_band_db(freq_hz: f64, fc: f64, gain_db: f64, q: f64, kind: BandKind) -> f64 {
    let ratio = (freq_hz / fc.max(10.0)).max(1e-4);
    let oct = ratio.log2();
    let bw = (1.0 / q.max(0.25)).clamp(0.15, 3.0);

    match kind {
        BandKind::LowCut => {
            if freq_hz >= fc {
                0.0
            } else {
                (12.0 * oct).max(-36.0)
            }
        }
        BandKind::HighCut => {
            if freq_hz <= fc {
                0.0
            } else {
                (-12.0 * oct).max(-36.0)
            }
        }
        BandKind::Peak => {
            if gain_db.abs() < 0.01 {
                return 0.0;
            }

            gain_db / (1.0 + (2.0 * oct / bw).powi(2))
        }
        BandKind::LowShelf => {
            if gain_db.abs() < 0.01 {
                return 0.0;
            }

            let s = 1.0 / (1.0 + (oct * 2.4).exp());
            gain_db * s
        }
        BandKind::HighShelf => {
            if gain_db.abs() < 0.01 {
                return 0.0;
            }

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
    let plot_w = if s.eq_plot_width > 160.0 {
        s.eq_plot_width
    } else {
        560.0
    };
    let plot_h = 140.0_f32;
    let inner_w = (plot_w - EQ_PAD * 2.0).max(40.0);
    let inner_h = (plot_h - EQ_PAD * 2.0).max(40.0);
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
            if (MIN_FREQ..=MAX_FREQ).contains(&f) {
                curve_pts.push([
                    freq_to_x_pad(f, EQ_PAD, inner_w),
                    db_to_y_pad(db, range_db, EQ_PAD, inner_h),
                ]);
            }
        }
    } else {
        for i in 0..samples {
            let x = EQ_PAD + (i as f32 / (samples - 1) as f32) * inner_w;
            let f = x_to_freq_pad(x, EQ_PAD, inner_w);
            let mut db = 0.0;

            for b in &bands {
                let fc = node.param(b.freq_key, b.default_freq);
                let g = node.param(b.gain_key, 0.0);
                let q = b.q_key.map(|k| node.param(k, b.default_q)).unwrap_or(b.default_q);
                let kind = if b.gain_key == "lowGain" && info.find_param("lowShape").is_some() {
                    shape_to_low_kind(node.param("lowShape", 0.0).round() as i32)
                } else if b.gain_key == "highGain" && info.find_param("highShape").is_some() {
                    shape_to_high_kind(node.param("highShape", 0.0).round() as i32)
                } else {
                    b.kind
                };
                db += eval_band_db(f, fc, g, q, kind);
            }

            if bands.is_empty() {
                for p in &info.parameters {
                    if p.unit == "dB"
                        && let Some(fc) = parse_hz_from_label(&p.name)
                    {
                        let g = node.param(&p.key, p.default_value);
                        db += eval_band_db(f, fc, g, 1.8, BandKind::Peak);
                    }
                }
            }

            curve_pts.push([x, db_to_y_pad(db, range_db, EQ_PAD, inner_h)]);
        }
    }

    let grid_col = theme.plot_grid();
    let curve_col = theme.plot_curve();
    let zero_y = db_to_y_pad(0.0, range_db, EQ_PAD, inner_h);

    let mut sh = Shape::new().view_box(plot_w, plot_h);

    // Frequency vertical grid lines
    for f in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0,
    ] {
        let x = freq_to_x_pad(f, EQ_PAD, inner_w);
        sh = sh.line([x, EQ_PAD], [x, plot_h - EQ_PAD], 1.0, LineCap::Butt, grid_col);
    }

    for db in [-18.0, -9.0, 0.0, 9.0, 18.0] {
        let y = db_to_y_pad(db, range_db, EQ_PAD, inner_h);
        sh = sh.line([EQ_PAD, y], [plot_w - EQ_PAD, y], 1.0, LineCap::Butt, grid_col);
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

    // Per-band shaded contribution overlays when engine provides bandsDb
    if interactive_handles && let Some(rc) = engine_curve {
        for (b_idx, band_mags) in s.client.response_bands_db.iter().enumerate() {
            if band_mags.len() != rc.freqs_hz.len() {
                continue;
            }

            let gain = bands.get(b_idx).map(|b| node.param(b.gain_key, 0.0)).unwrap_or(0.0);

            if gain.abs() < 0.05 {
                continue;
            }

            let bcol = argb(EQ_BAND_COLORS[b_idx % EQ_BAND_COLORS.len()]);
            let mut bpts = Vec::with_capacity(rc.freqs_hz.len());

            for (&f, &db) in rc.freqs_hz.iter().zip(band_mags.iter()) {
                if (MIN_FREQ..=MAX_FREQ).contains(&f) {
                    bpts.push([
                        freq_to_x_pad(f, EQ_PAD, inner_w),
                        db_to_y_pad(db, range_db, EQ_PAD, inner_h),
                    ]);
                }
            }

            if bpts.len() >= 2 {
                let mut poly = Vec::with_capacity(bpts.len() + 2);
                poly.push([bpts[0][0], zero_y]);
                poly.extend_from_slice(&bpts);
                poly.push([bpts.last().unwrap()[0], zero_y]);
                sh = sh.fill(poly, set_alpha(bcol, 0.08));
                sh = sh.stroke(bpts, 1.0, set_alpha(bcol, 0.25));
            }
        }
    }

    if curve_pts.len() >= 2 {
        sh = sh.stroke(curve_pts, 2.0, curve_col);
    }

    // Draw dashed Q wing lines behind interactive handles
    if interactive_handles {
        for (idx, b) in bands.iter().enumerate() {
            if let Some(qk) = b.q_key {
                let fc = node.param(b.freq_key, b.default_freq);
                let g = node.param(b.gain_key, 0.0);
                let q = node.param(qk, b.default_q);
                let (f_lo, f_hi) = q_wing_freqs(fc, q);
                let hx = freq_to_x_pad(fc, EQ_PAD, inner_w);
                let hy = db_to_y_pad(g, range_db, EQ_PAD, inner_h);
                let xl = freq_to_x_pad(f_lo, EQ_PAD, inner_w);
                let xr = freq_to_x_pad(f_hi, EQ_PAD, inner_w);
                let bcol = set_alpha(argb(EQ_BAND_COLORS[idx % EQ_BAND_COLORS.len()]), 0.38);
                sh = draw_dashed_h_line(sh, xl, hx, hy, bcol);
                sh = draw_dashed_h_line(sh, hx, xr, hy, bcol);
            }
        }
    }

    let mut plot_box = el()
        .key(format!("eq-plot/{}", node.id))
        .w_full()
        .h(plot_h)
        .clip_rounded(theme.skin.plot.radius)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let w = r[2].max(160.0);

            if (s.eq_plot_width - w).abs() > 0.5 {
                s.eq_plot_width = w;
            } else {
                tx.live_only();
            }
        })
        .child(canvas(sh).size(plot_w, plot_h).absolute(0.0, 0.0));
    plot_box = apply_control_box(plot_box, &theme.skin.plot, None);

    // Interactive draggable main handles + Q resize wing handles for Parametric EQ
    if interactive_handles {
        for (idx, b) in bands.iter().enumerate() {
            let fc = node.param(b.freq_key, b.default_freq);
            let g = node.param(b.gain_key, 0.0);
            let q_val = b.q_key.map(|k| node.param(k, b.default_q)).unwrap_or(b.default_q);
            let hx = freq_to_x_pad(fc, EQ_PAD, inner_w);
            let hy = db_to_y_pad(g, range_db, EQ_PAD, inner_h);
            let hcol = argb(EQ_BAND_COLORS[idx % EQ_BAND_COLORS.len()]);
            let f_bounds = info
                .find_param(b.freq_key)
                .map(|p| (p.min_value, p.max_value))
                .unwrap_or((MIN_FREQ, MAX_FREQ));
            let g_bounds = info
                .find_param(b.gain_key)
                .map(|p| (p.min_value, p.max_value))
                .unwrap_or((-range_db, range_db));
            let q_bounds = b
                .q_key
                .and_then(|k| info.find_param(k))
                .map(|p| (p.min_value, p.max_value))
                .unwrap_or((0.1, 10.0));

            // Q wing handles (drawn before main handle so main stays on top when Q is very narrow)
            if let Some(qk) = b.q_key {
                let (f_lo, f_hi) = q_wing_freqs(fc, q_val);

                for (is_right, wx, kind) in [
                    (false, freq_to_x_pad(f_lo, EQ_PAD, inner_w), EqHandleKind::QLeft),
                    (true, freq_to_x_pad(f_hi, EQ_PAD, inner_w), EqHandleKind::QRight),
                ] {
                    let nid_q = node.id.clone();
                    let qk_s = qk.to_string();
                    let def_q = b.default_q;
                    let is_dragged = s
                        .eq_drag_state
                        .as_ref()
                        .is_some_and(|d| d.band_idx == idx && d.kind == kind);
                    let q_sz = if is_dragged { 12.0 } else { 10.0 };
                    let wing = el()
                        .key(format!(
                            "eq-q/{}/{}/{}",
                            node.id,
                            b.gain_key,
                            if is_right { "r" } else { "l" }
                        ))
                        .size(q_sz, q_sz)
                        .radius(2.0)
                        .absolute(
                            (wx - q_sz * 0.5).clamp(0.0, plot_w - q_sz),
                            (hy - q_sz * 0.5).clamp(0.0, plot_h - q_sz),
                        )
                        .fill(set_alpha(hcol, if is_dragged { 0.7 } else { 0.38 }))
                        .border(if is_dragged { 2.0 } else { 1.5 }, theme.plot_handle_stroke())
                        .cursor(Cursor::ResizeEw)
                        .on_drag(
                            move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
                                Phase::Down => {
                                    if drag.clicks >= 2 {
                                        s.proto.set_node_param(&mut s.client, &nid_q, &qk_s, def_q);
                                        s.request_response_if_needed();
                                        s.eq_drag_state = None;
                                        drag.data = -1.0;
                                    } else {
                                        drag.data = 1.0;
                                        s.eq_drag_state = Some(EqDragState {
                                            band_idx: idx,
                                            kind,
                                            start_x: wx,
                                            start_y: hy,
                                            tooltip: format!("Q: {q_val:.1}"),
                                        });
                                    }
                                }
                                Phase::Move => {
                                    if drag.data < 0.0 {
                                        return;
                                    }

                                    let sx = s.eq_drag_state.as_ref().map(|d| d.start_x).unwrap_or(wx);
                                    let pw = s.eq_plot_width.max(160.0);
                                    let iw = (pw - EQ_PAD * 2.0).max(40.0);
                                    let nx = (sx + drag.dx / s.stage_zoom.drawn()).clamp(EQ_PAD, pw - EQ_PAD);
                                    let df = x_to_freq_pad(nx, EQ_PAD, iw);
                                    let nq = q_from_wing_freq(fc, df, is_right, q_bounds.0, q_bounds.1);
                                    s.proto.set_node_param(&mut s.client, &nid_q, &qk_s, nq);
                                    s.request_response_if_needed();

                                    if let Some(st) = &mut s.eq_drag_state {
                                        st.tooltip = format!("Q: {nq:.1}");
                                    }
                                }
                                Phase::Up => {
                                    s.eq_drag_state = None;
                                }
                            },
                        );
                    plot_box = plot_box.child(wing);
                }
            }

            let nid = node.id.clone();
            let nid_w = node.id.clone();
            let fk = b.freq_key.to_string();
            let gk = b.gain_key.to_string();
            let qk_opt = b.q_key.map(|k| k.to_string());
            let qk_wheel = b.q_key.map(|k| k.to_string());
            let has_freq = info.find_param(b.freq_key).is_some();
            let def_f = b.default_freq;
            let def_q = b.default_q;
            let lbl_str = b.label;
            let is_dragged = s
                .eq_drag_state
                .as_ref()
                .is_some_and(|d| d.band_idx == idx && d.kind == EqHandleKind::Main);
            let h_sz = if is_dragged { 18.0 } else { 14.0 };

            let mut handle = el()
                .key(format!("eq-handle/{}/{}", node.id, b.gain_key))
                .size(h_sz, h_sz)
                .radius(h_sz * 0.5)
                .absolute(
                    (hx - h_sz * 0.5).clamp(0.0, plot_w - h_sz),
                    (hy - h_sz * 0.5).clamp(0.0, plot_h - h_sz),
                )
                .fill(hcol)
                .border(if is_dragged { 2.0 } else { 1.5 }, theme.plot_handle_stroke())
                .cursor(Cursor::Grab)
                .on_drag(
                    move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
                        Phase::Down => {
                            if drag.clicks >= 2 {
                                if has_freq {
                                    s.proto.set_node_param(&mut s.client, &nid, &fk, def_f);
                                }

                                s.proto.set_node_param(&mut s.client, &nid, &gk, 0.0);

                                if let Some(qk) = &qk_opt {
                                    s.proto.set_node_param(&mut s.client, &nid, qk, def_q);
                                }

                                s.request_response_if_needed();
                                s.eq_drag_state = None;
                                drag.data = -1.0;
                            } else {
                                drag.data = 1.0;
                                s.eq_drag_state = Some(EqDragState {
                                    band_idx: idx,
                                    kind: EqHandleKind::Main,
                                    start_x: hx,
                                    start_y: hy,
                                    tooltip: format!("{lbl_str}: {:.0} Hz  {:+.1} dB", fc, g),
                                });
                            }
                        }
                        Phase::Move => {
                            if drag.data < 0.0 {
                                return;
                            }

                            let (sx, sy) = s
                                .eq_drag_state
                                .as_ref()
                                .map(|d| (d.start_x, d.start_y))
                                .unwrap_or((hx, hy));
                            let pw = s.eq_plot_width.max(160.0);
                            let iw = (pw - EQ_PAD * 2.0).max(40.0);
                            let mut nf = fc;

                            if has_freq {
                                let nx = (sx + drag.dx / s.stage_zoom.drawn()).clamp(EQ_PAD, pw - EQ_PAD);
                                nf = x_to_freq_pad(nx, EQ_PAD, iw).clamp(f_bounds.0, f_bounds.1).round();
                                s.proto.set_node_param(&mut s.client, &nid, &fk, nf);
                            }

                            let ny = (sy + drag.dy / s.stage_zoom.drawn()).clamp(EQ_PAD, plot_h - EQ_PAD);
                            let mut ng = y_to_db_pad(ny, range_db, EQ_PAD, inner_h).clamp(g_bounds.0, g_bounds.1);

                            if ng.abs() < 0.3 {
                                ng = 0.0;
                            }

                            ng = (ng * 10.0).round() / 10.0;
                            s.proto.set_node_param(&mut s.client, &nid, &gk, ng);
                            s.request_response_if_needed();

                            if let Some(st) = &mut s.eq_drag_state {
                                st.tooltip = format!("{lbl_str}: {nf:.0} Hz  {ng:+.1} dB");
                            }
                        }
                        Phase::Up => {
                            s.eq_drag_state = None;
                        }
                    },
                );

            if let Some(qk) = qk_wheel {
                handle = handle.on_wheel(move |s: &mut AppState, wheel, _tx| {
                    let step: f64 = if wheel.dy > 0.0 {
                        1.12
                    } else if wheel.dy < 0.0 {
                        1.0 / 1.12
                    } else {
                        1.0
                    };

                    if (step - 1.0).abs() > 0.001 {
                        let cur = s
                            .client
                            .active_preset
                            .as_ref()
                            .and_then(|p| p.graph.find_node(&nid_w))
                            .map(|n| n.param(&qk, q_val))
                            .unwrap_or(q_val);
                        // To 0.01: at 0.1 a step from 0.4 (to 0.448 or 0.357) rounds back to 0.4.
                        let next = ((cur * step).clamp(q_bounds.0, q_bounds.1) * 100.0).round() / 100.0;
                        s.proto.set_node_param(&mut s.client, &nid_w, &qk, next);
                        s.request_response_if_needed();
                        true
                    } else {
                        false
                    }
                });
            }

            plot_box = plot_box.child(handle);
        }

        // Live drag tooltip pill
        if let Some(st) = &s.eq_drag_state
            && let Some(b) = bands.get(st.band_idx)
        {
            let fc = node.param(b.freq_key, b.default_freq);
            let g = node.param(b.gain_key, 0.0);
            let tx = freq_to_x_pad(fc, EQ_PAD, inner_w);
            let ty = db_to_y_pad(g, range_db, EQ_PAD, inner_h);
            let pill_w = (st.tooltip.len() as f32 * 6.2 + 14.0).max(60.0);
            let px = (tx - pill_w * 0.5).clamp(4.0, (plot_w - pill_w - 4.0).max(4.0));
            let py = if ty > 28.0 { ty - 26.0 } else { ty + 14.0 };
            plot_box = plot_box.child(
                el().absolute(px, py)
                    .px(7.0)
                    .py(3.0)
                    .radius(4.0)
                    .fill(argb(0xDD10131A))
                    .border(1.0, set_alpha(theme.text(), 0.25))
                    .child(
                        text(st.tooltip.as_str())
                            .font(theme.ui_font(9.5, 600.0))
                            .color(rune::Color::WHITE),
                    ),
            );
        }
    }

    plot_card(
        theme,
        tr("common.eqCurve"),
        Some(range_text(theme, tr("effects.18Db"))),
        plot_box,
    )
}

/// Interactive 4-Band EQ response curve + aligned handles & Q wings shared by the Global EQ and
/// Practice Tool Backing Track EQ modals.
pub fn build_four_band_eq_plot(s: &AppState, theme: &Theme, target: crate::ui::eq_panel::Eq4Target) -> El {
    use crate::ui::eq_panel::{EQ4_BAND_SPECS, Eq4Target};

    let px = target.key_prefix();
    let est_w = (s.fit_w(920.0) - 36.0).max(240.0);

    let plot_w = match target {
        Eq4Target::Global => {
            if s.global_eq_plot_width > 160.0 {
                s.global_eq_plot_width
            } else {
                est_w
            }
        }
        Eq4Target::Practice => s
            .dynamic_widths
            .get("pteq_plot")
            .copied()
            .filter(|&w| w > 160.0)
            .unwrap_or(est_w),
    };

    let plot_h = 136.0_f32;
    let inner_w = (plot_w - EQ_PAD * 2.0).max(40.0);
    let inner_h = (plot_h - EQ_PAD * 2.0).max(40.0);
    // Wider than the ±12 dB a band moves by, so its handle stays inside the plot (eqPlot.ts).
    let range_db = 18.0_f64;

    let (low_shape, high_shape) = target.shapes(s);
    let kinds = [
        shape_to_low_kind(low_shape),
        BandKind::Peak,
        BandKind::Peak,
        shape_to_high_kind(high_shape),
    ];

    let grid_col = theme.plot_grid();
    let curve_col = theme.plot_curve();
    let zero_y = db_to_y_pad(0.0, range_db, EQ_PAD, inner_h);
    let mut sh = Shape::new().view_box(plot_w, plot_h);

    for f in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0,
    ] {
        let x = freq_to_x_pad(f, EQ_PAD, inner_w);
        sh = sh.line([x, EQ_PAD], [x, plot_h - EQ_PAD], 1.0, LineCap::Butt, grid_col);
    }

    for db in [-18.0, -9.0, 0.0, 9.0, 18.0] {
        let y = db_to_y_pad(db, range_db, EQ_PAD, inner_h);
        sh = sh.line(
            [EQ_PAD, y],
            [plot_w - EQ_PAD, y],
            1.0,
            LineCap::Butt,
            if db == 0.0 {
                set_alpha(theme.text_muted(), 0.35)
            } else {
                grid_col
            },
        );
    }

    // Live post::global_eq spectrum backdrop when inspecting Global EQ
    if target == Eq4Target::Global && s.client.spectrum_bins.len() >= 8 {
        let n = s.client.spectrum_bins.len();
        let bottom = plot_h - EQ_PAD;
        let mut spec_top = Vec::with_capacity(n);

        for (i, &db) in s.client.spectrum_bins.iter().enumerate() {
            let x = if let Some(&f) = s.client.spectrum_freqs.get(i) {
                freq_to_x_pad(f, EQ_PAD, inner_w)
            } else {
                EQ_PAD + (i as f32 / (n - 1) as f32) * inner_w
            };
            let norm = ((db + 90.0) / 84.0).clamp(0.0, 1.0) as f32;
            spec_top.push([x, bottom - norm * inner_h]);
        }

        let mut spec_poly = Vec::with_capacity(n + 2);
        spec_poly.push([EQ_PAD, bottom]);
        spec_poly.extend_from_slice(&spec_top);
        spec_poly.push([plot_w - EQ_PAD, bottom]);
        sh = sh.fill(spec_poly, set_alpha(theme.plot_spectrum_top(), 0.28));
        sh = sh.stroke(spec_top, 1.1, set_alpha(theme.plot_spectrum_line(), 0.72));
    }

    let bands: [(f64, f64, f64); 4] = std::array::from_fn(|i| target.band(s, i));
    let samples = 112usize;
    let mut pts = Vec::with_capacity(samples);

    for i in 0..samples {
        let x = EQ_PAD + (i as f32 / (samples - 1) as f32) * inner_w;
        let f = x_to_freq_pad(x, EQ_PAD, inner_w);
        let mut db = 0.0;

        for (idx, &(gain_db, freq_hz, q_val)) in bands.iter().enumerate() {
            db += eval_band_db(f, freq_hz, gain_db, q_val, kinds[idx]);
        }

        pts.push([x, db_to_y_pad(db, range_db, EQ_PAD, inner_h)]);
    }

    if pts.len() >= 2 {
        let mut fill_poly = Vec::with_capacity(pts.len() + 2);
        fill_poly.push([pts[0][0], zero_y]);
        fill_poly.extend_from_slice(&pts);
        fill_poly.push([pts.last().unwrap()[0], zero_y]);
        sh = sh.fill(fill_poly, set_alpha(curve_col, 0.16));
        sh = sh.stroke(pts, 2.2, curve_col);
    }

    for (idx, &(gain_db, freq_hz, q_val)) in bands.iter().enumerate() {
        let (f_lo, f_hi) = q_wing_freqs(freq_hz, q_val);
        let hx = freq_to_x_pad(freq_hz, EQ_PAD, inner_w);
        let hy = db_to_y_pad(gain_db, range_db, EQ_PAD, inner_h);
        let xl = freq_to_x_pad(f_lo, EQ_PAD, inner_w);
        let xr = freq_to_x_pad(f_hi, EQ_PAD, inner_w);
        let bcol = set_alpha(argb(EQ_BAND_COLORS[idx % EQ_BAND_COLORS.len()]), 0.38);
        sh = draw_dashed_h_line(sh, xl, hx, hy, bcol);
        sh = draw_dashed_h_line(sh, hx, xr, hy, bcol);
    }

    let mut plot_box = el()
        .key(format!("{px}/plot-box"))
        .w_full()
        .h(plot_h)
        .clip_rounded(theme.skin.plot.radius)
        .on_layout_tx(move |s: &mut AppState, r, tx| {
            let w = r[2].max(200.0);

            match target {
                Eq4Target::Global => {
                    if (s.global_eq_plot_width - w).abs() > 0.5 {
                        s.global_eq_plot_width = w;
                    } else {
                        tx.live_only();
                    }
                }
                Eq4Target::Practice => {
                    if (s.dynamic_widths.get("pteq_plot").copied().unwrap_or(0.0) - w).abs() > 0.5 {
                        s.dynamic_widths.insert("pteq_plot".to_string(), w);
                    } else {
                        tx.live_only();
                    }
                }
            }
        })
        .child(canvas(sh).size(plot_w, plot_h).absolute(0.0, 0.0));
    plot_box = apply_control_box(plot_box, &theme.skin.plot, None);

    let read_pw = move |s: &AppState| -> f32 {
        match target {
            Eq4Target::Global => s.global_eq_plot_width.max(200.0),
            Eq4Target::Practice => s.dynamic_widths.get("pteq_plot").copied().unwrap_or(plot_w).max(200.0),
        }
    };

    for (idx, &(gain_db, fc, qv)) in bands.iter().enumerate() {
        let spec = &EQ4_BAND_SPECS[idx];
        let hx = freq_to_x_pad(fc, EQ_PAD, inner_w);
        let hy = db_to_y_pad(gain_db, range_db, EQ_PAD, inner_h);
        let hcol = argb(EQ_BAND_COLORS[idx % EQ_BAND_COLORS.len()]);
        let (f_lo, f_hi) = q_wing_freqs(fc, qv);

        for (is_right, wx) in [
            (false, freq_to_x_pad(f_lo, EQ_PAD, inner_w)),
            (true, freq_to_x_pad(f_hi, EQ_PAD, inner_w)),
        ] {
            let wing = el()
                .key(format!("{px}-q/{idx}/{}", if is_right { "r" } else { "l" }))
                .size(10.0, 10.0)
                .radius(2.0)
                .absolute(
                    (wx - 5.0).clamp(0.0, plot_w - 10.0),
                    (hy - 5.0).clamp(0.0, plot_h - 10.0),
                )
                .fill(set_alpha(hcol, 0.4))
                .border(1.5, theme.plot_handle_stroke())
                .cursor(Cursor::ResizeEw)
                .on_drag(
                    move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
                        Phase::Down => {
                            drag.data = wx;
                        }
                        Phase::Move => {
                            let pw = read_pw(s);
                            let iw = (pw - EQ_PAD * 2.0).max(40.0);
                            let nx = (drag.data + drag.dx).clamp(EQ_PAD, pw - EQ_PAD);
                            let df = x_to_freq_pad(nx, EQ_PAD, iw);
                            let nq = q_from_wing_freq(fc, df, is_right, 0.1, 10.0);
                            target.set_q(s, idx, nq);
                        }
                        Phase::Up => {}
                    },
                );
            plot_box = plot_box.child(wing);
        }

        let handle = el()
            .key(format!("{px}-h/{idx}"))
            .size(16.0, 16.0)
            .radius(8.0)
            .center()
            .absolute(
                (hx - 8.0).clamp(0.0, plot_w - 16.0),
                (hy - 8.0).clamp(0.0, plot_h - 16.0),
            )
            .fill(hcol)
            .border(1.5, theme.plot_handle_stroke())
            .cursor(Cursor::Grab)
            .on_drag(
                move |s: &mut AppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
                    Phase::Down => {
                        if drag.clicks >= 2 {
                            target.reset_band(s, idx);
                            s.eq_drag_start = None;
                            drag.data = -1.0;
                        } else {
                            drag.data = 1.0;
                            s.eq_drag_start = Some((hx, hy));
                        }
                    }
                    Phase::Move => {
                        if drag.data < 0.0 {
                            return;
                        }

                        let (sx, sy) = s.eq_drag_start.unwrap_or((hx, hy));
                        let pw = read_pw(s);
                        let iw = (pw - EQ_PAD * 2.0).max(40.0);
                        let nx = (sx + drag.dx).clamp(EQ_PAD, pw - EQ_PAD);
                        let ny = (sy + drag.dy).clamp(EQ_PAD, plot_h - EQ_PAD);
                        let nf = x_to_freq_pad(nx, EQ_PAD, iw).clamp(spec.fmin, spec.fmax).round();
                        let mut ng = y_to_db_pad(ny, range_db, EQ_PAD, inner_h).clamp(-12.0, 12.0);

                        if ng.abs() < 0.3 {
                            ng = 0.0;
                        }

                        ng = (ng * 10.0).round() / 10.0;
                        target.set_freq_and_gain(s, idx, nf, ng);
                    }
                    Phase::Up => {
                        s.eq_drag_start = None;
                    }
                },
            )
            .child(
                text(spec.short_label)
                    .font(theme.ui_font(7.5, 700.0))
                    .color(argb(0xFF10131A)),
            );
        plot_box = plot_box.child(handle);
    }

    col()
        .w_full()
        .gap(4.0)
        .child(plot_box)
        .child(build_log_axis_row(plot_w, EQ_PAD, theme))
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

    clean.parse::<f64>().ok().filter(|&v| (20.0..=20_000.0).contains(&v))
}

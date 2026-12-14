//! Custom rendering islands for specialized DSP effect visualizers:
//! - Graphic EQ interactive vertical fader rack
//! - Multiband Compressor/Distortion draggable 4-band crossover plot
//! - Signal Analyzer live Spectrogram + Bark perception bar chart
//! - 3D Spatializer interactive azimuth/distance radar + elevation arc
//! - Effect Shell theme hardware chrome (Studio 1973 walnut side cheeks, Studio 2003 corner screws, live peak meter rail)

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::custom::widgets::{
    ButtonLook, fill_circle, node_param_midi_target, param_knob, skinned_button, toggle_switch,
    with_midi_learn,
};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, backdrop_layers, mix, set_alpha};
use rune::{
    Color, Cursor, Drag, El, LineCap, Path, Phase, Shape, Tx, canvas, col, el, row, spacer, text,
};

pub fn build_graphic_eq_rack(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
) -> El {
    let band_count_limit: Option<usize> = info
        .find_param("bandCount")
        .map(|p| node.param("bandCount", p.default_value).round().max(1.0) as usize);

    let mut band_params: Vec<&EffectParamInfo> = info
        .parameters
        .iter()
        .filter(|p| {
            p.unit == "dB"
                && !p.advanced
                && (p.key.contains("band")
                    || p.key.contains("Band")
                    || p.key.contains("hz")
                    || p.name.contains("Hz")
                    || p.name.contains('k'))
                && !p.key.eq_ignore_ascii_case("outputGain")
                && !p.key.eq_ignore_ascii_case("level")
        })
        .collect();
    if let Some(lim) = band_count_limit {
        band_params.truncate(lim);
    }

    let other_params: Vec<&EffectParamInfo> = info
        .parameters
        .iter()
        .filter(|p| {
            !p.advanced
                && !band_params.iter().any(|b| b.key == p.key)
                && !p.key.ends_with("Enabled")
        })
        .collect();

    let nid_rst = node.id.clone();
    let reset_keys: Vec<(String, f64)> = band_params
        .iter()
        .map(|p| (p.key.clone(), p.default_value))
        .collect();

    let mut sliders = row().w_full().justify_around().gap(6.0).py(8.0);
    for (idx, p) in band_params.iter().enumerate() {
        let enabled_key = format!("band{}Enabled", idx + 1);
        let band_enabled = info
            .find_param(&enabled_key)
            .map(|ep| node.param(&ep.key, ep.default_value) >= 0.5)
            .unwrap_or(true);
        let val = node.param(&p.key, p.default_value);
        let norm = norm_from_value(p, val) as f32;
        let track_h = 128.0_f32;
        let fill_y = (1.0 - norm) * track_h;
        let mid_y = track_h * 0.5;
        let nid_drag = node.id.clone();
        let nid_dbl = node.id.clone();
        let p_drag = (*p).clone();
        let pk_dbl = p.key.clone();
        let def_dbl = p.default_value;

        let fader = with_midi_learn(
            el().key(format!("geq/fader/{}/{}", node.id, p.key))
                .role("slider")
                .label(format!("Graphic EQ {}", p.name))
                .range_value(val, p.min_value, p.max_value)
                .a11y_value(format!("{val:+.1} dB"))
                .focusable(true)
                .w(28.0)
                .h(track_h)
                .cursor(Cursor::ResizeNs)
                .help(format!(
                    "{}: {:+.1} dB (Drag · Shift=fine · Double-click=reset)",
                    p.name, val
                ))
                .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        if d.clicks >= 2 {
                            s.proto.set_node_param(&mut s.client, &nid_dbl, &pk_dbl, def_dbl);
                            s.request_response_if_needed();
                            d.data = -1.0;
                        } else {
                            d.data = norm;
                        }
                    }
                    Phase::Move => {
                        if d.data < 0.0 {
                            return;
                        }
                        let fine = tx.mods().shift || d.press_mods().shift;
                        let denom = if fine { track_h * 5.0 } else { track_h };
                        let t = (d.data - d.dy / denom).clamp(0.0, 1.0) as f64;
                        let v = value_from_norm(&p_drag, t);
                        s.proto.set_node_param(&mut s.client, &nid_drag, &p_drag.key, v);
                        s.request_response_if_needed();
                    }
                    Phase::Up => {}
                })
                .child(el().absolute(12.0, 0.0).w(4.0).h(track_h).radius(2.0).fill(theme.input()))
                .child(
                    el().absolute(4.0, mid_y - 0.5)
                        .w(20.0)
                        .h(1.0)
                        .fill(set_alpha(theme.text(), 0.25)),
                )
                .child(
                    el().absolute(12.0, fill_y.min(mid_y))
                        .w(4.0)
                        .h((fill_y - mid_y).abs().max(2.0))
                        .radius(2.0)
                        .fill(if band_enabled { theme.accent() } else { theme.text_muted() }),
                )
                .child(
                    el().absolute(4.0, (fill_y - 7.0).clamp(0.0, track_h - 14.0))
                        .w(20.0)
                        .h(14.0)
                        .radius(4.0)
                        .fill(theme.elevated())
                        .border(1.5, if band_enabled { theme.accent() } else { theme.border() }),
                ),
            node_param_midi_target(s, &node.id, &p.key),
            format!("Graphic EQ {}", p.name),
        );

        let mut band_col = col()
            .items_center()
            .gap(5.0)
            .child(text(format!("{val:+.1}")).font(theme.ui_font(9.5, 600.0)).color(theme.accent()))
            .child(fader)
            .child(
                text(p.name.as_str())
                    .font(theme.ui_font(9.0, 700.0))
                    .color(theme.text_secondary()),
            );
        if !band_enabled {
            band_col = band_col.opacity(0.45);
        }
        sliders = sliders.child(band_col);
    }

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text("GRAPHIC EQ BANDS (DRAG · SHIFT=FINE · DOUBLE-CLICK=RESET)")
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "geq/reset",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some("Reset Flat"),
                    None,
                    24.0,
                    10.5,
                    false,
                    move |s| {
                        for (k, dv) in &reset_keys {
                            s.proto.set_node_param(&mut s.client, &nid_rst, k, *dv);
                        }
                        s.request_response_if_needed();
                    },
                )),
        )
        .child(sliders);

    if !other_params.is_empty() {
        let mut extras = row().w_full().gap(12.0).wrap().center_y().pt(4.0);
        for p in other_params {
            let v = node.param(&p.key, p.default_value);
            if is_switch_param(p) {
                let on = v >= (p.min_value + p.max_value) * 0.5;
                let nid = node.id.clone();
                let pk = p.key.clone();
                let (lo, hi) = (p.min_value, p.max_value);
                extras = extras.child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text(p.name.as_str()).font(theme.ui_font(10.0, 600.0)).color(theme.text_secondary()))
                        .child(
                            toggle_switch(&format!("geq/sw/{}/{}", node.id, p.key), theme, on, false, move |s| {
                                s.proto.set_node_param(&mut s.client, &nid, &pk, if on { lo } else { hi });
                                s.request_response_if_needed();
                            })
                            .label(p.name.as_str()),
                        ),
                );
            } else {
                extras = extras.child(param_knob(s, &node.id, p, &p.name, v, theme));
            }
        }
        card = card.child(el().w_full().h(1.0).fill(theme.border())).child(extras);
    }

    apply_control_box(card, &theme.skin.group, None)
}

pub fn build_multiband_plot(s: &AppState, node: &GraphNode, theme: &Theme, is_dist: bool) -> El {
    let w = s.dynamic_widths.get("multiband_plot").copied().unwrap_or(680.0).max(280.0);
    let h = 156.0_f32;
    let x1_hz = node.param("crossover1", 150.0);
    let x2_hz = node.param("crossover2", 800.0);
    let x3_hz = node.param("crossover3", 3200.0);

    let f2x = |f: f64| -> f32 {
        let t = (f.clamp(20.0, 20000.0).ln() - 20.0_f64.ln()) / (20000.0_f64.ln() - 20.0_f64.ln());
        (t as f32) * w
    };
    let x2f = move |x: f32| -> f64 {
        let t = (x / w).clamp(0.0, 1.0) as f64;
        (20.0_f64.ln() + t * (20000.0_f64.ln() - 20.0_f64.ln())).exp()
    };

    let mut sh = Shape::new().view_box(w, h);
    let band_cols = [theme.info_col(), theme.success(), theme.accent(), theme.warning()];
    let band_names = ["Low", "Low-Mid", "High-Mid", "High"];
    let bounds = [0.0, f2x(x1_hz), f2x(x2_hz), f2x(x3_hz), w];
    let any_solo = (1..=4).any(|n| node.param(&format!("solo{n}"), 0.0) >= 0.5);

    for i in 0..4 {
        let bx0 = bounds[i];
        let bx1 = bounds[i + 1];
        let enabled = node.param(&format!("enable{}", i + 1), 1.0) >= 0.5;
        let solo = node.param(&format!("solo{}", i + 1), 0.0) >= 0.5;
        let active_band = enabled && (!any_solo || solo);
        let alpha_mul = if active_band { 1.0_f32 } else { 0.25_f32 };

        sh = sh.line(
            [bx0 + 2.0, 6.0],
            [bx1 - 2.0, 6.0],
            4.0,
            LineCap::Round,
            set_alpha(band_cols[i], 0.72 * alpha_mul),
        );

        let mb = &s.client.ext.multiband_bands[i];
        let activity_db = mb.gr_db.abs();
        if active_band && activity_db > 0.2 {
            let gr_h = (activity_db.clamp(0.0, 24.0) / 24.0) as f32 * (h * 0.62);
            let mid_x = (bx0 + bx1) * 0.5;
            sh = sh.line(
                [mid_x, 10.0],
                [mid_x, 10.0 + gr_h],
                ((bx1 - bx0) - 8.0).max(4.0),
                LineCap::Butt,
                set_alpha(band_cols[i], 0.28),
            );
        }

        let key = if is_dist { format!("drive{}", i + 1) } else { format!("threshold{}", i + 1) };
        let val = node.param(&key, if is_dist { 12.0 } else { -24.0 });
        let ny = if is_dist {
            let norm_drv = if val > 1.0 { (val / 36.0).clamp(0.0, 1.0) } else { val.clamp(0.0, 1.0) };
            h * (1.0 - (norm_drv as f32) * 0.78 - 0.1)
        } else {
            h * (((-val).clamp(0.0, 60.0) / 60.0) as f32 * 0.78 + 0.1)
        };
        sh = sh.line([bx0 + 4.0, ny], [bx1 - 4.0, ny], 2.0, LineCap::Round, set_alpha(band_cols[i], alpha_mul));
    }

    let spec_x = |i: usize, len: usize| -> f32 {
        if let Some(&f) = s.client.spectrum_freqs.get(i) {
            f2x(f)
        } else {
            (i as f32 / (len.saturating_sub(1).max(1)) as f32) * w
        }
    };
    if s.client.spectrum_bins.len() >= 2 {
        let mut p = Path::new();
        let len = s.client.spectrum_bins.len();
        for (i, &db) in s.client.spectrum_bins.iter().enumerate() {
            let x = spec_x(i, len);
            let y = h * (1.0 - ((db + 90.0) / 90.0).clamp(0.0, 1.0) as f32);
            p = if i == 0 { p.move_to([x, y]) } else { p.line_to([x, y]) };
        }
        sh = sh.stroke_path(&p, 1.4, LineCap::Round, theme.plot_spectrum_line());
    }
    if s.client.output_spectrum_bins.len() >= 2 {
        let mut p = Path::new();
        let len = s.client.output_spectrum_bins.len();
        for (i, &db) in s.client.output_spectrum_bins.iter().enumerate() {
            let x = spec_x(i, len);
            let y = h * (1.0 - ((db + 90.0) / 90.0).clamp(0.0, 1.0) as f32);
            p = if i == 0 { p.move_to([x, y]) } else { p.line_to([x, y]) };
        }
        sh = sh.stroke_path(&p, 1.4, LineCap::Round, set_alpha(theme.accent(), 0.85));
    }

    let mut stage = el()
        .role("img")
        .label("Multiband crossover frequency plot")
        .w_full()
        .h(h)
        .radius(6.0)
        .fill(theme.input())
        .on_layout(|s: &mut AppState, r| {
            let mw = r[2].max(280.0);
            if (s.dynamic_widths.get("multiband_plot").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                s.dynamic_widths.insert("multiband_plot".to_string(), mw);
            }
        })
        .child(canvas(sh).w_full().h(h));

    for i in 0..4 {
        let bx0 = bounds[i];
        let bx1 = bounds[i + 1];
        let bw = (bx1 - bx0).max(24.0);
        let mb = &s.client.ext.multiband_bands[i];
        let enabled = node.param(&format!("enable{}", i + 1), 1.0) >= 0.5;
        let solo = node.param(&format!("solo{}", i + 1), 0.0) >= 0.5;
        let gr_str = if mb.gr_db.abs() > 0.2 {
            format!("-{:.1} dB", mb.gr_db.abs())
        } else {
            String::new()
        };
        let mut badge = row()
            .absolute(bx0 + 6.0, 12.0)
            .max_w((bw - 12.0).max(20.0))
            .gap(4.0)
            .center_y()
            .child(text(band_names[i]).font(theme.ui_font(8.5, 700.0)).color(band_cols[i]).truncate());
        if solo {
            badge = badge.child(text("S").font(theme.ui_font(8.0, 800.0)).color(theme.warning()));
        } else if !enabled {
            badge = badge.child(text("OFF").font(theme.ui_font(8.0, 700.0)).color(theme.text_muted()));
        } else if !gr_str.is_empty() {
            badge = badge.child(text(gr_str).font(theme.ui_font(8.0, 600.0)).color(theme.text_secondary()));
        }
        stage = stage.child(badge);
    }

    let split_specs: [(&str, f64, f64, f64); 3] = [
        ("crossover1", x1_hz, 40.0, (x2_hz / 1.26).min(1000.0).max(40.0)),
        ("crossover2", x2_hz, (x1_hz * 1.26).max(150.0), (x3_hz / 1.26).min(5000.0).max(150.0)),
        ("crossover3", x3_hz, (x2_hz * 1.26).max(600.0), 12000.0),
    ];
    for (idx, (key, hz, lo_hz, hi_hz)) in split_specs.into_iter().enumerate() {
        let cx = f2x(hz);
        let nid = node.id.clone();
        stage = stage.child(
            el().key(format!("mb/xo/{}/{idx}", node.id))
                .role("slider")
                .label(format!("Crossover {} frequency", idx + 1))
                .range_value(hz, lo_hz, hi_hz)
                .a11y_value(format!("{hz:.0} Hz"))
                .focusable(true)
                .absolute(cx - 5.0, 0.0)
                .w(10.0)
                .h(h)
                .center()
                .cursor(Cursor::ResizeEw)
                .help(format!("Drag Crossover {} ({hz:.0} Hz)", idx + 1))
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => d.data = cx,
                    Phase::Move => {
                        let new_hz = x2f(d.data + d.dx).clamp(lo_hz, hi_hz).round();
                        s.proto.set_node_param(&mut s.client, &nid, key, new_hz);
                    }
                    Phase::Up => {}
                })
                .child(el().w(2.0).h(h).fill(set_alpha(theme.text(), 0.55))),
        );
    }

    let card = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(if is_dist {
                        "4-BAND DISTORTION CROSSOVERS"
                    } else {
                        "4-BAND COMPRESSOR CROSSOVERS"
                    })
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_secondary()),
                )
                .child(spacer())
                .child(
                    text(format!("{x1_hz:.0} Hz · {x2_hz:.0} Hz · {x3_hz:.0} Hz"))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.text_muted()),
                ),
        )
        .child(stage);
    apply_control_box(card, &theme.skin.card, None)
}

fn spectrogram_heat_color(t: f32) -> Color {
    let v = t.clamp(0.0, 1.0);
    let (r, g, b) = if v < 0.25 {
        let u = v / 0.25;
        (0.05, 0.12 + u * 0.38, 0.35 + u * 0.55)
    } else if v < 0.5 {
        let u = (v - 0.25) / 0.25;
        (0.05 + u * 0.25, 0.50 + u * 0.42, 0.90 - u * 0.55)
    } else if v < 0.78 {
        let u = (v - 0.5) / 0.28;
        (0.30 + u * 0.68, 0.92 - u * 0.15, 0.35 - u * 0.30)
    } else {
        let u = (v - 0.78) / 0.22;
        (0.98, 0.77 - u * 0.55, 0.05 + u * 0.12)
    };
    Color::srgba_u8(
        (r * 255.0) as u8,
        (g * 255.0) as u8,
        (b * 255.0) as u8,
        ((0.18 + v * 0.82) * 255.0) as u8,
    )
}

pub fn build_analyzer_spectrogram_and_bark(s: &AppState, theme: &Theme) -> El {
    let az = &s.client.ext.analyzer;
    let plot_w = s.dynamic_widths.get("analyzer_plot").copied().unwrap_or(640.0).max(260.0);

    let bark_min = if az.bark_range[1] > az.bark_range[0] { az.bark_range[0] } else { -90.0 };
    let bark_max = if az.bark_range[1] > az.bark_range[0] { az.bark_range[1] } else { 0.0 };
    let bark_span = (bark_max - bark_min).max(12.0);
    let bh = 74.0_f32;
    let mut bsh = Shape::new().view_box(plot_w, bh);
    let bands = if az.bark_bands.is_empty() { vec![-80.0; 24] } else { az.bark_bands.clone() };
    let n = bands.len().max(1);
    let step = plot_w / n as f32;
    for (i, &db) in bands.iter().enumerate() {
        let norm = (((db as f64) - bark_min) / bark_span).clamp(0.03, 1.0) as f32;
        let x = i as f32 * step + step * 0.5;
        let col = mix(theme.info_col(), theme.accent(), norm);
        bsh = bsh.line([x, bh], [x, bh * (1.0 - norm)], (step - 3.0).max(2.0), LineCap::Butt, col);
    }

    let spec_min = if az.spectrogram_range[1] > az.spectrogram_range[0] { az.spectrogram_range[0] } else { -90.0 };
    let spec_max = if az.spectrogram_range[1] > az.spectrogram_range[0] { az.spectrogram_range[1] } else { 0.0 };
    let spec_span = (spec_max - spec_min).max(12.0);
    let sh_h = 84.0_f32;
    let mut wsh = Shape::new().view_box(plot_w, sh_h);
    if !az.spectrogram_rows.is_empty() {
        let cols = az.spectrogram_rows.len();
        let col_w = (plot_w / cols.max(1) as f32).max(2.0);
        for (ci, frame) in az.spectrogram_rows.iter().enumerate() {
            let x = ci as f32 * col_w + col_w * 0.5;
            let bins = frame.len().min(32).max(1);
            let bin_h = sh_h / bins as f32;
            let stride = (frame.len() / bins).max(1);
            for bi in 0..bins {
                let db = frame[bi * stride] as f64;
                let norm = ((db - spec_min) / spec_span).clamp(0.0, 1.0) as f32;
                if norm > 0.06 {
                    let y_bottom = sh_h - (bi as f32 * bin_h);
                    let y_top = (y_bottom - bin_h - 0.4).max(0.0);
                    wsh = wsh.line([x, y_bottom], [x, y_top], col_w + 0.5, LineCap::Butt, spectrogram_heat_color(norm));
                }
            }
        }
    }

    col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text("SPECTROGRAM (TIME → · FREQ ↑)")
                        .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(spacer())
                .child(
                    text(format!("{spec_min:.0}..{spec_max:.0} dB"))
                        .font(theme.ui_font(8.5, 500.0))
                        .color(theme.text_muted()),
                ),
        )
        .child(
            el().role("img")
                .label("Live frequency spectrogram")
                .w_full()
                .h(sh_h)
                .radius(6.0)
                .fill(theme.input())
                .on_layout(|s: &mut AppState, r| {
                    let mw = r[2].max(260.0);
                    if (s.dynamic_widths.get("analyzer_plot").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                        s.dynamic_widths.insert("analyzer_plot".to_string(), mw);
                    }
                })
                .child(canvas(wsh).w_full().h(sh_h)),
        )
        .child(
            text("BARK PERCEPTION SPECTRUM")
                .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                .color(theme.text_muted()),
        )
        .child(
            el().role("img")
                .label("Bark perception spectrum")
                .w_full()
                .h(bh)
                .radius(6.0)
                .fill(theme.input())
                .child(canvas(bsh).w_full().h(bh)),
        )
}

pub fn build_spatial_3d_radar(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let az_deg = node.param("azimuth", 0.0);
    let dist = node.param("distance", 1.0).clamp(0.2, 10.0);
    let elev_deg = node.param("elevation", 0.0).clamp(-90.0, 90.0);
    let speaker_mode = node.param("mode", 0.0) >= 0.5;
    let sp = &s.client.ext.spatial;

    let sz = 188.0_f32;
    let cx = sz * 0.5;
    let cy = sz * 0.5;
    let r_max = sz * 0.41;

    let dist_to_norm = |d: f64| -> f32 {
        let t = (d.clamp(0.2, 10.0).ln() - 0.2_f64.ln()) / (10.0_f64.ln() - 0.2_f64.ln());
        t.clamp(0.05, 1.0) as f32
    };
    let norm_to_dist = |n: f32| -> f64 {
        let t = n.clamp(0.05, 1.0) as f64;
        (0.2_f64.ln() + t * (10.0_f64.ln() - 0.2_f64.ln())).exp().clamp(0.2, 10.0)
    };

    let mut sh = Shape::new().view_box(sz, sz);
    if speaker_mode {
        let mut rear = Vec::with_capacity(28);
        rear.push([cx, cy]);
        for i in 0..=24 {
            let a = (i as f32 / 24.0) * std::f32::consts::PI;
            rear.push([cx + a.cos() * r_max, cy + a.sin() * r_max]);
        }
        sh = sh.fill(rear, set_alpha(theme.text_muted(), 0.14));
    }
    for ring in [0.33_f32, 0.66, 1.0] {
        let rr = r_max * ring;
        let mut p = Path::new();
        for step in 0..=48 {
            let a = (step as f32 / 48.0) * std::f32::consts::TAU;
            let pt = [cx + a.cos() * rr, cy + a.sin() * rr];
            p = if step == 0 { p.move_to(pt) } else { p.line_to(pt) };
        }
        sh = sh.stroke_path(&p, 1.0, LineCap::Butt, theme.plot_grid());
    }
    sh = sh.line([cx - r_max, cy], [cx + r_max, cy], 1.0, LineCap::Butt, theme.plot_grid());
    sh = sh.line([cx, cy - r_max], [cx, cy + r_max], 1.0, LineCap::Butt, theme.plot_grid());
    sh = fill_circle(sh, [cx, cy], 7.0, set_alpha(theme.text(), 0.35));

    if !sp.trail.is_empty() {
        let tn = sp.trail.len().max(1) as f32;
        for (i, &(taz, tdist)) in sp.trail.iter().enumerate() {
            let trad = (taz as f32).to_radians();
            let tr = dist_to_norm(tdist as f64) * r_max;
            let tx = cx + trad.sin() * tr;
            let ty = cy - trad.cos() * tr;
            let alpha = ((i + 1) as f32 / tn) * 0.45;
            sh = fill_circle(sh, [tx, ty], 3.5, set_alpha(theme.accent(), alpha));
        }
    }

    let rad = (az_deg as f32).to_radians();
    let norm_d = dist_to_norm(dist);
    let sx = cx + rad.sin() * (norm_d * r_max);
    let sy = cy - rad.cos() * (norm_d * r_max);
    sh = sh.line([cx, cy], [sx, sy], 1.8, LineCap::Round, set_alpha(theme.accent(), 0.55));
    sh = fill_circle(sh, [sx, sy], 8.0, theme.accent());
    sh = fill_circle(sh, [sx, sy], 3.0, Color::WHITE);

    let nid = node.id.clone();
    let radar = el()
        .key(format!("sp3d/radar/{}", node.id))
        .role("slider")
        .label("3D spatial azimuth and distance pad")
        .a11y_value(format!("Azimuth {az_deg:+.0}°, Distance {dist:.2} m"))
        .focusable(true)
        .size(sz, sz)
        .radius(sz * 0.5)
        .fill(theme.input())
        .border(1.0, theme.border())
        .cursor(Cursor::Grab)
        .help("Click or drag to place sound source (Shift = fine · Double-click = front center)")
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| {
            let apply_xy = |s: &mut AppState, px: f32, py: f32| {
                let dx = px - cx;
                let dy = cy - py;
                let az = dx.atan2(dy).to_degrees() as f64;
                let dist_n = ((dx * dx + dy * dy).sqrt() / r_max).clamp(0.05, 1.0);
                let dist_v = norm_to_dist(dist_n);
                s.proto.set_node_param(&mut s.client, &nid, "azimuth", (az * 10.0).round() / 10.0);
                s.proto.set_node_param(&mut s.client, &nid, "distance", (dist_v * 100.0).round() / 100.0);
            };
            match d.phase {
                Phase::Down => {
                    if d.clicks >= 2 {
                        s.proto.set_node_param(&mut s.client, &nid, "azimuth", 0.0);
                        s.proto.set_node_param(&mut s.client, &nid, "distance", 1.0);
                        s.spatial_drag_start = None;
                        d.data = -1.0;
                    } else {
                        let px = d.x.clamp(0.0, sz);
                        let py = d.y.clamp(0.0, sz);
                        s.spatial_drag_start = Some((px, py));
                        d.data = 1.0;
                        apply_xy(s, px, py);
                    }
                }
                Phase::Move => {
                    if d.data < 0.0 {
                        return;
                    }
                    let fine = tx.mods().shift || d.press_mods().shift;
                    let (start_x, start_y) = s.spatial_drag_start.unwrap_or((sx, sy));
                    let scale = if fine { 0.25 } else { 1.0 };
                    apply_xy(s, start_x + d.dx * scale, start_y + d.dy * scale);
                }
                Phase::Up => {
                    s.spatial_drag_start = None;
                }
            }
        })
        .child(canvas(sh).size(sz, sz))
        .child(text("FRONT").font(theme.ui_font(7.5, 700.0)).color(theme.text_muted()).absolute(cx - 14.0, 4.0))
        .child(text("BEHIND").font(theme.ui_font(7.5, 700.0)).color(theme.text_muted()).absolute(cx - 17.0, sz - 13.0))
        .child(text("L").font(theme.ui_font(8.0, 700.0)).color(theme.text_muted()).absolute(5.0, cy - 5.0))
        .child(text("R").font(theme.ui_font(8.0, 700.0)).color(theme.text_muted()).absolute(sz - 12.0, cy - 5.0))
        .child(text("10m").font(theme.ui_font(7.0, 500.0)).color(set_alpha(theme.text_muted(), 0.7)).absolute(cx + r_max * 0.72, cy - 11.0));

    let arc_w = 88.0_f32;
    let arc_h = sz;
    let arc_cx = 18.0_f32;
    let arc_cy = arc_h * 0.5;
    let arc_r = 62.0_f32;
    let mut esh = Shape::new().view_box(arc_w, arc_h);
    let mut ap = Path::new();
    for i in 0..=32 {
        let a = (-90.0 + (i as f32 / 32.0) * 180.0).to_radians();
        let pt = [arc_cx + a.cos() * arc_r, arc_cy - a.sin() * arc_r];
        ap = if i == 0 { ap.move_to(pt) } else { ap.line_to(pt) };
    }
    esh = esh.stroke_path(&ap, 1.5, LineCap::Round, theme.plot_grid());
    esh = esh.line([arc_cx, arc_cy], [arc_cx + arc_r, arc_cy], 1.0, LineCap::Butt, theme.plot_grid());
    esh = fill_circle(esh, [arc_cx, arc_cy], 5.5, set_alpha(theme.text(), 0.35));
    let el_rad = (elev_deg as f32).to_radians();
    let ex = arc_cx + el_rad.cos() * arc_r;
    let ey = arc_cy - el_rad.sin() * arc_r;
    esh = esh.line([arc_cx, arc_cy], [ex, ey], 1.8, LineCap::Round, set_alpha(theme.accent(), 0.6));
    esh = fill_circle(esh, [ex, ey], 7.0, theme.accent());
    esh = fill_circle(esh, [ex, ey], 2.5, Color::WHITE);

    let nid_elev = node.id.clone();
    let elev_arc = el()
        .key(format!("sp3d/elev-arc/{}", node.id))
        .role("slider")
        .label("3D elevation angle")
        .range_value(elev_deg, -90.0, 90.0)
        .a11y_value(format!("{elev_deg:+.0}°"))
        .focusable(true)
        .size(arc_w, arc_h)
        .radius(8.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .cursor(Cursor::ResizeNs)
        .help("Drag elevation arc (-90° to +90°, Shift = fine · Double-click = 0°)")
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {
                if d.clicks >= 2 {
                    s.proto.set_node_param(&mut s.client, &nid_elev, "elevation", 0.0);
                    d.data = f32::NAN;
                } else {
                    let dy = arc_cy - d.y;
                    let dx = (d.x - arc_cx).max(4.0);
                    let deg = dy.atan2(dx).to_degrees().clamp(-90.0, 90.0);
                    d.data = deg;
                    s.proto.set_node_param(&mut s.client, &nid_elev, "elevation", deg.round() as f64);
                }
            }
            Phase::Move => {
                if d.data.is_nan() {
                    return;
                }
                let fine = tx.mods().shift || d.press_mods().shift;
                let deg = if fine {
                    (d.data - d.dy * 0.25).clamp(-90.0, 90.0)
                } else {
                    let dy = arc_cy - d.y;
                    let dx = (d.x - arc_cx).max(4.0);
                    dy.atan2(dx).to_degrees().clamp(-90.0, 90.0)
                };
                s.proto.set_node_param(&mut s.client, &nid_elev, "elevation", deg.round() as f64);
            }
            Phase::Up => {}
        })
        .child(canvas(esh).size(arc_w, arc_h))
        .child(text("+90°").font(theme.ui_font(7.5, 700.0)).color(theme.text_muted()).absolute(4.0, 5.0))
        .child(text("0°").font(theme.ui_font(7.5, 700.0)).color(theme.text_muted()).absolute(4.0, arc_cy - 5.0))
        .child(text("-90°").font(theme.ui_font(7.5, 700.0)).color(theme.text_muted()).absolute(4.0, arc_h - 14.0));

    row().gap(16.0).center_y().child(radar).child(elev_arc)
}

/// Wraps an effect panel body in theme-authentic hardware chrome:
/// Studio 1973 walnut side cheeks and Studio 2003 corner Phillips screws.
pub fn wrap_effect_shell_chrome(s: &AppState, theme: &Theme, inner: El) -> El {
    let mut shell = apply_control_box(inner, &theme.skin.shell, None);
    for layer in backdrop_layers(&theme.skin.backdrops.shell, theme.skin.shell.radius, |rel| s.assets.image(rel)) {
        shell = shell.child(layer);
    }
    if theme.skin.cheek_width > 0.0 {
        let cw = theme.skin.cheek_width;
        let cr = theme.skin.cheek_radius;
        let mut left_cheek = el().w(cw).h_full().radius(cr).clip_rounded(cr);
        for layer in backdrop_layers(&theme.skin.backdrops.cheek_left, cr, |rel| s.assets.image(rel)) {
            left_cheek = left_cheek.child(layer);
        }
        let mut right_cheek = el().w(cw).h_full().radius(cr).clip_rounded(cr);
        for layer in backdrop_layers(&theme.skin.backdrops.cheek_right, cr, |rel| s.assets.image(rel)) {
            right_cheek = right_cheek.child(layer);
        }
        return row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .gap(0.0)
            .child(left_cheek)
            .child(shell.grow(1.0).min_w(0.0))
            .child(right_cheek);
    }
    shell
}

//! The Graphic EQ's sliders over its curve (`paramsPanel/panel.ts`, `.graphic-eq-controls`).

use super::*;
use crate::ui::number_box::{NumberBox, number_box};
use crate::ui::plots::draw_spectrum;

const DEFAULT_FREQS: [f64; 10] = [31.0, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
const TRACK_H: f32 = 132.0;
const THUMB: f32 = 14.0;
const PAD: f32 = 16.0;
const PAD_MIN: f32 = 4.0;
const COLUMN_GAP: f32 = 2.0;
/// What a column asks for, which widens the panel where the stage has the room.
const COLUMN_W: f32 = 80.0;
/// The narrowest column with room for the units after its numbers.
const UNITS_MIN: f32 = 56.0;

struct Band {
    param: EffectParamInfo,
    freq_param: Option<EffectParamInfo>,
    freq: f64,
    gain: f64,
    /// How far the frequency may go before it meets a neighbour's.
    freq_range: (f64, f64),
}

/// The bands in use: the first `bandCount`, less those turned off.
fn active_bands(node: &GraphNode, info: &EffectTypeInfo) -> Vec<Band> {
    // What is not set counts as the WebView counts it: all ten bands, each one on.
    let value = |key: &str, fallback: f64| node.param(key, fallback);
    let count = value("bandCount", 10.0).round().clamp(1.0, 10.0) as usize;
    let freq_of = |i: usize| value(&format!("band{}Freq", i + 1), DEFAULT_FREQS[i]);
    (0..count)
        .filter(|i| value(&format!("band{}Enabled", i + 1), 1.0) >= 0.5)
        .filter_map(|i| {
            let param = info.find_param(&format!("band{}Gain", i + 1))?.clone();
            let low = if i > 0 { (freq_of(i - 1) + 1.0).ceil() } else { 20.0 };
            let high = if i + 1 < count {
                (freq_of(i + 1) - 1.0).floor()
            } else {
                20_000.0
            };
            Some(Band {
                gain: node.param(&param.key, param.default_value),
                param,
                freq_param: info.find_param(&format!("band{}Freq", i + 1)).cloned(),
                freq: freq_of(i),
                freq_range: if low <= high { (low, high) } else { (20.0, 20_000.0) },
            })
        })
        .collect()
}

/// Where a frequency is across the sliders, which stand at even steps whatever their frequencies:
/// by its log between the two nearest, and on past the ends at the same rate.
fn anchored_x(anchors: &[(f64, f32)], hz: f64) -> Option<f32> {
    if anchors.len() < 2 || anchors.windows(2).any(|w| w[1].0 <= w[0].0) {
        return None;
    }

    let last = anchors.len() - 2;
    let i = anchors[1..=last].iter().take_while(|a| hz > a.0).count();
    let ((f0, x0), (f1, x1)) = (anchors[i], anchors[i + 1]);
    Some(x0 + ((hz / f0).ln() / (f1 / f0).ln()) as f32 * (x1 - x0))
}

pub(super) fn build_graphic_eq_rack(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let bands = active_bands(node, info);
    let card_w = s.dynamic_widths.get("geq_card").copied().unwrap_or(640.0).max(200.0);
    // Always one row, as in the WebView: the bands share the width there is, and a narrow card
    // gives its side margins to them.
    let side_pad = (card_w * 0.02).clamp(PAD_MIN, PAD);
    let count = bands.len().max(1) as f32;
    let col_w = (card_w - side_pad * 2.0 - COLUMN_GAP * (count - 1.0)) / count;
    let columns = bands.iter().map(|b| band_column(s, node, b, col_w, theme));
    let sliders = row().w_full().gap(COLUMN_GAP).children(columns);
    let reset_keys: Vec<String> = bands.iter().map(|b| b.param.key.clone()).collect();
    let nid = node.id.clone();
    let reset = skinned_button(
        "geq/reset",
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(tr("common.reset")),
        None,
        27.0,
        11.0,
        false,
        move |s| {
            for key in &reset_keys {
                s.proto.set_node_param(&mut s.client, &nid, key, 0.0);
            }

            s.request_response_if_needed();
        },
    )
    .help(tr("effects.resetAllBandGainsTo"));
    let content = col()
        .w_full()
        .px(side_pad)
        .py(PAD)
        .gap(12.0)
        .child(row().w_full().child(spacer()).child(reset))
        .child(sliders);

    // The row of sliders is the axis the curve is drawn on.
    let card_h = s.dynamic_widths.get("geq_card_h").copied().unwrap_or(250.0);
    let anchors: Vec<(f64, f32)> = bands
        .iter()
        .enumerate()
        .map(|(i, b)| (b.freq, side_pad + col_w * (i as f32 + 0.5) + COLUMN_GAP * i as f32))
        .collect();
    let backdrop = backdrop(s, node, &anchors, [card_w, card_h], theme);
    let card = el()
        .key(format!("geq/card/{}", node.id))
        .w_full()
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let known = |s: &AppState, key: &str| s.dynamic_widths.get(key).copied().unwrap_or(0.0);

            if (known(s, "geq_card") - r[2]).abs() > 1.0 || (known(s, "geq_card_h") - r[3]).abs() > 1.0 {
                s.dynamic_widths.insert("geq_card".to_string(), r[2]);
                s.dynamic_widths.insert("geq_card_h".to_string(), r[3]);
            } else {
                tx.live_only();
            }
        })
        .children(backdrop.map(|sh| {
            el().absolute(0.0, 0.0)
                .size(card_w, card_h)
                .opacity(0.5)
                .child(canvas(sh).size(card_w, card_h))
        }))
        .child(content);
    apply_control_box(card, &theme.skin.group, None).clip_rounded(theme.corner(theme.skin.group.radius))
}

/// The grid, the live spectrum and the curve the engine reports, faint behind the sliders.
fn backdrop(s: &AppState, node: &GraphNode, anchors: &[(f64, f32)], size: [f32; 2], theme: &Theme) -> Option<Shape> {
    const EDGE: f32 = 8.0;
    let [w, h] = size;
    let (right, plot_h) = (w - EDGE, h - EDGE * 2.0);
    anchored_x(anchors, 1000.0)?;
    let to_x = |hz: f64| anchored_x(anchors, hz).unwrap_or(0.0);
    let to_y = |db: f64| EDGE + ((18.0 - db.clamp(-18.0, 18.0)) / 36.0) as f32 * plot_h;
    let grid = theme.plot_grid();
    let mut sh = Shape::new().view_box(w, h);

    for db in [-18.0, -9.0, 0.0, 9.0, 18.0] {
        sh = sh.line([EDGE, to_y(db)], [right, to_y(db)], 1.0, LineCap::Butt, grid);
    }

    for hz in [
        20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0,
    ] {
        let x = to_x(hz);

        if (EDGE..=right).contains(&x) {
            sh = sh.line([x, EDGE], [x, h - EDGE], 1.0, LineCap::Butt, grid);
        }
    }

    sh = draw_spectrum(
        sh,
        &s.client.spectrum_freqs,
        &s.client.spectrum_bins,
        &to_x,
        [EDGE, EDGE, w - EDGE * 2.0, plot_h],
        Some(theme),
        theme.plot_spectrum_line(),
    );

    if let Some(rc) = s.client.response_curve.as_ref().filter(|rc| rc.node_id == node.id) {
        let points: Vec<[f32; 2]> = rc
            .freqs_hz
            .iter()
            .zip(&rc.mags_db)
            .map(|(&hz, &db)| [to_x(hz), to_y(db)])
            .filter(|p| (EDGE..=right).contains(&p[0]))
            .collect();

        if points.len() > 1 {
            sh = sh.stroke(points, 2.0, theme.plot_curve());
        }
    }

    Some(sh)
}

fn band_column(s: &AppState, node: &GraphNode, band: &Band, col_w: f32, theme: &Theme) -> El {
    let p = &band.param;
    // Too narrow for the units, the numbers take the column; narrower still, their type shrinks.
    let units = col_w >= UNITS_MIN;
    let field_w = |wide: f32| if units { wide } else { col_w.min(40.0) };
    let size = if units { 10.0 } else { (col_w * 0.31).clamp(8.0, 10.0) };
    let (nid, key) = (node.id.clone(), p.key.clone());
    let gain = number_box(
        s,
        theme,
        &NumberBox {
            key: format!("geq/g/{}/{}", node.id, p.key),
            value: format!("{:.1}", band.gain),
            unit: if units { "dB" } else { "" },
            label: tr("customEffects.bandGainDb"),
            width: field_w(36.0),
            size,
            min: p.min_value,
            max: p.max_value,
        },
        move |s, v| {
            s.proto.set_node_param(&mut s.client, &nid, &key, v);
            s.request_response_if_needed();
        },
    );

    let freq = match &band.freq_param {
        Some(fp) => {
            let (nid, key) = (node.id.clone(), fp.key.clone());
            number_box(
                s,
                theme,
                &NumberBox {
                    key: format!("geq/f/{}/{}", node.id, fp.key),
                    value: format!("{:.0}", band.freq),
                    unit: if units { "Hz" } else { "" },
                    label: tr("customEffects.bandFrequencyHz"),
                    width: field_w(40.0),
                    size,
                    min: band.freq_range.0,
                    max: band.freq_range.1,
                },
                move |s, v| {
                    s.proto.set_node_param(&mut s.client, &nid, &key, v.round());
                    s.request_response_if_needed();
                },
            )
        }
        None => text(if units {
            format!("{:.0} Hz", band.freq)
        } else {
            format!("{:.0}", band.freq)
        })
        .font(theme.ui_font(size, 600.0))
        .color(theme.text_secondary()),
    };

    col()
        .w(COLUMN_W)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .items_center()
        .gap(6.0)
        .child(gain)
        .child(fader(s, node, band, theme))
        .child(freq)
}

fn fader(s: &AppState, node: &GraphNode, band: &Band, theme: &Theme) -> El {
    let p = &band.param;
    let norm = norm_from_value(p, band.gain) as f32;
    let travel = TRACK_H - THUMB;
    let thumb_y = (1.0 - norm) * travel;
    let key = format!("geq/fader/{}/{}", node.id, p.key);
    let (nid_drag, p_drag) = (node.id.clone(), p.clone());
    let (nid_wheel, p_wheel, key_wheel) = (node.id.clone(), p.clone(), key.clone());
    let track = |colour: Color, top: f32| {
        el().absolute(11.0, top)
            .w(6.0)
            .h(TRACK_H - top)
            .radius(3.0)
            .fill(colour)
    };
    let slider = el()
        .key(key)
        .w(28.0)
        .h(TRACK_H)
        .cursor(Cursor::ResizeNs)
        .help(tr_args(
            "customEffects.hzDbDragShiftFine",
            &[
                ("freq", &format!("{:.0}", band.freq)),
                ("val", &format!("{:+.1}", band.gain)),
            ],
        ))
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {
                if d.clicks >= 2 {
                    s.proto
                        .set_node_param(&mut s.client, &nid_drag, &p_drag.key, p_drag.default_value);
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
                let denom = if fine { travel * 5.0 } else { travel };
                let t = f64::from((d.data - d.dy / s.stage_zoom.drawn() / denom).clamp(0.0, 1.0));
                let v = value_from_norm(&p_drag, t);
                s.proto.set_node_param(&mut s.client, &nid_drag, &p_drag.key, v);
                s.request_response_if_needed();
            }
            Phase::Up => {}
        })
        .on_wheel(move |s: &mut AppState, wheel: rune::WheelEvent, _tx: &mut Tx| {
            let shown = s
                .client
                .active_preset
                .as_ref()
                .and_then(|preset| preset.graph.find_node(&nid_wheel))
                .and_then(|n| n.params.get(&p_wheel.key).copied())
                .map_or(norm, |v| norm_from_value(&p_wheel, v) as f32);
            let Some(next) = crate::ui::widgets::wheel_target(s, &key_wheel, shown, &wheel) else {
                return false;
            };
            let v = value_from_norm(&p_wheel, f64::from(next));
            s.proto.set_node_param(&mut s.client, &nid_wheel, &p_wheel.key, v);
            s.request_response_if_needed();
            true
        })
        .child(track(argb(0x337D8CAA), 0.0).border(1.0, argb(0x33B9C7E4)))
        .child(track(theme.accent(), thumb_y + THUMB / 2.0))
        .child(
            el().absolute(14.0 - THUMB / 2.0, thumb_y)
                .size(THUMB, THUMB)
                .radius(THUMB / 2.0)
                .fill(theme.accent()),
        );
    with_midi_learn(
        slider,
        crate::midi_address::node_param_address(&s.client, &node.id, &p.key),
        tr_args("customEffects.graphicEqHz", &[("freq", &format!("{:.0}", band.freq))]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frequency_sits_over_its_own_slider() {
        let anchors = [(100.0, 10.0), (200.0, 20.0), (800.0, 30.0)];
        assert_eq!(anchored_x(&anchors, 200.0), Some(20.0));
        assert_eq!(anchored_x(&anchors, 400.0), Some(25.0));
        // Past the ends at the nearest pair's rate.
        assert_eq!(anchored_x(&anchors, 50.0), Some(0.0));
        assert_eq!(anchored_x(&anchors, 3200.0), Some(40.0));
        assert_eq!(anchored_x(&anchors[..1], 100.0), None);
        assert_eq!(anchored_x(&[(200.0, 0.0), (100.0, 9.0)], 100.0), None);
    }
}

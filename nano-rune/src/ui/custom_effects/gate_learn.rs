//! Learn on a Noise Gate or Multi-band Gate (`core/ui/ts/gateLearn.ts`, `gateLearnPanel.ts`): the
//! noise it heard against its threshold, one meter for each band of the Multi-band Gate.

use super::*;
use crate::ui::plots::plot_card;

const BAND_LABELS: [&str; 6] = ["< 150 Hz", "150–400", "400–1k", "1k–2.5k", "2.5k–6k", "> 6 kHz"];
const LABEL_W: f32 = 56.0;
const LABEL_GAP: f32 = 6.0;
/// The engine sends no noise floor before a listen ends.
const NO_LEVEL: f64 = -119.0;

fn format_db(v: f64) -> String {
    format!("{:.0} dB", v.round()).replace('-', "\u{2212}")
}

/// The line beside Learn. `floor_db` is the bottom of the meter: quieter noise reads as under it.
pub fn gate_learn_status(gl: &GateLearnState, floor_db: f64, is_multiband: bool) -> String {
    let under = || tr_args("app.under", &[("level", &format_db(floor_db))]);

    match gl.state.as_str() {
        "listening" => tr("app.listeningKeepTheStringsQuiet").to_string(),
        "done" if is_multiband => {
            let loudest = gl.bands_floor_db.iter().copied().fold(f64::NEG_INFINITY, f64::max);

            if loudest < NO_LEVEL {
                return tr("app.thresholdsSet").to_string();
            }

            let noise = if loudest < floor_db {
                under()
            } else {
                tr_args("app.upTo", &[("loudest", &format_db(loudest))])
            };
            tr_args("app.noiseEachBandsThresholdSet", &[("noise", &noise)])
        }
        "done" => {
            if gl.noise_floor_db < NO_LEVEL {
                return tr("app.thresholdSet").to_string();
            }

            let noise = if gl.noise_floor_db < floor_db {
                under()
            } else {
                format_db(gl.noise_floor_db)
            };
            tr_args(
                "app.noiseThresholdSetTo",
                &[("noise", &noise), ("thresholdDb", &format_db(gl.threshold_db))],
            )
        }
        "failed" => match gl.reason.as_str() {
            "playing" => tr("app.heardPlayingMuteTheStrings"),
            "noSignal" => tr("app.noAudioReachedTheGate"),
            _ => tr("app.thisGateIsNotIn"),
        }
        .to_string(),
        "cancelled" => tr("app.learnCancelled").to_string(),
        _ => tr("app.muteTheStringsThenLearn").to_string(),
    }
}

/// One meter's levels, 0 to 1 along it.
struct Meter {
    threshold: f32,
    close: f32,
    noise: Option<f32>,
    level: f32,
}

fn meter_el(m: &Meter, w: f32, h: f32, listening: Option<f32>, theme: &Theme) -> El {
    let mut meter = el()
        .w(w)
        .h(h)
        .radius(6.0)
        .fill(set_alpha(Color::BLACK, 0.28))
        .border(1.0, theme.border())
        .clip_rounded(6.0);

    if let Some(noise) = m.noise {
        // Hatched, so it does not read as a level.
        let noise_w = noise * w;
        let mut sh = Shape::new()
            .view_box(noise_w.max(1.0), h)
            .rect([0.0, 0.0, noise_w, h], argb(0x33E8A050));
        let mut x = -h;

        while x < noise_w {
            let stripe = [[x + h, 0.0], [x + h + 5.7, 0.0], [x + 5.7, h], [x, h]];
            sh = sh.fill(stripe.to_vec(), argb(0x33E8A050));
            x += 11.3;
        }

        meter = meter.child(
            el().absolute(0.0, 0.0)
                .w(noise_w)
                .h(h)
                .clip_rounded(0.0)
                .child(canvas(sh).size(noise_w.max(1.0), h)),
        );
    }

    if m.threshold > m.close {
        meter = meter.child(
            el().absolute(m.close * w, 0.0)
                .w((m.threshold - m.close) * w)
                .h(h)
                .fill(set_alpha(theme.accent(), 0.22)),
        );
    }

    meter = meter.child(
        el().absolute(m.threshold * w - 1.0, 0.0)
            .w(2.0)
            .h(h)
            .fill(theme.accent()),
    );

    if let Some(progress) = listening {
        meter = meter
            .child(
                el().absolute(0.0, 3.0)
                    .w(m.level * w)
                    .h(h - 6.0)
                    .radius(2.0)
                    .fill(argb(0x80F0F0F8)),
            )
            .child(el().absolute(0.0, h - 2.0).w(progress * w).h(2.0).fill(theme.text()));
    }

    meter
}

pub(super) fn build_gate_learn_panel(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    theme: &Theme,
    is_multiband: bool,
) -> El {
    let idle = GateLearnState::default();
    let latest = &s.client.ext.gate_learn;
    let gl = if latest.node_id == node.id { latest } else { &idle };
    let listening = gl.state == "listening";

    let param = |key: &str, fallback: f64| {
        let default = info.find_param(key).map_or(fallback, |p| p.default_value);
        node.param(key, default)
    };
    let (first_key, fallback_range) = if is_multiband {
        ("threshold1", (-96.0, 0.0))
    } else {
        ("threshold", (-80.0, 0.0))
    };
    let (min_db, max_db) = info
        .find_param(first_key)
        .map_or(fallback_range, |p| (p.min_value, p.max_value));
    let frac = move |db: f64| ((db - min_db) / (max_db - min_db).max(1.0)).clamp(0.0, 1.0) as f32;

    let full_w = s.dynamic_widths.get("gate_learn").copied().unwrap_or(560.0).max(160.0);
    let progress = listening.then_some(gl.progress.clamp(0.0, 1.0) as f32);
    let noise = |db: f64| (db > NO_LEVEL).then(|| frac(db));

    let meters = if is_multiband {
        let offset = param("offset", 0.0);
        let rows = BAND_LABELS.iter().enumerate().map(|(i, label)| {
            let threshold = frac(param(&format!("threshold{}", i + 1), -65.0) + offset);
            let meter = Meter {
                threshold,
                close: threshold,
                noise: gl.bands_floor_db.get(i).and_then(|&db| noise(db)),
                level: gl.bands_level_db.get(i).map_or(0.0, |&db| frac(db)),
            };
            row()
                .gap(LABEL_GAP)
                .center_y()
                .child(
                    row().w(LABEL_W).justify_end().child(
                        text(*label)
                            .font(theme.ui_font(9.0, 400.0))
                            .color(theme.text_secondary()),
                    ),
                )
                .child(meter_el(&meter, full_w - LABEL_W - LABEL_GAP, 12.0, progress, theme))
        });
        col().w_full().gap(4.0).children(rows)
    } else {
        let threshold_db = param("threshold", -60.0);
        let meter = Meter {
            threshold: frac(threshold_db),
            close: frac(threshold_db - param("hysteresis", 4.0).max(0.0)),
            noise: noise(gl.noise_floor_db).filter(|_| !gl.state.is_empty()),
            level: frac(gl.level_db),
        };
        col().w_full().child(meter_el(&meter, full_w, 18.0, progress, theme))
    };
    let meters = meters.on_layout_tx(|s: &mut AppState, r, tx| {
        if (s.dynamic_widths.get("gate_learn").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
            s.dynamic_widths.insert("gate_learn".to_string(), r[2]);
        } else {
            tx.live_only();
        }
    });

    let end = |db: f64| {
        text(format_db(db))
            .font(theme.ui_font(9.0, 400.0))
            .color(theme.text_secondary())
    };
    let scale = row()
        .w_full()
        .pl(if is_multiband { LABEL_W + LABEL_GAP } else { 0.0 })
        .child(end(min_db))
        .child(spacer())
        .child(end(max_db));

    let nid = node.id.clone();
    let was_bypassed = !node.enabled;
    let learns = if is_multiband {
        tr("effects.eachBandsThreshold")
    } else {
        tr("app.threshold2")
    };
    let accent = theme.accent();
    let button = el()
        .key(format!("gl/btn/{}", node.id))
        .min_w(64.0)
        .px(10.0)
        .py(4.0)
        .center()
        .radius(999.0)
        .border(1.0, accent)
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("button")
        .help(tr_args("app.muteTheStringsThenListen", &[("learns", &learns)]))
        .child(
            text(if listening {
                tr("common.cancel")
            } else {
                tr("common.learn")
            })
            .font(theme.ui_font(11.0, 600.0))
            .color(if listening { theme.bg() } else { theme.text() }),
        )
        .on_press(move |s: &mut AppState| {
            // A bypassed gate hears nothing.
            if !listening && was_bypassed {
                s.proto.set_node_bypassed(&mut s.client, &nid, false);
            }

            s.gate_learn_preset_id = s
                .client
                .active_preset
                .as_ref()
                .map(|p| p.id.clone())
                .unwrap_or_default();
            s.proto
                .gate_learn(if listening { "cancel" } else { "start" }, "preset", &nid);
        });
    let button = if listening {
        button.fill(accent)
    } else {
        button.hover_fill(set_alpha(accent, 0.2))
    };
    let status = text(gate_learn_status(gl, min_db, is_multiband))
        .font(theme.ui_font(11.0, 400.0))
        .color(if gl.state == "failed" {
            theme.warning()
        } else {
            theme.text_secondary()
        })
        .wrap()
        .grow(1.0)
        .min_w(0.0);
    let title = if is_multiband {
        tr("effects.noiseFloorByBand")
    } else {
        tr("common.noiseFloor")
    };
    let body = col()
        .w_full()
        .gap(4.0)
        .child(meters)
        .child(scale)
        .child(row().w_full().gap(8.0).center_y().child(button).child(status));
    plot_card(theme, title, None, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_line_says_what_was_heard() {
        let state = |state: &str| GateLearnState {
            state: state.into(),
            noise_floor_db: -62.4,
            threshold_db: -56.0,
            ..Default::default()
        };
        assert_eq!(
            gate_learn_status(&state(""), -80.0, false),
            tr("app.muteTheStringsThenLearn")
        );
        let done = gate_learn_status(&state("done"), -80.0, false);
        assert!(
            done.contains("\u{2212}62 dB") && done.contains("\u{2212}56 dB"),
            "{done}"
        );
        let quiet = gate_learn_status(&state("done"), -50.0, false);
        assert!(quiet.contains("\u{2212}50 dB"), "{quiet}");
        let failed = GateLearnState {
            reason: "playing".into(),
            ..state("failed")
        };
        assert_eq!(
            gate_learn_status(&failed, -80.0, false),
            tr("app.heardPlayingMuteTheStrings")
        );
    }

    #[test]
    fn a_multiband_listen_reports_its_loudest_band() {
        let gl = GateLearnState {
            state: "done".into(),
            bands_floor_db: vec![-120.0, -71.0, -64.0],
            ..Default::default()
        };
        assert!(gate_learn_status(&gl, -96.0, true).contains("\u{2212}64 dB"));
    }
}

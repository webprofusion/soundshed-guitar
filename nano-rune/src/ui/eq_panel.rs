//! Unified 4-band Parametric EQ modal shared by Global EQ (`control_bar`) and Practice Tool
//! Backing Track EQ (`jam`). Both use the same 920 px layout, interactive curve + Q-wing plot,
//! and 4 band cards (Low, Low-Mid, High-Mid, High).

use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::theme::{Theme, argb};
use crate::ui::plots;
use crate::ui::scroll_bar::ScrollBar;
use crate::ui::widgets::{ButtonLook, dropdown, rotary_knob_editable, skinned_button, toggle_switch};
use rune::{El, col, el, row, spacer, text};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eq4Target {
    Global,
    Practice,
}

pub struct Eq4BandSpec {
    pub label_key: &'static str,
    pub short_label: &'static str,
    pub gain_key: &'static str,
    pub freq_key: &'static str,
    pub q_key: &'static str,
    pub fmin: f64,
    pub fmax: f64,
    pub fdef: f64,
    pub qdef: f64,
}

pub const EQ4_BAND_SPECS: [Eq4BandSpec; 4] = [
    Eq4BandSpec {
        label_key: "common.low",
        short_label: "L",
        gain_key: "eq.lowGain",
        freq_key: "eq.lowFreq",
        q_key: "eq.lowQ",
        fmin: 20.0,
        fmax: 500.0,
        fdef: 100.0,
        qdef: 0.707,
    },
    Eq4BandSpec {
        label_key: "common.lowMid",
        short_label: "LM",
        gain_key: "eq.lowMidGain",
        freq_key: "eq.lowMidFreq",
        q_key: "eq.lowMidQ",
        fmin: 100.0,
        fmax: 2000.0,
        fdef: 400.0,
        qdef: 1.0,
    },
    Eq4BandSpec {
        label_key: "common.highMid",
        short_label: "HM",
        gain_key: "eq.highMidGain",
        freq_key: "eq.highMidFreq",
        q_key: "eq.highMidQ",
        fmin: 500.0,
        fmax: 8000.0,
        fdef: 2000.0,
        qdef: 1.0,
    },
    Eq4BandSpec {
        label_key: "common.high",
        short_label: "H",
        gain_key: "eq.highGain",
        freq_key: "eq.highFreq",
        q_key: "eq.highQ",
        fmin: 2000.0,
        fmax: 16000.0,
        fdef: 8000.0,
        qdef: 0.707,
    },
];

impl Eq4Target {
    pub fn key_prefix(self) -> &'static str {
        match self {
            Self::Global => "geq",
            Self::Practice => "pteq",
        }
    }

    pub fn enabled(self, s: &AppState) -> bool {
        match self {
            Self::Global => s.client.global_chain.eq_enabled,
            Self::Practice => s.client.ext.practice.eq_enabled,
        }
    }

    pub fn band(self, s: &AppState, idx: usize) -> (f64, f64, f64) {
        match self {
            Self::Global => {
                let b = &s.client.global_chain.eq_bands[idx];
                (b.gain_db, b.freq_hz, b.q)
            }
            Self::Practice => {
                let pt = &s.client.ext.practice;
                (pt.eq_bands_db[idx], pt.eq_freqs[idx], pt.eq_qs[idx])
            }
        }
    }

    pub fn shapes(self, s: &AppState) -> (i32, i32) {
        match self {
            Self::Global => (s.client.global_chain.eq_low_shape, s.client.global_chain.eq_high_shape),
            Self::Practice => (s.client.ext.practice.eq_low_shape, s.client.ext.practice.eq_high_shape),
        }
    }

    pub fn set_gain(self, s: &mut AppState, idx: usize, gain_db: f64) {
        let g = gain_db.clamp(-12.0, 12.0);

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].gain_db = g;
                s.proto.set_global_chain_param(EQ4_BAND_SPECS[idx].gain_key, json!(g));
            }
            Self::Practice => {
                s.client.ext.practice.eq_bands_db[idx] = g;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn set_freq(self, s: &mut AppState, idx: usize, freq_hz: f64) {
        let spec = &EQ4_BAND_SPECS[idx];
        let hz = freq_hz.clamp(spec.fmin, spec.fmax);

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].freq_hz = hz;
                s.proto.set_global_chain_param(spec.freq_key, json!(hz));
            }
            Self::Practice => {
                s.client.ext.practice.eq_freqs[idx] = hz;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn set_q(self, s: &mut AppState, idx: usize, q: f64) {
        let qv = q.clamp(0.1, 10.0);

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].q = qv;
                s.proto.set_global_chain_param(EQ4_BAND_SPECS[idx].q_key, json!(qv));
            }
            Self::Practice => {
                s.client.ext.practice.eq_qs[idx] = qv;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn set_freq_and_gain(self, s: &mut AppState, idx: usize, freq_hz: f64, gain_db: f64) {
        let spec = &EQ4_BAND_SPECS[idx];
        let hz = freq_hz.clamp(spec.fmin, spec.fmax);
        let g = gain_db.clamp(-12.0, 12.0);

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].freq_hz = hz;
                s.client.global_chain.eq_bands[idx].gain_db = g;
                s.proto.set_global_chain_param(spec.freq_key, json!(hz));
                s.proto.set_global_chain_param(spec.gain_key, json!(g));
            }
            Self::Practice => {
                s.client.ext.practice.eq_freqs[idx] = hz;
                s.client.ext.practice.eq_bands_db[idx] = g;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn reset_band(self, s: &mut AppState, idx: usize) {
        let spec = &EQ4_BAND_SPECS[idx];

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].freq_hz = spec.fdef;
                s.client.global_chain.eq_bands[idx].gain_db = 0.0;
                s.client.global_chain.eq_bands[idx].q = spec.qdef;
                s.proto.set_global_chain_param(spec.freq_key, json!(spec.fdef));
                s.proto.set_global_chain_param(spec.gain_key, json!(0.0));
                s.proto.set_global_chain_param(spec.q_key, json!(spec.qdef));
            }
            Self::Practice => {
                s.client.ext.practice.eq_freqs[idx] = spec.fdef;
                s.client.ext.practice.eq_bands_db[idx] = 0.0;
                s.client.ext.practice.eq_qs[idx] = spec.qdef;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn set_shape(self, s: &mut AppState, is_low: bool, shape: i32) {
        match self {
            Self::Global => {
                if is_low {
                    s.client.global_chain.eq_low_shape = shape;
                } else {
                    s.client.global_chain.eq_high_shape = shape;
                }

                s.proto
                    .set_global_chain_param(if is_low { "eq.lowShape" } else { "eq.highShape" }, json!(shape));
            }
            Self::Practice => {
                if is_low {
                    s.client.ext.practice.eq_low_shape = shape;
                } else {
                    s.client.ext.practice.eq_high_shape = shape;
                }

                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn toggle_enabled(self, s: &mut AppState) {
        match self {
            Self::Global => {
                s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
                let on = s.client.global_chain.eq_enabled;
                s.proto.set_global_chain_param("eq.enabled", json!(on));
            }
            Self::Practice => {
                s.client.ext.practice.eq_enabled = !s.client.ext.practice.eq_enabled;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn reset_all(self, s: &mut AppState) {
        match self {
            Self::Global => {
                for (i, spec) in EQ4_BAND_SPECS.iter().enumerate() {
                    s.client.global_chain.eq_bands[i].gain_db = 0.0;
                    s.client.global_chain.eq_bands[i].freq_hz = spec.fdef;
                    s.client.global_chain.eq_bands[i].q = spec.qdef;
                    s.proto.set_global_chain_param(spec.gain_key, json!(0.0));
                    s.proto.set_global_chain_param(spec.freq_key, json!(spec.fdef));
                    s.proto.set_global_chain_param(spec.q_key, json!(spec.qdef));
                }

                s.client.global_chain.eq_low_shape = 0;
                s.client.global_chain.eq_high_shape = 0;
                s.proto.set_global_chain_param("eq.lowShape", json!(0));
                s.proto.set_global_chain_param("eq.highShape", json!(0));
            }
            Self::Practice => {
                s.client.ext.practice.eq_bands_db = [0.0; 4];
                s.client.ext.practice.eq_freqs = [100.0, 400.0, 2000.0, 8000.0];
                s.client.ext.practice.eq_qs = [0.707, 1.0, 1.0, 0.707];
                s.client.ext.practice.eq_low_shape = 0;
                s.client.ext.practice.eq_high_shape = 0;
                s.proto.send_practice_eq(&s.client.ext.practice);
                s.proto.practice_project_action(json!({ "action": "resetEq" }));
            }
        }
    }

    fn close(self, s: &mut AppState) {
        match self {
            Self::Global => s.global_eq_open = false,
            Self::Practice => s.practice_eq_modal_open = false,
        }
    }
}

/// Renders either the Global 4-Band EQ modal or the Practice Tool Backing Track EQ modal.
pub fn build_eq4_modal_overlay(s: &AppState, theme: &Theme, target: Eq4Target) -> El {
    let px = target.key_prefix();
    let enabled = target.enabled(s);
    let (low_shape, high_shape) = target.shapes(s);
    let card_w = s.fit_w(920.0);
    let narrow = s.is_narrow();
    let mut bands_row = row().w_full().justify_around().gap(8.0);

    if card_w < 860.0 {
        bands_row = bands_row.flex_wrap();
    }

    for (idx, spec) in EQ4_BAND_SPECS.iter().enumerate() {
        let (gain_db, freq_hz, q_val) = target.band(s, idx);
        let fmin = spec.fmin;
        let fmax = spec.fmax;
        let f_norm = ((freq_hz.max(fmin) / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let f_def_norm = ((spec.fdef / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let q_norm = ((q_val - 0.1) / 9.9).clamp(0.0, 1.0) as f32;
        let q_def_norm = ((spec.qdef - 0.1) / 9.9).clamp(0.0, 1.0) as f32;
        let freq_txt = if freq_hz >= 1000.0 {
            tr_args("common.hz", &[("value", &format!("{:.2}k", freq_hz / 1000.0))])
        } else {
            tr_args("common.hz", &[("value", &format!("{:.0}", freq_hz))])
        };
        let clean_gain = if gain_db.abs() < 0.05 { 0.0 } else { gain_db };

        let knobs = row()
            .gap(8.0)
            .justify_center()
            .child(rotary_knob_editable(
                s,
                &format!("{px}/gain/{idx}"),
                theme,
                34.0,
                ((gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                0.5,
                tr("common.gain"),
                &format!("{clean_gain:+.1} dB"),
                format!("{clean_gain:.1}"),
                None,
                move |s, norm| target.set_gain(s, idx, (norm as f64) * 24.0 - 12.0),
                move |s, v| target.set_gain(s, idx, v),
            ))
            .child(rotary_knob_editable(
                s,
                &format!("{px}/freq/{idx}"),
                theme,
                28.0,
                f_norm,
                f_def_norm,
                tr("common.freq"),
                &freq_txt,
                format!("{freq_hz:.0}"),
                None,
                move |s, norm| target.set_freq(s, idx, fmin * (fmax / fmin).powf(norm as f64)),
                move |s, v| target.set_freq(s, idx, v),
            ))
            .child(rotary_knob_editable(
                s,
                &format!("{px}/q/{idx}"),
                theme,
                26.0,
                q_norm,
                q_def_norm,
                "Q",
                &format!("{q_val:.2}"),
                format!("{q_val:.2}"),
                None,
                move |s, norm| target.set_q(s, idx, 0.1 + (norm as f64) * 9.9),
                move |s, v| target.set_q(s, idx, v),
            ));

        let mut head = row().w_full().h(28.0).center_y().justify_center().gap(8.0).child(
            text(tr(spec.label_key).to_uppercase())
                .font(theme.ui_font(10.5, 700.0).tracking(0.8))
                .color(theme.text_secondary()),
        );

        if idx == 0 || idx == 3 {
            let is_low = idx == 0;
            let shape_val = if is_low { low_shape } else { high_shape };
            head = head.child(dropdown(
                &format!("{px}/shape/{idx}"),
                s,
                theme,
                if shape_val >= 1 {
                    tr("common.bell")
                } else {
                    tr("common.shelf")
                },
                Some(90.0),
                26.0,
                vec![
                    DropdownItem::new(tr("common.shelf"), shape_val < 1),
                    DropdownItem::new(tr("common.bell"), shape_val >= 1),
                ],
                move |s, pick| target.set_shape(s, is_low, if pick == 1 { 1 } else { 0 }),
            ));
        }

        let band_col = col()
            .items_center()
            .gap(10.0)
            .padding(10.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .opacity(if enabled { 1.0 } else { 0.55 })
            .child(head)
            .child(el().w_full().h(1.0).fill(theme.border()))
            .child(knobs);

        bands_row = bands_row.child(if narrow {
            band_col.w_full()
        } else if card_w >= 860.0 {
            band_col.grow(1.0).min_w(0.0)
        } else {
            band_col
        });
    }

    let title = match target {
        Eq4Target::Global => tr("common.globalEq"),
        Eq4Target::Practice => tr("common.backingTrackEq"),
    };

    let card = col()
        .key(format!("{px}/card"))
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(text(title).font(theme.title_font(15.0)).color(theme.modal_text()))
                .child(spacer())
                .child(
                    row()
                        .center_y()
                        .gap(6.0)
                        .child(toggle_switch(&format!("{px}/on"), theme, enabled, true, move |s| {
                            target.toggle_enabled(s);
                        }))
                        .child(
                            text(tr_upper("common.enabled"))
                                .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                                .color(if enabled {
                                    theme.modal_text()
                                } else {
                                    theme.modal_text_muted()
                                }),
                        ),
                )
                .child(skinned_button(
                    &format!("{px}/reset"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(match target {
                        Eq4Target::Global => tr("common.resetFlat"),
                        Eq4Target::Practice => tr("common.reset"),
                    }),
                    None,
                    24.0,
                    10.5,
                    false,
                    move |s| target.reset_all(s),
                ))
                .child(skinned_button(
                    &format!("{px}/close"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    14.0,
                    false,
                    move |s| target.close(s),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr_upper("common.eqCurve"))
                                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            text(tr("common.12Db"))
                                .font(theme.ui_font(9.5, 600.0))
                                .color(theme.modal_text_muted()),
                        ),
                )
                .child(plots::build_four_band_eq_plot(s, theme, target)),
        )
        .child(
            col()
                .w_full()
                .gap(10.0)
                .padding(12.0)
                .radius(10.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .items_center()
                .child(
                    text(tr_upper("common.parametricEq"))
                        .font(theme.ui_font(11.0, 700.0).tracking(1.1))
                        .color(theme.modal_text()),
                )
                .child(bands_row),
        )
        .children((target == Eq4Target::Practice).then(|| {
            text(tr("practice.dragABandHandleOn"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap()
        }));

    el().key(format!("{px}/backdrop"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(move |s: &mut AppState| target.close(s))
        .child(card)
}

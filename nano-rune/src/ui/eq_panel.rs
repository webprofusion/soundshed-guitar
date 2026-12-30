//! The parametric EQ dialog shared by the Global EQ (`control_bar`) and the Practice Tool's backing
//! track EQ (`jam`): the curve with its handles, over a card of knobs for each band. The Global EQ
//! can have 6 or 8 bands; there is room for four cards, so then one shows, picked by its button.

use crate::app_state::{AppState, DropdownItem};
use crate::eq_bands::{self, BandKind, EQ_BANDS, STANDARD_BANDS};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::{EffectParamInfo, GUID_PARAMETRIC_EQ, GlobalEqBand, GraphNode, ParamLabelInfo};
use crate::theme::{Theme, argb};
use crate::ui::dialog::{Centred, close_button, hosted};
use crate::ui::enum_picker::{EnumOwner, enum_picker_chip};
use crate::ui::eq_plot;
use crate::ui::scroll_bar::ScrollBar;
use crate::ui::widgets::{ButtonLook, dropdown, rotary_knob_editable, skinned_button, toggle_switch};
use rune::{Cursor, El, col, el, row, spacer, text};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EqTarget {
    Global,
    Practice,
}

impl EqTarget {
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

    /// How many bands play. The backing track's EQ has the standard four.
    pub fn band_count(self, s: &AppState) -> usize {
        match self {
            Self::Global => s.client.global_chain.eq_band_count,
            Self::Practice => STANDARD_BANDS,
        }
    }

    pub fn band(self, s: &AppState, idx: usize) -> GlobalEqBand {
        match self {
            Self::Global => s.client.global_chain.eq_bands[idx].clone(),
            Self::Practice => {
                let pt = &s.client.ext.practice;
                GlobalEqBand {
                    freq_hz: pt.eq_freqs[idx],
                    gain_db: pt.eq_bands_db[idx],
                    q: pt.eq_qs[idx],
                    type_value: match idx {
                        0 => pt.eq_low_shape as f64,
                        3 => pt.eq_high_shape as f64,
                        _ => 0.0,
                    },
                }
            }
        }
    }

    pub fn kind(self, s: &AppState, idx: usize) -> BandKind {
        eq_bands::band_kind(idx, self.band(s, idx).type_value)
    }

    fn send(self, s: &AppState, key: &str, value: f64) {
        s.proto.set_global_chain_param(&format!("eq.{key}"), json!(value));
    }

    pub fn set_gain(self, s: &mut AppState, idx: usize, gain_db: f64) {
        let g = gain_db.clamp(-12.0, 12.0);

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].gain_db = g;
                self.send(s, EQ_BANDS[idx].gain_key, g);
            }
            Self::Practice => {
                s.client.ext.practice.eq_bands_db[idx] = g;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn set_freq(self, s: &mut AppState, idx: usize, freq_hz: f64) {
        let spec = &EQ_BANDS[idx];
        let hz = freq_hz.clamp(spec.fmin, spec.fmax);

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].freq_hz = hz;
                self.send(s, spec.freq_key, hz);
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
                self.send(s, EQ_BANDS[idx].q_key, qv);
            }
            Self::Practice => {
                s.client.ext.practice.eq_qs[idx] = qv;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn set_freq_and_gain(self, s: &mut AppState, idx: usize, freq_hz: f64, gain_db: f64) {
        let spec = &EQ_BANDS[idx];
        let hz = freq_hz.clamp(spec.fmin, spec.fmax);
        let g = gain_db.clamp(-12.0, 12.0);

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].freq_hz = hz;
                s.client.global_chain.eq_bands[idx].gain_db = g;
                self.send(s, spec.freq_key, hz);
                self.send(s, spec.gain_key, g);
            }
            Self::Practice => {
                s.client.ext.practice.eq_freqs[idx] = hz;
                s.client.ext.practice.eq_bands_db[idx] = g;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn reset_band(self, s: &mut AppState, idx: usize) {
        let spec = &EQ_BANDS[idx];

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].freq_hz = spec.fdef;
                s.client.global_chain.eq_bands[idx].gain_db = 0.0;
                s.client.global_chain.eq_bands[idx].q = spec.qdef;
                self.send(s, spec.freq_key, spec.fdef);
                self.send(s, spec.gain_key, 0.0);
                self.send(s, spec.q_key, spec.qdef);
            }
            Self::Practice => {
                s.client.ext.practice.eq_freqs[idx] = spec.fdef;
                s.client.ext.practice.eq_bands_db[idx] = 0.0;
                s.client.ext.practice.eq_qs[idx] = spec.qdef;
                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    pub fn set_type(self, s: &mut AppState, idx: usize, choice: usize) {
        let Some(key) = EQ_BANDS[idx].type_key else {
            return;
        };

        match self {
            Self::Global => {
                s.client.global_chain.eq_bands[idx].type_value = choice as f64;
                self.send(s, key, choice as f64);
            }
            Self::Practice => {
                let pt = &mut s.client.ext.practice;

                if idx == 0 {
                    pt.eq_low_shape = choice as i32;
                } else {
                    pt.eq_high_shape = choice as i32;
                }

                s.proto.send_practice_eq(&s.client.ext.practice);
            }
        }
    }

    fn set_band_count(self, s: &mut AppState, choice: usize) {
        if self == Self::Global {
            s.client.global_chain.eq_band_count = eq_bands::BAND_COUNTS[choice];
            self.send(s, eq_bands::BANDS_KEY, choice as f64);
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

    /// Every band flat again, with as many bands as were chosen.
    pub fn reset_all(self, s: &mut AppState) {
        match self {
            Self::Global => {
                for (i, spec) in EQ_BANDS.iter().enumerate() {
                    s.client.global_chain.eq_bands[i].gain_db = 0.0;
                    s.client.global_chain.eq_bands[i].freq_hz = spec.fdef;
                    s.client.global_chain.eq_bands[i].q = spec.qdef;
                    self.send(s, spec.gain_key, 0.0);
                    self.send(s, spec.freq_key, spec.fdef);
                    self.send(s, spec.q_key, spec.qdef);
                    self.set_type(s, i, 0);
                }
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

/// The band whose controls show, for an EQ with too many bands to show them all.
pub fn picked_band(s: &AppState, eq: &str, count: usize) -> Option<usize> {
    (count > STANDARD_BANDS).then(|| s.eq_picked_bands.get(eq).copied().unwrap_or(0).min(count - 1))
}

/// The band last tapped, on the plot or by its button: the one whose Q handles show.
pub fn tapped_band(s: &AppState, eq: &str, count: usize) -> Option<usize> {
    s.eq_picked_bands.get(eq).copied().filter(|&idx| idx < count)
}

/// What the shape flyout picks from for a band of a dialog's EQ.
pub fn shape_param(idx: usize) -> EffectParamInfo {
    let spec = &EQ_BANDS[idx];
    EffectParamInfo {
        key: spec.type_key.unwrap_or_default().to_string(),
        name: tr("common.shape").to_string(),
        unit: "enum".to_string(),
        max_value: spec.kinds.len().saturating_sub(1) as f64,
        step: 1.0,
        labels: spec
            .kinds
            .iter()
            .map(|&k| eq_bands::kind_label(idx, k).to_string())
            .collect(),
        label_info: spec
            .kinds
            .iter()
            .map(|&k| ParamLabelInfo {
                icon: eq_bands::kind_icon(k).to_string(),
                ..Default::default()
            })
            .collect(),
        control: "picker".to_string(),
        ..Default::default()
    }
}

pub fn pick_band(s: &mut AppState, eq: &str, idx: usize) {
    s.eq_picked_bands.insert(eq.to_string(), idx);
}

/// How many bands a parametric EQ in the signal path plays; none for another effect.
pub fn node_band_count(node: &GraphNode) -> Option<usize> {
    node.node_type
        .eq_ignore_ascii_case(GUID_PARAMETRIC_EQ)
        .then(|| eq_bands::band_count(node.param(eq_bands::BANDS_KEY, 0.0)))
}

pub fn picked_node_band(s: &AppState, node: &GraphNode) -> Option<usize> {
    picked_band(s, &node.id, node_band_count(node)?)
}

/// The buttons that pick a band, each underlined in its handle's colour (`eqBandStrip.ts`).
pub fn build_band_strip(theme: &Theme, eq: &str, count: usize, picked: usize) -> El {
    row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .justify_center()
        .gap(6.0)
        .children((0..count).map(|idx| {
            let colour = argb(eq_bands::BAND_COLORS[idx]);
            let on = idx == picked;
            let eq_key = eq.to_string();
            col()
                .key(format!("eq-band/{eq}/{idx}"))
                .radius(4.0)
                .fill(theme.surface())
                .border(1.0, if on { colour } else { theme.border() })
                .clip_rounded(4.0)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| pick_band(s, &eq_key, idx))
                .child(
                    el().px(10.0).py(4.0).child(
                        text(eq_bands::band_label(idx))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(if on { theme.text() } else { theme.text_secondary() }),
                    ),
                )
                .child(el().w_full().h(3.0).fill(colour))
        }))
}

/// The Global EQ's dialog, or the Practice Tool's for its backing track.
pub fn build_eq_modal_overlay(s: &AppState, theme: &Theme, target: EqTarget) -> El {
    let px = target.key_prefix();
    let enabled = target.enabled(s);
    let count = target.band_count(s);
    let picked = picked_band(s, px, count);

    let card_w = match target {
        EqTarget::Global => s.dialog_w(920.0),
        EqTarget::Practice => s.fit_w(920.0),
    };

    let narrow = s.is_narrow();
    // The bands in one row under the curve, with nothing over them that can go elsewhere.
    let low = target == EqTarget::Global && s.is_low_page();
    let roomy = card_w >= 860.0 || low;
    let mut bands_row = row().w_full().justify_around().gap(if low { 5.0 } else { 8.0 });

    if !roomy {
        bands_row = bands_row.flex_wrap();
    }

    for (idx, spec) in EQ_BANDS.iter().enumerate().take(count) {
        if picked.is_some_and(|p| p != idx) {
            continue;
        }

        let GlobalEqBand {
            freq_hz,
            gain_db,
            q: q_val,
            type_value,
        } = target.band(s, idx);
        let kind = eq_bands::band_kind(idx, type_value);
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
        // Four bands of three share the width: each knob has a third of its band, and no unit.
        let freq_txt = if low {
            freq_txt.trim_end_matches("Hz").trim_end().to_string()
        } else {
            freq_txt
        };
        let fit = |knob: El| {
            if low { knob.w(0.0).grow(1.0).min_w(0.0) } else { knob }
        };
        let clean_gain = if gain_db.abs() < 0.05 { 0.0 } else { gain_db };

        let knobs = row()
            .gap(if low { 2.0 } else { 8.0 })
            .justify_center()
            // A cut has no Gain, the tallest knob: its card stays as high.
            .min_h(if low { 66.0 } else { 74.0 })
            .children(kind.has_gain().then(|| {
                fit(rotary_knob_editable(
                    s,
                    &format!("{px}/gain/{idx}"),
                    theme,
                    if low { 28.0 } else { 34.0 },
                    ((gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    tr("common.gain"),
                    &format!("{clean_gain:+.1} dB"),
                    format!("{clean_gain:.1}"),
                    None,
                    move |s, norm| target.set_gain(s, idx, (norm as f64) * 24.0 - 12.0),
                    move |s, v| target.set_gain(s, idx, v),
                ))
            }))
            .child(fit(rotary_knob_editable(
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
            )))
            .child(fit(rotary_knob_editable(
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
            )));
        let knobs = if low { knobs.w_full() } else { knobs };

        let mut head = row()
            .w_full()
            .h(if low { 24.0 } else { 28.0 })
            .center_y()
            .justify_center()
            .gap(if low { 5.0 } else { 8.0 })
            .child(
                text(eq_bands::band_label(idx).to_uppercase())
                    .font(theme.ui_font(10.5, 700.0).tracking(0.8))
                    .color(theme.text_secondary()),
            );

        if spec.type_key.is_some() {
            let chip = enum_picker_chip(s, EnumOwner::Eq(target, idx), &shape_param(idx), type_value, theme);
            head = head.child(if low {
                chip.w(0.0).grow(1.0).min_w(60.0).h(24.0).px(5.0).gap(5.0)
            } else {
                chip
            });
        }

        let band_col = col()
            .items_center()
            .gap(if low { 3.0 } else { 10.0 })
            .padding(if low { 4.0 } else { 10.0 })
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .opacity(if enabled { 1.0 } else { 0.55 })
            .child(head)
            .child(el().w_full().h(1.0).fill(theme.border()))
            .child(knobs);

        bands_row = bands_row.child(if picked.is_some() && !narrow {
            band_col.min_w(if low { 180.0 } else { 210.0 })
        } else if narrow {
            band_col.w_full()
        } else if roomy {
            band_col.grow(1.0).min_w(0.0)
        } else {
            band_col
        });
    }

    // Over the bands: the title, or the buttons that pick one, with the Bands choice beside them.
    let heading = match picked {
        Some(p) => build_band_strip(theme, px, count, p),
        None => text(tr_upper("common.parametricEq"))
            .font(theme.ui_font(11.0, 700.0).tracking(1.1))
            .color(theme.modal_text()),
    };

    let bands_choice = (target == EqTarget::Global).then(|| {
        row()
            .center_y()
            .gap(8.0)
            .child(
                text(tr("effects.bands"))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.modal_text_secondary()),
            )
            .child(
                dropdown(
                    &format!("{px}/bands"),
                    s,
                    theme,
                    &count.to_string(),
                    Some(60.0),
                    26.0,
                    eq_bands::BAND_COUNTS
                        .iter()
                        .map(|&n| DropdownItem::new(n.to_string(), n == count))
                        .collect(),
                    move |s, pick| target.set_band_count(s, pick),
                )
                .help(tr("effects.bands")),
            )
    });

    let title = match target {
        EqTarget::Global => tr("common.globalEq"),
        EqTarget::Practice => tr("common.backingTrackEq"),
    };

    let (bands_beside, bands_choice) = if low {
        (bands_choice, None)
    } else {
        (None, bands_choice)
    };
    let bands = if low {
        match picked {
            Some(_) => row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(heading.w(0.0).grow(1.0))
                .child(bands_row.w(190.0)),
            None => bands_row,
        }
    } else {
        col()
            .w_full()
            .gap(10.0)
            .padding(12.0)
            .radius(10.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .items_center()
            .child(
                if narrow { col().items_center() } else { row().center_y() }
                    .w_full()
                    .min_h(27.0)
                    .gap(12.0)
                    .child(if narrow {
                        heading
                    } else {
                        el().grow(1.0).min_w(0.0).justify_center().child(heading)
                    })
                    .children(bands_choice),
            )
            .child(bands_row)
    };

    let card = col()
        .key(format!("{px}/card"))
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .px(if low { 12.0 } else { 18.0 })
        .py(if target == EqTarget::Global {
            s.dialog_pad(18.0)
        } else {
            18.0
        })
        .gap(if low { 6.0 } else { 12.0 })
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
                .child(text(title).font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .children(bands_beside)
                .child(
                    toggle_switch(&format!("{px}/on"), theme, enabled, true, move |s| {
                        target.toggle_enabled(s);
                    })
                    .help(title),
                )
                .child(skinned_button(
                    &format!("{px}/reset"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.reset")),
                    None,
                    24.0,
                    10.5,
                    false,
                    move |s| target.reset_all(s),
                ))
                .child(close_button(s, theme, &format!("{px}/close"), move |s| target.close(s))),
        )
        .child(eq_plot::build_dialog_eq_plot(s, theme, target))
        .child(bands)
        .children((target == EqTarget::Practice).then(|| {
            text(tr("practice.dragABandHandleOn"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.modal_text_muted())
                .w_full()
                .wrap()
        }));

    if target == EqTarget::Global {
        return hosted(s, px, 0xB3000000, card, move |s| target.close(s));
    }

    el().key(format!("{px}/backdrop"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_in_reach(s)
        .fill(argb(0xB3000000))
        .on_press(move |s: &mut AppState| target.close(s))
        .child(card)
}

use super::*;
use crate::ui::scroll_bar::ScrollBar;
use crate::ui::widgets::inline_knob_row;

/// The global transpose's reach, narrower than the effect's, which goes down three octaves.
const MOST_SEMITONES: f64 = 12.0;
const MOST_TONE_CORRECTION: f64 = 200.0;
const DEFAULT_TONE_CORRECTION: f64 = 30.0;

/// Shifts the guitar. The transpose is on only while it shifts.
pub(super) fn set_transpose_semitones(s: &mut AppState, semitones: f64) {
    let st = semitones.round().clamp(-MOST_SEMITONES, MOST_SEMITONES);
    s.client.global_chain.transpose_semitones = st;
    s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
    s.proto.set_global_chain_param("transpose.enabled", json!(st != 0.0));
}

fn set_mix(s: &mut AppState, mix: f64) {
    let mix = mix.clamp(0.0, 1.0);
    s.client.global_chain.transpose_mix = mix;
    s.proto.set_global_chain_param("transpose.mix", json!(mix));
}

fn set_low_latency(s: &mut AppState, on: bool) {
    s.client.global_chain.transpose_low_latency = on;
    s.proto
        .set_global_chain_param("transpose.engine", json!(if on { 1 } else { 0 }));
}

fn set_smooth_chords(s: &mut AppState, on: bool) {
    s.client.global_chain.transpose_smooth_chords = on;
    s.proto.set_global_chain_param("transpose.smoothChords", json!(on));
}

fn set_tone_correction(s: &mut AppState, percent: f64) {
    let percent = percent.round().clamp(0.0, MOST_TONE_CORRECTION);
    s.client.global_chain.transpose_tone_correction = percent;
    s.proto
        .set_global_chain_param("transpose.toneCorrection", json!(percent));
}

/// The global transpose's settings, under its knob (`transposeSettings.ts`): every parameter of the
/// Transpose effect, named as the engine names them.
pub fn build_transpose_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let effect = s.client.find_effect_type(app_config::effect_guids::TRANSPOSE);
    let param = |key: &'static str| effect.and_then(|e| e.parameters.iter().find(|p| p.key == key));
    let name = |key: &'static str| param(key).map_or(key, |p| p.name.as_str());

    let switch_row =
        |key: &str, label: &str, hint: &'static str, on: bool, value: &str, set: fn(&mut AppState, bool)| {
            row()
                .w_full()
                .h(26.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(label)
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    toggle_switch(key, theme, on, false, move |s| set(s, !on))
                        .label(label)
                        .help(hint),
                )
                .child(
                    text(value)
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.modal_text_secondary())
                        .align(Align::End)
                        .w(72.0)
                        .truncate(),
                )
        };
    let engine = param("engine")
        .and_then(|p| p.labels.get(usize::from(gc.transpose_low_latency)))
        .map_or("", String::as_str);

    let card_w = s.fit_w(272.0);
    let card = col()
        .key("transpose-fly/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(12.0)
        .gap(6.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(tr_upper("common.transpose2"))
                .font(theme.ui_font(10.5, 700.0).tracking(0.9))
                .color(theme.modal_text()),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(inline_knob_row(
            s,
            "tf/semitones",
            theme,
            24.0,
            ((gc.transpose_semitones + MOST_SEMITONES) / (2.0 * MOST_SEMITONES)).clamp(0.0, 1.0) as f32,
            0.5,
            name("semitones"),
            &format!("{:.0} st", gc.transpose_semitones),
            format!("{:.0}", gc.transpose_semitones),
            |s, norm| set_transpose_semitones(s, (2.0 * norm as f64 - 1.0) * MOST_SEMITONES),
            set_transpose_semitones,
        ))
        .child(inline_knob_row(
            s,
            "tf/mix",
            theme,
            24.0,
            gc.transpose_mix.clamp(0.0, 1.0) as f32,
            1.0,
            name("mix"),
            &format!("{:.2}", gc.transpose_mix),
            format!("{:.2}", gc.transpose_mix),
            |s, norm| set_mix(s, norm as f64),
            set_mix,
        ))
        .child(switch_row(
            "tf/engine",
            name("engine"),
            tr("audio.transposeEngineHint"),
            gc.transpose_low_latency,
            engine,
            set_low_latency,
        ))
        .child(switch_row(
            "tf/smooth-chords",
            name("smoothChords"),
            tr("audio.transposeSmoothChordsHint"),
            gc.transpose_smooth_chords,
            if gc.transpose_smooth_chords {
                tr("common.on2")
            } else {
                tr("common.off")
            },
            set_smooth_chords,
        ))
        .child(
            inline_knob_row(
                s,
                "tf/tone-correction",
                theme,
                24.0,
                (gc.transpose_tone_correction / MOST_TONE_CORRECTION).clamp(0.0, 1.0) as f32,
                (DEFAULT_TONE_CORRECTION / MOST_TONE_CORRECTION) as f32,
                name("toneCorrection"),
                &format!("{:.0} %", gc.transpose_tone_correction),
                format!("{:.0}", gc.transpose_tone_correction),
                |s, norm| set_tone_correction(s, norm as f64 * MOST_TONE_CORRECTION),
                set_tone_correction,
            )
            .help(tr("audio.transposeToneCorrectionHint")),
        )
        .child(row().w_full().justify_end().pt(4.0).child(skinned_button(
            "tf/reset",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(tr("settings.resetToDefaults")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                set_transpose_semitones(s, 0.0);
                set_mix(s, 1.0);
                set_low_latency(s, true);
                set_smooth_chords(s, false);
                set_tone_correction(s, DEFAULT_TONE_CORRECTION);
            },
        )));

    let (ax, ay) = anchored_popover_pos(s, "anchor/transpose-cfg", card_w, 236.0, false, 200.0, 152.0);
    el().key("transpose-fly/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.transpose_flyout_open = false)
        .child(card.absolute(ax, ay))
}

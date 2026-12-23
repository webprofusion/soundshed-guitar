//! The Practice Tool's transport row: play, stop, Jump Back, the clock, Speed, Pitch and Track Mix.

use super::fields::value_box;
use super::*;
use crate::app_state::PracticeFader;
use crate::ui::widgets::{anchored_popover_pos, record_anchor};

const MIX_ANCHOR: &str = "anchor/pt-mix";

fn fader_slider(key: &str, theme: &Theme, fader: PracticeFader, value: f64, w: f32) -> El {
    h_slider(key, theme, w, fader.position(value), 0.5, move |s, n| {
        s.set_practice_fader(fader, fader.value_at(n), false);
    })
}

fn fader_value(key: &str, s: &AppState, theme: &Theme, fader: PracticeFader, label: &str) -> El {
    let show = fader.show(fader.value(&s.client.ext.practice));
    value_box(key, s, theme, &show, show.clone(), label, 58.0, move |s, typed| {
        if let Some(v) = fader.parse(typed) {
            s.set_practice_fader(fader, v, true);
        }
    })
}

fn icon_button(s: &AppState, theme: &Theme, key: &str, icon: &str, tip: &str, off: bool) -> El {
    let b = el()
        .key(key)
        .role("button")
        .label(tip)
        .size(30.0, 30.0)
        .center()
        .radius(theme.corner(6.0))
        .fill(theme.input())
        .border(1.0, theme.border_medium())
        .help(tip)
        .child(icon_el(&s.assets, icon, 12.0, theme.text()));

    if off {
        b.opacity(0.4).disabled(true)
    } else {
        b.focusable(true).cursor(Cursor::Pointer).hover_border(theme.accent())
    }
}

fn play_button(s: &AppState, theme: &Theme, playing: bool, off: bool) -> El {
    let tip = if playing {
        tr("practice.pauseSpace")
    } else {
        tr("practice.playSpace")
    };
    let b = el()
        .key("pt/play")
        .role("button")
        .label(tr(if playing { "common.pause" } else { "common.play" }))
        .size(38.0, 38.0)
        .center()
        .radius(19.0)
        .help(tip);
    let icon = |ink: Color| icon_el(&s.assets, if playing { "ui-pause" } else { "ui-play" }, 16.0, ink);

    if off {
        return b
            .fill(set_alpha(theme.text(), 0.08))
            .border(1.0, theme.border_medium())
            .opacity(0.4)
            .disabled(true)
            .child(icon(theme.text()));
    }

    b.focusable(true)
        .cursor(Cursor::Pointer)
        .fill(theme.accent())
        .hover_fill(theme.accent_hover())
        .border(1.0, theme.accent_hover())
        .shadow(
            if playing { 0.0 } else { 4.0 },
            12.0,
            set_alpha(theme.accent(), if playing { 0.5 } else { 0.3 }),
        )
        .child(icon(theme.on_accent()))
        .on_press(move |s: &mut AppState| {
            let action = if playing { "pause" } else { "play" };
            s.proto
                .practice_cmd("setPracticeToolTransport", json!({ "action": action }));
        })
}

/// Names the loop that plays, with a cross to leave it.
fn loop_pill(s: &AppState, theme: &Theme) -> Option<El> {
    let l = s.client.ext.practice.active_loop()?;
    let amber = theme.warning();
    Some(
        row()
            .key("pt/looping-pill")
            .h(24.0)
            .pl(10.0)
            .pr(5.0)
            .gap(5.0)
            .center_y()
            .radius(12.0)
            .max_w(220.0)
            .fill(set_alpha(amber, 0.1))
            .border(1.0, set_alpha(amber, 0.55))
            .child(
                text(tr_args("practice.looping", &[("name", &l.name)]))
                    .font(theme.ui_font(11.0, 600.0))
                    .color(amber)
                    .truncate(),
            )
            .child(
                el().key("pt/looping-pill-x")
                    .role("button")
                    .focusable(true)
                    .label(tr("jam.exitActiveLoop"))
                    .size(16.0, 16.0)
                    .center()
                    .radius(8.0)
                    .hover_fill(set_alpha(amber, 0.25))
                    .cursor(Cursor::Pointer)
                    .help(tr("jam.stopLoopingThisSectionEsc"))
                    .on_press(|s: &mut AppState| {
                        s.let_go_of_practice_loop();
                    })
                    .child(icon_el(&s.assets, "ui-close", 8.0, amber)),
            ),
    )
}

fn speed_chip(theme: &Theme, speed: f64, ratio: f64, tip: &str) -> El {
    let on = (speed - ratio).abs() < 0.005;
    text(format!("{:.0}%", ratio * 100.0))
        .font(theme.ui_font(11.0, 600.0))
        .color(if on { theme.accent() } else { theme.text_secondary() })
        .key(format!("pt/spd/{:.0}", ratio * 100.0))
        .role("button")
        .focusable(true)
        .px(8.0)
        .py(3.0)
        .radius(10.0)
        .fill(if on {
            set_alpha(theme.accent(), 0.16)
        } else {
            set_alpha(theme.text(), 0.05)
        })
        .border(
            1.0,
            if on {
                set_alpha(theme.accent(), 0.6)
            } else {
                theme.border_medium()
            },
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help(tip)
        .on_press(move |s: &mut AppState| s.set_practice_fader(PracticeFader::Speed, ratio, true))
}

fn mix_button(s: &AppState, theme: &Theme) -> El {
    let altered = s.practice_mix_altered();
    let b = row()
        .key("pt/mix-btn")
        .role("button")
        .focusable(true)
        .h(30.0)
        .px(11.0)
        .gap(6.0)
        .center_y()
        .radius(theme.corner(6.0))
        .fill(if altered { theme.accent_tint() } else { theme.input() })
        .border(
            1.0,
            if s.pt_mix_open || altered {
                theme.accent()
            } else {
                theme.border_medium()
            },
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help(tr("jam.backingTrackVolumeBalanceAnd"))
        .on_press(|s: &mut AppState| s.pt_mix_open = !s.pt_mix_open)
        .child(icon_el(&s.assets, "ui-faders", 13.0, theme.text()))
        .child(
            text(tr("common.mix"))
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.text()),
        )
        .children(altered.then(|| el().size(6.0, 6.0).radius(3.0).fill(theme.warning())));
    record_anchor(b, MIX_ANCHOR)
}

pub(super) fn transport_row(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;
    let off = pt.duration_sec <= 0.0;
    let clock = format!("{} / {}", fmt_mm_ss(pt.position_sec), fmt_mm_ss(pt.duration_sec));
    let label = |name: &str| {
        text(name)
            .font(theme.ui_font(11.0, 600.0))
            .color(theme.text_secondary())
    };
    let mut stop = icon_button(s, theme, "pt/stop", "ui-stop", tr("common.stop"), off);
    let mut back = icon_button(
        s,
        theme,
        "pt/jump-back",
        "ui-jump-back",
        tr("jam.jumpBackToLoopStart"),
        off,
    );

    if !off {
        stop = stop.on_press(|s: &mut AppState| {
            s.proto
                .practice_cmd("setPracticeToolTransport", json!({ "action": "stop" }));
        });
        back = back.on_press(|s: &mut AppState| s.practice_jump_back());
    }

    row()
        .w_full()
        .gap(12.0)
        .center_y()
        .flex_wrap()
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(play_button(s, theme, pt.transport == "playing", off))
                .child(stop)
                .child(back)
                .child(
                    text(clock)
                        .font(theme.ui_font(12.0, 600.0))
                        .color(theme.text())
                        .label(tr("jam.playbackTime")),
                )
                .children(loop_pill(s, theme)),
        )
        .child(spacer())
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(label(tr("jam.speed")))
                .child(
                    fader_slider("pt/spd-sl", theme, PracticeFader::Speed, pt.speed, 92.0)
                        .help(tr("jam.independentPlaybackSpeedDoubleClick")),
                )
                .child(fader_value(
                    "pt/spd-val",
                    s,
                    theme,
                    PracticeFader::Speed,
                    tr("jam.speedValue"),
                ))
                .child(speed_chip(theme, pt.speed, 0.5, tr("jam.setSpeedTo50")))
                .child(speed_chip(theme, pt.speed, 0.75, tr("jam.setSpeedTo75")))
                .child(speed_chip(theme, pt.speed, 0.85, tr("jam.setSpeedTo85")))
                .child(speed_chip(theme, pt.speed, 1.0, tr("jam.resetSpeedTo100"))),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(label(tr("jam.pitch")))
                .child(
                    fader_slider("pt/pitch-sl", theme, PracticeFader::Pitch, pt.pitch_st, 92.0)
                        .help(tr("jam.independentPitchShiftDoubleClick")),
                )
                .child(fader_value(
                    "pt/pitch-val",
                    s,
                    theme,
                    PracticeFader::Pitch,
                    tr("jam.pitchValue"),
                )),
        )
        .child(mix_button(s, theme))
}

/// Track Mix, under its button: the EQ, Volume and Balance.
pub fn build_practice_mix_overlay(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;
    let slider_row = |key: &str, fader: PracticeFader, name: &str| {
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(name)
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_secondary())
                    .w(54.0),
            )
            .child(fader_slider(&format!("pt/{key}"), theme, fader, fader.value(pt), 124.0))
            .child(fader_value(&format!("pt/{key}-val"), s, theme, fader, name))
    };
    let card = col()
        .key("pt/mix-card")
        .w(280.0)
        .padding(12.0)
        .gap(10.0)
        .radius(theme.corner(8.0))
        .fill(theme.card())
        .border(1.0, theme.border_medium())
        .shadow(10.0, 26.0, set_alpha(theme.bg(), 0.55))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("jam.trackMix"))
                        .font(theme.ui_font(12.0, 600.0))
                        .color(theme.text()),
                )
                .child(spacer())
                .child(
                    skinned_button(
                        "pt/eq-btn",
                        theme,
                        &s.assets,
                        if pt.eq_enabled {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(tr("jam.eq")),
                        None,
                        24.0,
                        11.0,
                        false,
                        |s| {
                            s.pt_mix_open = false;
                            s.practice_eq_modal_open = true;
                        },
                    )
                    .help(tr("jam.backingTrackEq")),
                ),
        )
        .child(slider_row("vol", PracticeFader::Volume, tr("common.volume")))
        .child(slider_row("bal", PracticeFader::Balance, tr("common.balance")))
        .child(
            text(tr("jam.doubleClickAnySliderTo"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        );
    let (x, y) = anchored_popover_pos(s, MIX_ANCHOR, 280.0, 150.0, false, s.viewport[0] - 300.0, 300.0);
    el().key("pt/mix-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.pt_mix_open = false)
        .child(card.absolute(x, y))
}

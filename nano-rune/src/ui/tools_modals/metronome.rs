use super::number_field::{COARSE, NumberField, number_text};
use super::*;
use crate::ui::scroll_bar::ScrollBar;

static BPM: NumberField = NumberField {
    min: 30.0,
    max: 300.0,
    step: 1.0,
    value: |s| s.client.ext.metronome.bpm,
    set: |s, v| s.proto.set_metronome_bpm(&mut s.client, v),
    edit: |s| &mut s.metronome_bpm_field,
};

/// A grouping such as "2+2+3" as beat counts, or empty when it is malformed or does not add
/// up to the bar: the engine drops an unusable grouping (MetronomeSupport.h, metronomeMeters.ts).
pub fn parse_grouping(grouping: &str, beats: usize) -> Vec<usize> {
    let parts: Vec<&str> = grouping
        .split(|c: char| c == '+' || c == ',' || c == '-' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    let mut groups = Vec::new();

    for part in parts {
        match part.parse::<usize>() {
            Ok(v) if v > 0 => groups.push(v),
            _ => return Vec::new(),
        }
    }

    if groups.iter().sum::<usize>() == beats {
        groups
    } else {
        Vec::new()
    }
}

/// The groups a meter falls into: its grouping, else threes for a compound x/8 meter.
pub(super) fn meter_groups(beats: usize, den: i32, grouping: &str) -> Vec<usize> {
    let parsed = parse_grouping(grouping, beats);

    if !parsed.is_empty() {
        return parsed;
    }

    if den == 8 && beats > 3 && beats.is_multiple_of(3) {
        return vec![3; beats / 3];
    }

    Vec::new()
}

/// Beat indexes that start a group after the first (where the grid leaves a gap).
pub fn group_heads(num: i32, den: i32, grouping: &str) -> Vec<usize> {
    let beats = (num.max(1) as usize).min(16);
    let groups = meter_groups(beats, den, grouping);
    let mut heads = Vec::new();
    let mut cursor = 0;

    for g in groups.iter().take(groups.len().saturating_sub(1)) {
        cursor += g;

        if cursor > 0 && cursor < beats {
            heads.push(cursor);
        }
    }

    heads
}

/// The engine's default accents for a meter: beat 1 accented, later group heads medium, the
/// rest normal. Must match MetronomeSupport.h, or the grid shows one bar and the click plays another.
pub fn default_beat_pattern_for(num: i32, den: i32, grouping: &str) -> Vec<String> {
    let beats = (num.max(1) as usize).min(16);
    let mut pat = vec!["normal".to_string(); beats];
    pat[0] = "accent".to_string();

    for head in group_heads(num, den, grouping) {
        pat[head] = "medium".to_string();
    }

    pat
}

pub fn build_metronome_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let mt = &s.client.ext.metronome;
    let editable = mt.editable;

    // The web UI's meters (metronomeMeters.ts), grouped odd meters included, plus a few more.
    let time_sigs: &[(&str, i32, i32, &str)] = &[
        ("2/4", 2, 4, ""),
        ("3/4", 3, 4, ""),
        ("4/4", 4, 4, ""),
        ("5/4", 5, 4, ""),
        ("6/4", 6, 4, ""),
        ("7/4", 7, 4, ""),
        ("8/4", 8, 4, ""),
        ("9/4", 9, 4, ""),
        ("10/4", 10, 4, ""),
        ("11/4", 11, 4, ""),
        ("12/4", 12, 4, ""),
        ("13/4", 13, 4, ""),
        ("3/8", 3, 8, ""),
        ("6/8", 6, 8, ""),
        ("9/8", 9, 8, ""),
        ("12/8", 12, 8, ""),
        ("5/8 (3+2)", 5, 8, "3+2"),
        ("5/8 (2+3)", 5, 8, "2+3"),
        ("7/8 (3+2+2)", 7, 8, "3+2+2"),
        ("7/8 (2+3+2)", 7, 8, "2+3+2"),
        ("7/8 (2+2+3)", 7, 8, "2+2+3"),
        ("2/2", 2, 2, ""),
        ("3/2", 3, 2, ""),
        ("11/8 (3+3+3+2)", 11, 8, "3+3+3+2"),
        ("7/16 (2+2+3)", 7, 16, "2+2+3"),
    ];
    let sounds: Vec<(String, String)> = if !mt.click_types.is_empty() {
        mt.click_types.clone()
    } else {
        vec![
            ("click".into(), tr("common.click").into()),
            ("woodblock".into(), tr("app.woodblock").into()),
            ("beep".into(), tr("app.synthBeep").into()),
            ("drum".into(), tr("common.drumKit").into()),
        ]
    };
    let subdivs: Vec<(String, i32)> = if !mt.subdivisions.is_empty() {
        mt.subdivisions.clone()
    } else {
        vec![
            ("1/4".into(), 1),
            ("1/8".into(), 2),
            ("1/8T".into(), 3),
            ("1/16".into(), 4),
            ("1/16T".into(), 6),
            ("1/32".into(), 8),
        ]
    };
    let ticks_per_beat = subdivs
        .iter()
        .find(|(id, _)| id == &mt.subdivision)
        .map(|(_, t)| (*t).max(1))
        .unwrap_or(1);

    // Time signature, sound and rhythm as dropdowns, as the WebView's metronome selects.
    let label = |t: &str| {
        text(t)
            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
            .color(theme.modal_text_muted())
    };
    let ts_cur = time_sigs
        .iter()
        .position(|&(_, n, d, g)| mt.time_sig_num == n && mt.time_sig_den == d && mt.grouping == g);
    let ts_lbl = ts_cur
        .map(|i| time_sigs[i].0.to_string())
        .unwrap_or_else(|| format!("{}/{}", mt.time_sig_num, mt.time_sig_den));
    let ts_list: Vec<(i32, i32, &'static str)> = time_sigs.iter().map(|&(_, n, d, g)| (n, d, g)).collect();
    let mut ts_dd = dropdown(
        "metro/ts",
        s,
        theme,
        &ts_lbl,
        Some(166.0),
        32.0,
        time_sigs
            .iter()
            .enumerate()
            .map(|(i, &(l, ..))| DropdownItem::new(l, ts_cur == Some(i)))
            .collect(),
        move |s, i| {
            let Some(&(num, den, grouping)) = ts_list.get(i) else {
                return;
            };
            let m = &mut s.client.ext.metronome;
            m.time_sig_num = num;
            m.time_sig_den = den;
            // The grouping goes with the meter; a stale one would no longer add up.
            m.grouping = grouping.to_string();
            m.beat_pattern = default_beat_pattern_for(num, den, grouping);
            s.proto.send_metronome(m);
        },
    );

    if !editable {
        ts_dd = ts_dd.opacity(0.45).disabled(true);
    }

    let snd_lbl = sounds
        .iter()
        .find(|(id, _)| mt.click_type.eq_ignore_ascii_case(id))
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| mt.click_type.clone());
    let snd_items = sounds
        .iter()
        .map(|(id, l)| DropdownItem::new(l.clone(), mt.click_type.eq_ignore_ascii_case(id)))
        .collect();
    let snd_ids: Vec<String> = sounds.iter().map(|(id, _)| id.clone()).collect();
    let mut sound_dd = dropdown(
        "metro/snd",
        s,
        theme,
        &snd_lbl,
        Some(166.0),
        32.0,
        snd_items,
        move |s, i| {
            if let Some(id) = snd_ids.get(i) {
                s.client.ext.metronome.click_type = id.clone();
                s.proto.send_metronome(&s.client.ext.metronome);
            }
        },
    );

    if !editable {
        sound_dd = sound_dd.opacity(0.45).disabled(true);
    }

    let subdiv_ids: Vec<String> = subdivs.iter().map(|(id, _)| id.clone()).collect();
    let mut sub_dd = dropdown(
        "metro/sub",
        s,
        theme,
        &mt.subdivision,
        Some(130.0),
        32.0,
        subdivs
            .iter()
            .map(|(d, _)| DropdownItem::new(d.as_str(), mt.subdivision == *d))
            .collect(),
        move |s, i| {
            if let Some(id) = subdiv_ids.get(i) {
                s.client.ext.metronome.subdivision = id.clone();
                s.proto.send_metronome(&s.client.ext.metronome);
            }
        },
    );

    if !editable {
        sub_dd = sub_dd.opacity(0.45).disabled(true);
    }

    // Beat dots (the WebView's), sized by accent; a press cycles accent → medium → normal → silent.
    let beat_count = mt.beat_pattern.len().max(mt.time_sig_num.max(1) as usize);
    let heads = group_heads(mt.time_sig_num, mt.time_sig_den, &mt.grouping);
    let mut beat_dots = row().gap(10.0).items_start().justify_center().flex_wrap().py(4.0);

    for i in 0..beat_count {
        if i != 0 && heads.contains(&i) {
            beat_dots = beat_dots.child(el().w(14.0));
        }

        let lvl = mt.beat_pattern.get(i).map(|s| s.as_str()).unwrap_or("normal");
        let is_now = mt.enabled && mt.current_beat == i as i32;

        let (d, fill) = match lvl {
            "accent" => (22.0, theme.modal_text()),
            "medium" => (19.0, set_alpha(theme.modal_text(), 0.7)),
            "silent" => (16.0, Color::TRANSPARENT),
            _ => (16.0, set_alpha(theme.modal_text(), 0.45)),
        };

        let draw_d = if is_now {
            d * if lvl == "silent" { 1.1 } else { 1.2 }
        } else {
            d
        };
        let draw_fill = if is_now && lvl != "silent" {
            theme.accent()
        } else {
            fill
        };

        let mut dot = el()
            .key(format!("metro/beat/{i}"))
            .size(28.0, 28.0)
            .center()
            .help(tr_args("metronome.beat", &[("index", &(i + 1)), ("level", &lvl)]))
            .child(el().size(draw_d, draw_d).radius(draw_d * 0.5).fill(draw_fill).border(
                2.0,
                if is_now {
                    theme.accent()
                } else if lvl == "silent" {
                    theme.modal_border()
                } else {
                    Color::TRANSPARENT
                },
            ));

        if editable {
            dot = dot.cursor(Cursor::Pointer).on_press(move |s: &mut AppState| {
                let m = &mut s.client.ext.metronome;

                if m.beat_pattern.len() <= i {
                    m.beat_pattern.resize(i + 1, "normal".to_string());
                }

                m.beat_pattern[i] = match m.beat_pattern[i].as_str() {
                    "accent" => "medium",
                    "medium" => "normal",
                    "normal" => "silent",
                    _ => "accent",
                }
                .to_string();
                s.proto.send_metronome(m);
            });
        } else {
            dot = dot.opacity(0.45);
        }

        // Ticks under a beat: one per subdivision AFTER the beat itself (ticks_per_beat - 1).
        if ticks_per_beat > 1 {
            let mut ticks_row = row().gap(3.0).center();

            for _t in 1..ticks_per_beat.min(8) {
                ticks_row = ticks_row.child(
                    el().size(3.0, 3.0)
                        .radius(1.5)
                        .fill(set_alpha(theme.modal_text_muted(), 0.7)),
                );
            }

            beat_dots = beat_dots.child(col().items_center().gap(4.0).child(dot).child(ticks_row));
        } else {
            beat_dots = beat_dots.child(dot);
        }
    }

    let mut vol_knob = rotary_knob(
        "metro/vol",
        theme,
        &s.assets,
        36.0,
        ((mt.volume_db + 60.0) / 72.0).clamp(0.0, 1.0) as f32,
        48.0 / 72.0,
        tr_upper("common.volume"),
        &format!("{:.1} dB", mt.volume_db),
        None,
        move |s, norm| {
            if !s.client.ext.metronome.editable {
                return;
            }

            s.client.ext.metronome.volume_db = (norm as f64) * 72.0 - 60.0;
            s.proto.send_metronome(&s.client.ext.metronome);
        },
    );

    if !editable {
        vol_knob = vol_knob.opacity(0.45);
    }

    let pan_txt = if mt.pan.abs() < 0.015 {
        "C".to_string()
    } else if mt.pan < 0.0 {
        format!("{:.0} L", (-mt.pan * 100.0).round())
    } else {
        format!("{:.0} R", (mt.pan * 100.0).round())
    };
    let mut pan_knob = rotary_knob(
        "metro/pan",
        theme,
        &s.assets,
        36.0,
        ((mt.pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32,
        0.5,
        tr_upper("common.pan"),
        &pan_txt,
        None,
        move |s, norm| {
            if !editable {
                return;
            }

            s.client.ext.metronome.pan = (norm as f64) * 2.0 - 1.0;
            s.proto.send_metronome(&s.client.ext.metronome);
        },
    );

    if !editable {
        pan_knob = pan_knob.opacity(0.45);
    }

    let mut bpm_display = row()
        .key("metro/bpm-val")
        .w(116.0)
        .h(60.0)
        .px(6.0)
        .center_y()
        .radius(6.0)
        .hover_fill(set_alpha(theme.modal_text(), 0.06))
        .help(tr("metronome.scrollToChangeShiftFor"));
    bpm_display = if editable {
        bpm_display
            .child(
                number_text(
                    &BPM,
                    &s.metronome_bpm_field,
                    format!("{:.0}", mt.bpm.round()),
                    48.0,
                    theme,
                )
                .label(tr("metronome.tempoInBeatsPerMinute")),
            )
            .on_wheel(|s: &mut AppState, wheel, _tx| {
                let on = s.client.ext.setting_bool(
                    crate::app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS,
                    crate::app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS_DEFAULT,
                );
                let moved = wheel.unrouted_dy.unwrap_or(wheel.dy);

                if !on || moved == 0.0 {
                    return false;
                }

                let way = f64::from(moved.signum());
                BPM.nudge(s, if wheel.mods.shift { way * COARSE } else { way });
                true
            })
    } else {
        bpm_display.opacity(0.45).child(
            text(format!("{:.0}", mt.bpm.round()))
                .font(theme.ui_font(48.0, 600.0))
                .color(theme.modal_text()),
        )
    };

    let round = |key: &str, d: f32| {
        el().key(key)
            .role("button")
            .size(d, d)
            .radius(d * 0.5)
            .center()
            .fill(theme.modal_bg_raised())
            .border(2.0, theme.modal_border())
            .hover_border(theme.accent())
    };
    let mut tap_btn = round("metro/tap", 62.0)
        .help(tr("metronome.tapTempoOrPressSpace"))
        .child(
            text(tr("common.tap"))
                .font(theme.ui_font(12.0, 600.0).tracking(1.0))
                .color(theme.modal_text_secondary()),
        );

    if editable {
        tap_btn = tap_btn
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| {
                if let Some(bpm) = s.client.ext.metronome.record_tap() {
                    s.proto.set_metronome_bpm(&mut s.client, bpm);
                }
            });
    } else {
        tap_btn = tap_btn.opacity(0.45);
    }

    // WebView/Nano Q: Play circle stays dark-filled; border and icon turn accent while running.
    let mut play_btn = round("metro/play", 64.0)
        .border(
            2.0,
            if mt.enabled {
                theme.accent()
            } else {
                theme.modal_border()
            },
        )
        .help(if mt.enabled {
            tr("common.stop")
        } else {
            tr("common.start")
        })
        .child(icon_el(
            &s.assets,
            if mt.enabled { "ui-stop" } else { "ui-play" },
            18.0,
            if mt.enabled { theme.accent() } else { theme.modal_text() },
        ));

    if editable {
        play_btn = play_btn
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| s.proto.toggle_metronome(&mut s.client));
    } else {
        play_btn = play_btn.opacity(0.45);
    }

    let step = |key: &'static str, icon: &'static str, way: f64, tip: &'static str, label: &'static str| {
        let button = skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some(icon),
            None,
            Some(28.0),
            24.0,
            10.0,
            !editable,
            move |s| BPM.nudge(s, way),
        )
        .help(tip)
        .label(label);

        if editable {
            button.on_press_with(rune::Mods::SHIFT, move |s: &mut AppState| BPM.nudge(s, way * COARSE))
        } else {
            button
        }
    };
    let field = |lbl: &str, ctl: El| col().gap(6.0).child(label(lbl)).child(ctl);
    // metronome.ts: "Host tempo" when the host drives it, otherwise "Standalone" (shown upper-case).
    let source_lbl = if mt.source == "host" || !editable {
        tr_upper("metronome.hostTempo").to_string()
    } else {
        tr_upper("metronome.standalone").to_string()
    };

    let narrow_metro = s.viewport[0] < 540.0;
    let body_pad_x = if narrow_metro { 12.0 } else { 22.0 };
    let body_gap = if narrow_metro { 10.0 } else { 16.0 };

    let mut tempo_row = row()
        .w_full()
        .center_y()
        .gap(if narrow_metro { 12.0 } else { 20.0 })
        .flex_wrap()
        .child(
            col().gap(6.0).child(label("BPM")).child(
                row()
                    .center_y()
                    .gap(8.0)
                    .child(
                        col()
                            .gap(4.0)
                            .child(step(
                                "metro/bpm+1",
                                "ui-caret-up",
                                1.0,
                                tr("metronome.fasterHoldShiftFor0"),
                                tr("metronome.increaseTempo"),
                            ))
                            .child(step(
                                "metro/bpm-1",
                                "ui-caret",
                                -1.0,
                                tr("metronome.slowerHoldShiftFor0"),
                                tr("metronome.decreaseTempo"),
                            )),
                    )
                    .child(bpm_display),
            ),
        )
        .child(tap_btn)
        .child(field(tr_upper("common.rhythm"), sub_dd));

    if !narrow_metro {
        tempo_row = tempo_row.child(spacer());
    }

    tempo_row = tempo_row.child(play_btn);

    let mut status_row = row().w_full().center_y().gap(8.0).flex_wrap().child(
        text(if mt.enabled {
            tr("metronome.running")
        } else {
            tr("common.stopped")
        })
        .font(theme.ui_font(12.0, 500.0))
        .color(theme.modal_text()),
    );

    if !narrow_metro {
        status_row = status_row.child(spacer());
    }

    status_row = status_row.child({
        let hint = text(tr("metronome.clickABeatToCycle"))
            .font(theme.ui_font(11.0, 400.0))
            .color(theme.modal_text_secondary());

        if narrow_metro { hint.w_full().wrap() } else { hint }
    });

    let metro_body = col()
        .w_full()
        .px(body_pad_x)
        .py(if narrow_metro { 12.0 } else { 16.0 })
        .gap(body_gap)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(if narrow_metro { 10.0 } else { 16.0 })
                .flex_wrap()
                .child(
                    el().min_w(if narrow_metro { 76.0 } else { 100.0 })
                        .center()
                        .child(vol_knob),
                )
                .child(field(tr_upper("common.timeSignature"), ts_dd))
                .child(field(tr_upper("metronome.sound"), sound_dd))
                .child(
                    el().min_w(if narrow_metro { 76.0 } else { 100.0 })
                        .center()
                        .child(pan_knob),
                ),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(tempo_row)
        .child(beat_dots)
        .child(status_row);

    let card = col()
        .key("metro/card")
        .w(s.fit_w(760.0))
        .max_h(s.fit_h(900.0))
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .px(body_pad_x)
                .py(14.0)
                .center_y()
                .gap(12.0)
                .fill(theme.modal_bg_raised())
                .child(
                    text(tr("common.metronome"))
                        .font(theme.ui_font(16.0, 600.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    text(source_lbl)
                        .font(theme.ui_font(11.0, 600.0).tracking(0.8))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    el().key("metro/close")
                        .role("button")
                        .focusable(true)
                        .size(28.0, 28.0)
                        .center()
                        .radius(6.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            s.metronome_modal_open = false;
                        })
                        .child(
                            text("×")
                                .font(theme.ui_font(22.0, 400.0))
                                .color(theme.modal_text_muted()),
                        ),
                ),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            col()
                .key("metro/scroll")
                .w_full()
                .shrink()
                .min_h(0.0)
                .scroll_with_bar(theme)
                .child(metro_body),
        );

    el().key("metro/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            s.metronome_modal_open = false;
        })
        .child(card)
}

// ── MIDI & Automation Modal (midi-modal.html + automationPanel.ts) ─────────────

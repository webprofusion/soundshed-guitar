use super::*;
use crate::ui::scroll_bar::ScrollBar;

pub(super) fn looper_scrolled(key: &str, panel_room: f32, theme: &Theme, panel: El) -> El {
    col()
        .key(format!("loop/{key}-panel"))
        .w_full()
        .max_h(panel_room)
        .fill(theme.surface())
        .scroll_with_bar(theme)
        .child(panel)
}

/// What the one state button does next, as `mainButtonLabel` in looper/state.ts.
pub(super) fn looper_main_label(state: &str) -> &'static str {
    match state {
        "countIn" | "armed" => tr("looper.recNow"),
        "recording" | "stopped" | "overdubbing" => tr("common.play"),
        "playing" => tr("looper.dub"),
        "overdubArmed" => tr("looper.dubNow"),
        _ => tr("common.rec"),
    }
}

/// What the looper is doing: a riff being added, unless a take is in progress, else its state
/// (`statusText` in looper/strip.ts).
pub(super) fn looper_status_text(l: &LooperState) -> String {
    let state = l.state.as_str();
    let taking = matches!(
        state,
        "countIn" | "armed" | "recording" | "overdubArmed" | "overdubbing"
    );

    if let Some(progress) = l.adding_riff_progress.filter(|_| !taking) {
        return tr_args(
            "looper.addingRiff",
            &[("progress", &format!("{:.0}", progress * 100.0))],
        );
    }

    match state {
        "countIn" => tr_args("app.countIn", &[("max", &l.count_in_beats_left.max(1))]),
        "armed" => tr("looper.playToStart").to_string(),
        "recording" => tr("looper.recording").to_string(),
        "playing" => tr("common.playing2").to_string(),
        "overdubArmed" => tr("looper.playToOverdub").to_string(),
        "overdubbing" => tr("looper.overdubbing").to_string(),
        "stopped" => tr("common.stopped").to_string(),
        _ => tr("common.ready").to_string(),
    }
}

/// "0:03.2 / 0:08.0", how long a first take has run, or how long an armed one has waited.
pub(super) fn looper_time_text(l: &LooperState) -> String {
    let clock = |seconds: f64| {
        let safe = seconds.max(0.0);
        let minutes = (safe / 60.0).floor();
        format!("{minutes:.0}:{:04.1}", safe - minutes * 60.0)
    };

    match l.state.as_str() {
        "armed" | "overdubArmed" => tr_args("looper.waiting", &[("time", &clock(l.armed_waiting_sec))]),
        _ if l.length_sec <= 0.0 => clock(if l.state == "recording" { l.recorded_sec } else { 0.0 }),
        _ => format!("{} / {}", clock(l.position_sec), clock(l.length_sec)),
    }
}

/// Where the metronome's bar lines fall along the loop, 0..1: a loop that starts on a later beat
/// has them that far in.
fn looper_bar_lines(bars: i32, click_bar: f64) -> impl Iterator<Item = f32> {
    let offset = if click_bar > 0.0 && click_bar < 1.0 {
        click_bar
    } else {
        0.0
    };
    (1..=bars)
        .map(move |bar| ((f64::from(bar) - offset) / f64::from(bars)) as f32)
        .filter(|at| *at > 0.0 && *at < 1.0)
}

/// Saves the loop under the title typed, when there is one to save.
fn save_loop(s: &mut AppState) {
    if s.client.ext.looper.layer_count > 0 {
        s.proto
            .send("saveLooperProject", json!({ "title": s.looper_title_edit.text.trim() }));
    }
}

pub(super) fn looper_layer_swatch(order: usize) -> Color {
    let hue = ((order * 67) % 360) as f32;
    let s = 0.65_f32;
    let l = 0.56_f32;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = if hue < 60.0 {
        (c, x, 0.0)
    } else if hue < 120.0 {
        (x, c, 0.0)
    } else if hue < 180.0 {
        (0.0, c, x)
    } else if hue < 240.0 {
        (0.0, x, c)
    } else if hue < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let r = ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    argb(0xFF00_0000 | (r << 16) | (g << 8) | b)
}

pub fn build_looper_strip(s: &AppState, theme: &Theme) -> El {
    let l = &s.client.ext.looper;
    let is_rec = l.state == "recording" || l.state == "overdubbing";
    let is_armed = l.state == "armed" || l.state == "overdubArmed";
    let is_count_in = l.state == "countIn";
    let is_active_capture = is_rec || is_armed || is_count_in;
    let main_label = looper_main_label(&l.state);

    // 3 semantic transport button colours matching WebView (looper.css) & Nano Q (LooperStrip.cpp):
    // Red (#d9444c) for Rec/Armed/CountIn, Green (#3fa864) for Play, Amber (#e0a12a) for Dub.
    let rec_col = argb(0xFFD9444C);
    let play_col = argb(0xFF3FA864);
    let dub_col = argb(0xFFE0A12A);

    let main_bg = match l.state.as_str() {
        "empty" | "armed" | "countIn" => rec_col,
        "recording" | "overdubbing" | "stopped" => play_col,
        _ => dub_col,
    };

    // Summed multi-layer waveform display canvas + bar grid + live recording peaks (looper/waveform.ts)
    let wave_w = 152.0_f32;
    let wave_h = 26.0_f32;
    let mut sh = Shape::new().view_box(wave_w, wave_h);
    let mid = wave_h * 0.5;
    sh = sh.line(
        [0.0, mid],
        [wave_w, mid],
        1.0,
        LineCap::Butt,
        set_alpha(theme.text(), 0.14),
    );

    for at in looper_bar_lines(l.loop_bars, l.click_bar) {
        let bx = at * wave_w;
        sh = sh.line(
            [bx, 0.0],
            [bx, wave_h],
            1.0,
            LineCap::Butt,
            set_alpha(theme.text(), 0.18),
        );
    }

    let any_solo = l.layers.iter().any(|ly| ly.solo);
    let mut max_bins = 0usize;

    for layer in &l.layers {
        let audible = if any_solo { layer.solo } else { !layer.muted };

        if audible && layer.peaks.len() > max_bins {
            max_bins = layer.peaks.len();
        }
    }

    if max_bins > 0 {
        let mut summed = vec![0.0_f32; max_bins];
        let mut peak_max = 0.0_f32;

        for layer in &l.layers {
            let audible = if any_solo { layer.solo } else { !layer.muted };

            if !audible || layer.peaks.is_empty() {
                continue;
            }

            let gain = layer.level.clamp(0.0, 2.0) as f32;

            for (i, &pk) in layer.peaks.iter().enumerate() {
                let v = summed[i] + pk.max(0.0) * gain;
                summed[i] = v;

                if v > peak_max {
                    peak_max = v;
                }
            }
        }

        let norm = if peak_max > 1.0 { 1.0 / peak_max } else { 1.0 };
        let wave_col = set_alpha(theme.accent(), 0.82);

        for (i, &v) in summed.iter().enumerate() {
            let x = (i as f32 / max_bins as f32) * wave_w;
            let amp = (v * norm).clamp(0.0, 1.0) * (wave_h * 0.44);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.5, LineCap::Butt, wave_col);
        }
    }

    if is_rec && !l.live_peaks.is_empty() {
        let col = set_alpha(rec_col, 0.9);
        let n = l.live_peaks.len().max(1);

        for (i, &pk) in l.live_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * wave_w;
            let amp = (pk.clamp(0.0, 1.0)) * (wave_h * 0.46);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.5, LineCap::Butt, col);
        }
    }

    let progress = if l.length_sec > 0.01 {
        (l.position_sec / l.length_sec).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    if l.length_sec > 0.01 {
        let px = progress * wave_w;
        sh = sh.line(
            [px, 0.0],
            [px, wave_h],
            2.0,
            LineCap::Butt,
            if is_rec { rec_col } else { Color::WHITE },
        );
    }

    let status_col = if is_rec {
        rec_col
    } else if is_armed || is_count_in {
        dub_col
    } else {
        theme.text_secondary()
    };

    let bpm = if l.tempo_bpm > 1.0 {
        l.tempo_bpm
    } else {
        s.client.ext.metronome.bpm.max(30.0)
    };
    let main_strip = fit_row(s, "loop/strip", || {
        let mut main_strip = row()
            .min_h(48.0)
            .px(8.0)
            .py(5.0)
            .gap(5.0)
            .center_y()
            .child(keep_label(|| {
                el().key("loop/rec-play-dub")
                    .role("button")
                    .focusable(true)
                    .min_w(78.0)
                    .h(34.0)
                    .px(14.0)
                    .center()
                    .radius(7.0)
                    .fill(main_bg)
                    .hover_fill(set_alpha(main_bg, 0.88))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| s.proto.looper_cmd("recPlayDub"))
                    .child(
                        text(main_label.to_uppercase())
                            .font(theme.ui_font(11.5, 700.0).tracking(0.6))
                            .color(Color::WHITE),
                    )
            }))
            .child(skinned_button(
                "loop/stop",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.stop")),
                None,
                28.0,
                10.5,
                l.state == "empty",
                |s| s.proto.looper_cmd("stop"),
            ))
            .child(skinned_button(
                "loop/undo",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.undo")),
                None,
                28.0,
                10.5,
                !l.can_undo && !is_active_capture,
                |s| s.proto.looper_cmd("undo"),
            ))
            .child(skinned_button(
                "loop/redo",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.redo")),
                None,
                28.0,
                10.5,
                !l.can_redo,
                |s| s.proto.looper_cmd("redo"),
            ))
            .child(skinned_button(
                "loop/clear",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.clear")),
                None,
                28.0,
                10.5,
                l.state == "empty" && !l.can_redo,
                |s| {
                    // Only a loop that would be lost is asked about.
                    if s.client.ext.looper.dirty {
                        s.ask_confirm(
                            tr("looper.clearTheLoop"),
                            tr("looper.clearTheLoopItHas"),
                            tr("common.clear"),
                            ConfirmAction::ClearLooper,
                        );
                    } else {
                        s.proto.looper_cmd("clear");
                    }
                },
            ))
            .child({
                let mut disp = el()
                    .w(wave_w + 16.0)
                    .h(46.0)
                    .radius(6.0)
                    .clip_rounded(6.0)
                    .fill(theme.input())
                    .border(
                        1.0,
                        if is_rec {
                            rec_col
                        } else if is_armed || is_count_in {
                            dub_col
                        } else {
                            theme.border()
                        },
                    )
                    .child(
                        col()
                            .w_full()
                            .h_full()
                            .px(8.0)
                            .py(3.0)
                            .gap(2.0)
                            .child(canvas(sh).size(wave_w, (wave_h - 4.0).max(16.0)))
                            .child(
                                el().w_full()
                                    .h(2.5)
                                    .radius(1.25)
                                    .fill(set_alpha(theme.text(), 0.1))
                                    .child(el().w(wave_w * progress).h(2.5).radius(1.25).fill(if is_rec {
                                        rec_col
                                    } else {
                                        theme.accent()
                                    })),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        text(looper_status_text(l).to_uppercase())
                                            .font(theme.ui_font(8.5, 700.0).tracking(0.5))
                                            .color(status_col),
                                    )
                                    .child(
                                        text(looper_time_text(l))
                                            .font(theme.ui_font(8.5, 500.0))
                                            .color(theme.text_muted()),
                                    )
                                    .children((l.loop_bars > 0 && l.bar_index > 0).then(|| {
                                        text(tr_args(
                                            "looper.barOf",
                                            &[("barIndex", &l.bar_index), ("bars", &l.loop_bars)],
                                        ))
                                        .font(theme.ui_font(8.5, 500.0))
                                        .color(theme.text_muted())
                                    }))
                                    .child(spacer())
                                    .child(
                                        text(tr_args("looper.layers2", &[("count", &l.layer_count)]))
                                            .font(theme.ui_font(8.5, 500.0))
                                            .color(theme.text_muted()),
                                    ),
                            ),
                    );

                if is_count_in && l.count_in_beats_left > 0 {
                    disp = disp.child(
                        el().absolute(0.0, 0.0)
                            .w_full()
                            .h_full()
                            .center()
                            .fill(argb(0xB3000000))
                            .child(
                                text(format!("{}", l.count_in_beats_left))
                                    .font(theme.ui_font(28.0, 800.0))
                                    .color(dub_col),
                            ),
                    );
                }

                disp
            })
            .child(
                row()
                    .w(84.0)
                    .h(24.0)
                    .px(6.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, if l.dirty { theme.warning() } else { theme.border() })
                    .child(if l.dirty {
                        text("•").font(theme.ui_font(12.0, 700.0)).color(theme.warning())
                    } else {
                        el()
                    })
                    .child(
                        text_input(&s.looper_title_edit, theme.ui_font(11.0, 500.0))
                            .single_line()
                            .label(tr("common.loopName"))
                            .placeholder(tr("common.untitledLoop"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.looper_title_edit)
                            .on_submit(|s: &mut AppState, _tx| save_loop(s)),
                    ),
            )
            .child(skinned_button(
                "loop/save",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.save")),
                None,
                24.0,
                10.0,
                l.layer_count == 0,
                save_loop,
            ))
            .child(skinned_button(
                "loop/projects",
                theme,
                &s.assets,
                if s.looper_projects_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(tr("common.loops")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    s.looper_projects_open = !s.looper_projects_open;

                    if s.looper_projects_open {
                        s.looper_options_open = false;
                        s.looper_export_open = false;
                        s.proto.send("getLooperProjects", json!({}));
                    }
                },
            ))
            .child(
                skinned_button(
                    "loop/export",
                    theme,
                    &s.assets,
                    if s.looper_export_open {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.export")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.looper_export_open = !s.looper_export_open;

                        if s.looper_export_open {
                            s.looper_projects_open = false;
                            s.looper_options_open = false;
                        }
                    },
                )
                .help(tr("looper.exportTheLoop").to_string()),
            )
            .child(crate::ui::widgets::segmented(
                "loop/start-mode",
                theme,
                &[tr("looper.press").to_string(), tr("looper.armed").to_string()],
                Some(if l.start_mode == "armed" { 1 } else { 0 }),
                26.0,
                |s, idx| {
                    let next = if idx == 1 { "armed" } else { "press" };
                    s.client.ext.looper.start_mode = next.to_string();
                    s.proto.set_looper(json!({ "start": next }));
                },
            ))
            .child(crate::ui::widgets::segmented(
                "loop/len-mode",
                theme,
                &[tr("looper.free").to_string(), tr("looper.bars2").to_string()],
                Some(if l.length_mode == "bars" { 1 } else { 0 }),
                26.0,
                |s, idx| {
                    let next = if idx == 1 { "bars" } else { "free" };
                    s.client.ext.looper.length_mode = next.to_string();
                    s.proto
                        .set_looper(json!({ "length": next, "bars": s.client.ext.looper.bars }));
                },
            ));

        let max_bars = ui_shared::LOOPER_MAX_BARS;

        if l.length_mode == "bars" {
            let cur_bars = l.bars.clamp(1, max_bars);
            main_strip = main_strip.child(
                row()
                    .h(26.0)
                    .px(4.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.surface())
                    .border(1.0, theme.border())
                    .child(skinned_button(
                        "loop/bars-dn",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("−"),
                        Some(20.0),
                        20.0,
                        10.0,
                        cur_bars <= 1,
                        move |s| {
                            let b = (cur_bars - 1).clamp(1, max_bars);
                            s.client.ext.looper.bars = b;
                            s.proto.set_looper(json!({ "length": "bars", "bars": b }));
                        },
                    ))
                    .child(
                        text(tr_args("looper.bars", &[("count", &cur_bars)]))
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.text()),
                    )
                    .child(skinned_button(
                        "loop/bars-up",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some("+"),
                        Some(20.0),
                        20.0,
                        10.0,
                        cur_bars >= max_bars,
                        move |s| {
                            let b = (cur_bars + 1).clamp(1, max_bars);
                            s.client.ext.looper.bars = b;
                            s.proto.set_looper(json!({ "length": "bars", "bars": b }));
                        },
                    )),
            );
        }

        main_strip = main_strip
            .child(skinned_button(
                "loop/click",
                theme,
                &s.assets,
                if l.click { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(tr("common.click")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    // The looper's `click` only mirrors the metronome; the looper's settings reader
                    // ignores it (LooperServiceMessages.cpp). Toggle the metronome itself, as the
                    // WebView's looper strip does.
                    let next = !s.client.ext.looper.click;
                    s.client.ext.looper.click = next;
                    s.client.ext.metronome.enabled = next;
                    s.proto.send("setMetronome", json!({ "enabled": next }));
                },
            ))
            .child(
                row()
                    .h(26.0)
                    .px(7.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .fill(if l.tempo_locked {
                        theme.accent_tint()
                    } else {
                        theme.surface()
                    })
                    .border(1.0, if l.tempo_locked { theme.accent() } else { theme.border() })
                    .cursor(Cursor::Pointer)
                    .help(if l.tempo_locked {
                        tr("looper.tempoLockedToTheLoop")
                    } else {
                        tr("common.metronome")
                    })
                    .on_press(|s: &mut AppState| s.metronome_modal_open = true)
                    .child(
                        text(if l.tempo_locked {
                            format!("🔒 {}", tr_args("common.bpm", &[("tempo", &format!("{:.0}", bpm))]))
                        } else {
                            tr_args("common.bpm", &[("tempo", &format!("{:.0}", bpm))])
                        })
                        .font(theme.ui_font(10.0, 600.0))
                        .color(if l.tempo_locked {
                            theme.accent()
                        } else {
                            theme.text_secondary()
                        }),
                    ),
            )
            .child(skinned_button(
                "loop/opts",
                theme,
                &s.assets,
                if s.looper_options_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(tr("common.options")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    s.looper_options_open = !s.looper_options_open;

                    if s.looper_options_open {
                        s.looper_projects_open = false;
                        s.looper_export_open = false;
                    }
                },
            ))
            .child(spacer())
            .child(skinned_button(
                "loop/layers",
                theme,
                &s.assets,
                if s.looper_layers_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(&if l.layer_count > 0 {
                    tr_args("looper.layers", &[("layerCount", &l.layer_count)])
                } else {
                    tr("common.layers").to_string()
                }),
                None,
                24.0,
                10.0,
                false,
                |s| s.looper_layers_open = !s.looper_layers_open,
            ))
            .child(
                skinned_button(
                    "loop/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        s.looper_strip_open = false;
                    },
                )
                .help(tr("common.close")),
            );
        main_strip
    });

    let mut container = col().w_full().fill(theme.bar()).border(1.0, theme.border());

    if l.recoverable {
        container = container.child(
            row()
                .w_full()
                .px(12.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .fill(set_alpha(theme.warning(), 0.16))
                .child(
                    text(tr("looper.theLastSessionEndedWith"))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.warning()),
                )
                .child(spacer())
                .child(skinned_button(
                    "loop/recov",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    None,
                    Some(tr("looper.recover")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.send("recoverLooperSession", json!({}));
                    },
                ))
                .child(skinned_button(
                    "loop/disc",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.discard")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.send("dismissLooperRecovery", json!({}));
                    },
                )),
        );
    }

    container = container.child(main_strip);

    // The open panels share half the window, and scroll: a long list of loops, riffs or layers
    // would otherwise push the page and the footer out of it.
    let open_panels = [
        s.looper_options_open,
        s.looper_projects_open,
        s.looper_export_open,
        s.looper_layers_open,
    ]
    .iter()
    .filter(|open| **open)
    .count()
    .max(1);
    let panel_room = (s.viewport[1] * 0.5 / open_panels as f32).max(96.0);

    if s.looper_options_open {
        container = container.child(looper_scrolled(
            "opts",
            panel_room,
            theme,
            looper_options::build_looper_options_panel(s, theme, l),
        ));
    }

    if s.looper_projects_open {
        container = container.child(looper_scrolled(
            "loops",
            panel_room,
            theme,
            looper_options::build_looper_projects_panel(s, theme, l),
        ));
    }

    if s.looper_export_open {
        container = container.child(looper_scrolled(
            "export",
            panel_room,
            theme,
            looper_options::build_looper_export_panel(s, theme, l),
        ));
    }

    if s.looper_layers_open {
        container = container.child(looper_scrolled(
            "layers",
            panel_room,
            theme,
            looper_layers::build_looper_layers_panel(s, theme, l),
        ));
    }

    container
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_lines_start_where_the_metronomes_bar_does() {
        let lines = |bars, click| looper_bar_lines(bars, click).collect::<Vec<_>>();
        assert_eq!(lines(4, 0.0), [0.25, 0.5, 0.75]);
        assert_eq!(lines(2, 0.5), [0.25, 0.75]);
        assert_eq!(lines(1, 0.0), Vec::<f32>::new());
        assert_eq!(lines(1, 0.25), [0.75]);
        assert_eq!(lines(0, 0.5), Vec::<f32>::new());
        assert_eq!(lines(2, 1.5), [0.5]);
    }
}

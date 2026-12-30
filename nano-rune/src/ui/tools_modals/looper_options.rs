use super::*;

/// What the strip has no room for, behind its More key: Redo and Clear, how a take starts and ends,
/// the options, and the loop's project when that is not in the strip.
pub(super) fn build_looper_more_panel(s: &AppState, theme: &Theme, l: &LooperState) -> El {
    let line = || row().w_full().gap(10.0).center_y().flex_wrap();
    col()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(10.0)
        .fill(theme.surface())
        .child(
            line().children(redo_and_clear(s, theme, l)).children(
                (!looper::project_in_strip(s))
                    .then(|| project_controls(s, theme, l))
                    .into_iter()
                    .flatten(),
            ),
        )
        .child(line().children(modes(s, theme, l)))
        .child(options(s, theme, l))
}

fn redo_and_clear(s: &AppState, theme: &Theme, l: &LooperState) -> [El; 2] {
    [
        looper::learn(
            s,
            skinned_button(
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
            ),
            "redo",
        ),
        looper::learn(
            s,
            skinned_button(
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
            ),
            "clear",
        ),
    ]
}

/// The loop's name, and saving, opening and exporting it.
pub(super) fn project_controls(s: &AppState, theme: &Theme, l: &LooperState) -> [El; 4] {
    [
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
                    .help(tr("common.loopName"))
                    .placeholder(tr("common.untitledLoop"), theme.text_muted())
                    .color(theme.text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.looper_title_edit)
                    .on_submit(|s: &mut AppState, _tx| looper::save_loop(s)),
            ),
        skinned_button(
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
            looper::save_loop,
        ),
        skinned_button(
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
                    s.looper_export_open = false;
                    s.proto.send("getLooperProjects", json!({}));
                }
            },
        ),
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
                }
            },
        )
        .help(tr("looper.exportTheLoop").to_string()),
    ]
}

/// How a take starts and how long it is, the click and the tempo.
fn modes(s: &AppState, theme: &Theme, l: &LooperState) -> Vec<El> {
    let named = |label: &'static str, control: El| {
        row()
            .gap(6.0)
            .center_y()
            .child(
                text(tr(label))
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.text_secondary()),
            )
            .child(control)
    };
    let start = crate::ui::widgets::segmented(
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
    );
    let length = crate::ui::widgets::segmented(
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
    );
    let max_bars = ui_shared::LOOPER_MAX_BARS;
    let bars = (l.length_mode == "bars").then(|| {
        let cur_bars = l.bars.clamp(1, max_bars);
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
                Some(24.0),
                24.0,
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
                Some(24.0),
                24.0,
                10.0,
                cur_bars >= max_bars,
                move |s| {
                    let b = (cur_bars + 1).clamp(1, max_bars);
                    s.client.ext.looper.bars = b;
                    s.proto.set_looper(json!({ "length": "bars", "bars": b }));
                },
            ))
    });
    let click = skinned_button(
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
    );
    let bpm = if l.tempo_bpm > 1.0 {
        l.tempo_bpm
    } else {
        s.client.ext.metronome.bpm.max(30.0)
    };
    let tempo = row()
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
        );
    let mut out = vec![named("common.start", start), named("common.length", length)];
    out.extend(bars);
    out.extend([click, tempo]);
    out
}

fn options(s: &AppState, theme: &Theme, l: &LooperState) -> El {
    let level_norm = (l.level / 2.0).clamp(0.0, 1.0) as f32;
    let click_rec = l.click_while_recording;
    let mut ci_row = row().gap(4.0).center_y();

    for c in [0, 1, 2] {
        ci_row = ci_row.child(skinned_button(
            &format!("loop/opt/ci/{c}"),
            theme,
            &s.assets,
            if l.count_in_bars == c {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(&if c == 0 {
                tr("common.none").to_string()
            } else {
                tr_args("looper.bars", &[("count", &c)])
            }),
            None,
            24.0,
            11.0,
            false,
            move |s| {
                s.client.ext.looper.count_in_bars = c;
                s.proto.set_looper(json!({ "countInBars": c }));
            },
        ));
    }

    let arm_min = ui_shared::LOOPER_ARM_THRESHOLD_MIN;
    let arm_max = ui_shared::LOOPER_ARM_THRESHOLD_MAX;
    let arm_def = ui_shared::LOOPER_ARM_THRESHOLD_DEFAULT;
    let arm_norm = ((l.arm_threshold_db - arm_min) / (arm_max - arm_min).max(1.0)).clamp(0.0, 1.0) as f32;
    let arm_def_norm = ((arm_def - arm_min) / (arm_max - arm_min).max(1.0)).clamp(0.0, 1.0) as f32;
    let arm_row = row()
        .gap(6.0)
        .center_y()
        .child(
            h_slider("loop/opt/arm-sl", theme, 110.0, arm_norm, arm_def_norm, move |s, n| {
                let db = (arm_min + (n as f64) * (arm_max - arm_min))
                    .round()
                    .clamp(arm_min, arm_max);
                s.client.ext.looper.arm_threshold_db = db;
                s.proto.set_looper(json!({ "armThresholdDb": db }));
            })
            .help(tr("looper.armThreshold")),
        )
        .child(
            text(format!("{:.0} dB", l.arm_threshold_db))
                .font(theme.ui_font(10.0, 600.0))
                .color(theme.text()),
        );

    let mut max_row = row().gap(4.0).center_y();

    for &sec in ui_shared::LOOPER_MAX_SECONDS_OPTIONS {
        let active = (l.max_seconds - sec as f64).abs() < 5.0;
        max_row = max_row.child(skinned_button(
            &format!("loop/opt/max/{sec}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(&format!("{sec}s")),
            None,
            24.0,
            11.0,
            false,
            move |s| {
                s.client.ext.looper.max_seconds = sec as f64;
                s.proto.set_looper(json!({ "maxSeconds": sec }));
            },
        ));
    }

    col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .flex_wrap()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(tr("looper.loopLevel"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(looper::learn(
                            s,
                            h_slider("loop/opt/lvl", theme, 100.0, level_norm, 0.5, |s, n| {
                                let v = (n as f64 * 2.0).clamp(0.0, 2.0);
                                s.client.ext.looper.level = v;
                                s.proto.set_looper(json!({ "level": v }));
                            })
                            .help(tr("looper.loopLevel")),
                            "level",
                        ))
                        .child(
                            text(format!("{:.0}%", l.level * 100.0))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text()),
                        ),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("common.countIn"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(ci_row),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            toggle_switch("loop/opt/click-rec", theme, click_rec, false, move |s| {
                                let next = !click_rec;
                                s.client.ext.looper.click_while_recording = next;
                                s.proto.set_looper(json!({ "clickWhileRecording": next }));
                            })
                            .help(tr("looper.clickWhileRecording2")),
                        )
                        .child(
                            text(tr("looper.clickWhileRecording2"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        ),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("looper.afterABarsTake"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(skinned_button(
                            "loop/opt/af-play",
                            theme,
                            &s.assets,
                            if l.after_record != "overdub" {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("common.play")),
                            None,
                            24.0,
                            11.0,
                            false,
                            |s| {
                                s.client.ext.looper.after_record = "play".to_string();
                                s.proto.set_looper(json!({ "afterRecord": "play" }));
                            },
                        ))
                        .child(skinned_button(
                            "loop/opt/af-dub",
                            theme,
                            &s.assets,
                            if l.after_record == "overdub" {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("looper.overdub")),
                            None,
                            24.0,
                            11.0,
                            false,
                            |s| {
                                s.client.ext.looper.after_record = "overdub".to_string();
                                s.proto.set_looper(json!({ "afterRecord": "overdub" }));
                            },
                        )),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .flex_wrap()
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("looper.armThreshold"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(arm_row),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("looper.longestLoop"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(max_row),
                ),
        )
}

pub(super) fn build_looper_export_panel(s: &AppState, theme: &Theme, l: &LooperState) -> El {
    // The loop as files: its mix, once round or a few times, or each layer.
    let times = ui_shared::LOOPER_EXPORT_REPEATS;
    let export_button = |key: &str, label: &str, tip: String, what: &'static str, repeats: i32| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(label),
            None,
            24.0,
            10.0,
            l.layer_count == 0,
            move |s| {
                s.looper_export_open = false;
                s.proto
                    .send("exportLooperProject", json!({ "as": what, "repeats": repeats }));
            },
        )
        .help(tip)
    };
    col().w_full().px(12.0).py(8.0).fill(theme.surface()).child(
        row()
            .gap(6.0)
            .center_y()
            .flex_wrap()
            .child(export_button(
                "loop/export/mix",
                tr("looper.exportMix"),
                tr("looper.exportMixTip").to_string(),
                "mix",
                1,
            ))
            .child(export_button(
                "loop/export/mix-times",
                &tr_args("looper.exportMixTimes", &[("count", &times)]),
                tr_args("looper.exportMixTimesTip", &[("count", &times)]),
                "mix",
                times,
            ))
            .child(export_button(
                "loop/export/stems",
                tr("looper.exportEachLayer"),
                tr("looper.exportEachLayerTip").to_string(),
                "stems",
                1,
            )),
    )
}

pub(super) fn build_looper_projects_panel(s: &AppState, theme: &Theme, l: &LooperState) -> El {
    let mut pcol = col().w_full().px(12.0).py(8.0).gap(5.0).fill(theme.surface());
    let heading = |key: &str| {
        text(tr_upper(key))
            .font(theme.ui_font(11.0, 700.0).tracking(0.8))
            .color(theme.text_muted())
    };
    pcol = pcol.child(heading("looper.savedLoops"));

    if l.projects.is_empty() {
        pcol = pcol.child(
            text(tr("looper.noSavedLoopsYet"))
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_muted()),
        );
    } else {
        let need_load_confirm = l.dirty;

        for pr in &l.projects {
            let pid1 = pr.id.clone();
            let pid2 = pr.id.clone();
            let title = if pr.title.is_empty() {
                tr("common.untitledLoop")
            } else {
                pr.title.as_str()
            };
            let del_name = title.to_string();
            let mut detail = tr_args(
                "looper.layers3",
                &[
                    ("lengthSec", &format!("{:.1} s", pr.length_sec)),
                    ("count", &pr.layer_count),
                ],
            );

            if pr.bars > 0 {
                detail += &tr_args("looper.bars3", &[("bars", &pr.bars)]);
            }

            pcol = pcol.child(
                row()
                    .key(format!("loop/proj/{}", pr.id))
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.card())
                    .border(
                        1.0,
                        if pr.id == l.project_id {
                            set_alpha(theme.accent(), 0.62)
                        } else {
                            theme.border()
                        },
                    )
                    .child(
                        text(title)
                            .font(theme.ui_font(11.5, 600.0))
                            .color(theme.text())
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(text(detail).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()))
                    .child(skinned_button(
                        &format!("loop/pload/{}", pr.id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.open")),
                        None,
                        24.0,
                        11.0,
                        false,
                        move |s| {
                            if need_load_confirm {
                                s.ask_to_save(
                                    tr("looper.saveTheLoopPlayingFirst"),
                                    SaveFirst::Loop,
                                    ConfirmAction::LoadLooperProject(pid1.clone()),
                                );
                            } else {
                                s.proto.send("loadLooperProject", json!({ "projectId": pid1 }));
                                s.looper_projects_open = false;
                            }
                        },
                    ))
                    .child(skinned_button(
                        &format!("loop/pdel/{}", pr.id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-trash"),
                        None,
                        Some(24.0),
                        24.0,
                        11.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("common.deleteLoop"),
                                tr_args("common.deleteLayoutThisCannotBe", &[("name", &del_name)]),
                                tr("common.delete"),
                                ConfirmAction::DeleteLooperProject(pid2.clone()),
                            );
                        },
                    )),
            );
        }
    }

    pcol
}

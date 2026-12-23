use super::*;

pub(super) fn build_looper_options_panel(s: &AppState, theme: &Theme, l: &LooperState) -> El {
    let level_norm = (l.level / 2.0).clamp(0.0, 1.0) as f32;
    let align_ms = l.align_offset_ms;
    let click_rec = l.click_while_recording;
    let mem_pct = if l.memory_budget_mb > 1.0 {
        ((l.memory_mb / l.memory_budget_mb) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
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
            22.0,
            9.5,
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
        .child(h_slider(
            "loop/opt/arm-sl",
            theme,
            110.0,
            arm_norm,
            arm_def_norm,
            move |s, n| {
                let db = (arm_min + (n as f64) * (arm_max - arm_min))
                    .round()
                    .clamp(arm_min, arm_max);
                s.client.ext.looper.arm_threshold_db = db;
                s.proto.set_looper(json!({ "armThresholdDb": db }));
            },
        ))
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
            22.0,
            9.5,
            false,
            move |s| {
                s.client.ext.looper.max_seconds = sec as f64;
                s.proto.set_looper(json!({ "maxSeconds": sec }));
            },
        ));
    }

    let mut mem_row = row().gap(4.0).center_y();

    for &mb in ui_shared::LOOPER_MEMORY_BUDGET_OPTIONS {
        let active = (l.memory_budget_mb - mb as f64).abs() < 16.0;
        mem_row = mem_row.child(skinned_button(
            &format!("loop/opt/mem/{mb}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(&if mb < 1024 {
                tr_args("common.mb", &[("bytes", &mb)])
            } else {
                tr_args("looper.gb", &[("value", &(mb / 1024))])
            }),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.client.ext.looper.memory_budget_mb = mb as f64;
                s.proto.set_looper(json!({ "memoryBudgetMb": mb }));
            },
        ));
    }

    let align_min = ui_shared::LOOPER_ALIGN_OFFSET_MIN;
    let align_max = ui_shared::LOOPER_ALIGN_OFFSET_MAX;

    col()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .fill(theme.surface())
        .child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .flex_wrap()
                .child(
                    text(tr_upper("looper.looperOptions"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(tr("looper.loopLevel"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(h_slider("loop/opt/lvl", theme, 100.0, level_norm, 0.5, |s, n| {
                            let v = (n as f64 * 2.0).clamp(0.0, 2.0);
                            s.client.ext.looper.level = v;
                            s.proto.set_looper(json!({ "level": v }));
                        }))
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
                        .child(toggle_switch("loop/opt/click-rec", theme, click_rec, false, move |s| {
                            let next = !click_rec;
                            s.client.ext.looper.click_while_recording = next;
                            s.proto.set_looper(json!({ "clickWhileRecording": next }));
                        }))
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
                            22.0,
                            9.5,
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
                            22.0,
                            9.5,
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
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("looper.timingOffset"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(skinned_button(
                            "loop/opt/al-",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("−"),
                            Some(20.0),
                            20.0,
                            9.5,
                            false,
                            move |s| {
                                let v = (align_ms - 1.0).clamp(align_min, align_max);
                                s.client.ext.looper.align_offset_ms = v;
                                s.proto.set_looper(json!({ "alignOffsetMs": v }));
                            },
                        ))
                        .child(
                            text(format!("{align_ms:+.0} ms"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text()),
                        )
                        .child(skinned_button(
                            "loop/opt/al+",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("+"),
                            Some(20.0),
                            20.0,
                            9.5,
                            false,
                            move |s| {
                                let v = (align_ms + 1.0).clamp(align_min, align_max);
                                s.client.ext.looper.align_offset_ms = v;
                                s.proto.set_looper(json!({ "alignOffsetMs": v }));
                            },
                        )),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            text(tr("looper.memoryLimit"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(mem_row)
                        .child(
                            text(tr_args(
                                "looper.mbInUse",
                                &[
                                    ("memoryMb", &format!("{:.0}", l.memory_mb)),
                                    ("memoryBudgetMb", &format!("{:.0}", l.memory_budget_mb)),
                                ],
                            ))
                            .font(theme.ui_font(9.5, 600.0))
                            .color(if mem_pct > 80.0 {
                                theme.warning()
                            } else {
                                theme.text_muted()
                            }),
                        ),
                ),
        )
}

pub(super) fn build_looper_projects_panel(s: &AppState, theme: &Theme, l: &LooperState) -> El {
    let mut pcol = col().w_full().px(12.0).py(8.0).gap(5.0).fill(theme.surface());
    let heading = |key: &str| {
        text(tr_upper(key))
            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
            .color(theme.text_muted())
    };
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
                s.looper_projects_open = false;
                s.proto
                    .send("exportLooperProject", json!({ "as": what, "repeats": repeats }));
            },
        )
        .help(tip)
    };
    pcol = pcol
        .child(heading("looper.exportThisLoop"))
        .child(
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
        .child(heading("looper.savedLoops"));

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
                        ButtonLook::Primary,
                        None,
                        Some(tr("common.open")),
                        None,
                        22.0,
                        10.0,
                        false,
                        move |s| {
                            if need_load_confirm {
                                s.ask_confirm(
                                    tr("looper.openLoop"),
                                    tr("looper.openThisLoopTheOne"),
                                    tr("common.open"),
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
                        Some(22.0),
                        22.0,
                        10.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("common.deleteLoop"),
                                tr("looper.deleteThisSavedLoop"),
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

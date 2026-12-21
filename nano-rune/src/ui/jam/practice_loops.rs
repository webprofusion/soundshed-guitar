use super::*;

pub(super) fn activate_practice_loop(s: &mut AppState, i: usize) -> bool {
    let Some((start, end, settings)) = s
        .client
        .ext
        .practice
        .saved_loops
        .get(i)
        .map(|l| (l.start_sec, l.end_sec, l.settings))
    else {
        return false;
    };

    // The loop's own gain, balance, speed and pitch go first so the engine's
    // restart computes at this loop's speed (matching WebView & Nano Q).
    match settings {
        Some(st) => {
            let pr = &mut s.client.ext.practice;
            pr.gain = st.gain;
            pr.balance = st.balance;
            pr.speed = st.speed;
            pr.pitch_st = st.pitch_semitones.round() as i32;
            s.proto.set_practice_tool_gain(st.gain);
            s.proto.set_practice_tool_balance(st.balance);
            s.proto
                .practice_cmd("setPracticeToolSpeed", json!({ "ratio": st.speed }));
            s.proto.practice_cmd(
                "setPracticeToolPitch",
                json!({ "semitones": st.pitch_semitones.round() as i32 }),
            );
        }
        None => {
            let pr = &mut s.client.ext.practice;
            let st = crate::model_ext::PracticeLoopSettings::of(pr);

            if let Some(l) = pr.saved_loops.get_mut(i) {
                l.settings = Some(st);
            }

            s.proto.save_practice_loops(&mut s.client);
        }
    }

    let pr = &mut s.client.ext.practice;
    pr.active_loop_idx = Some(i);
    pr.looping = true;
    pr.loop_start_sec = start;
    pr.loop_end_sec = end;
    pr.position_sec = start;
    s.pt_last_click_sec = None;
    s.proto.practice_cmd(
        "setPracticeToolLoopRegion",
        json!({ "startSec": start, "endSec": end, "restart": true }),
    );
    true
}

pub(super) fn play_practice_loop_from_start(s: &mut AppState, i: usize) {
    if s.client.ext.practice.duration_sec <= 0.0 {
        return;
    }

    s.pt_editing_loop_idx = None;

    if activate_practice_loop(s, i) {
        s.proto
            .practice_cmd("setPracticeToolTransport", json!({ "action": "play" }));
    }
}

/// The WebView Practice Tool's project bar (`practiceTool/projectsPanel.ts`): pick a saved
/// project, delete it, or save the loaded track, its loops and settings under a name.
pub(super) fn practice_project_bar(s: &AppState, theme: &Theme) -> El {
    let projects = crate::practice_projects::list(s);
    let has_track = !s.client.ext.practice.file_path.is_empty();
    let sel = projects.iter().position(|p| p.id == s.pt_project_sel);

    let label = match sel {
        Some(i) => projects[i].name.clone(),
        None if projects.is_empty() => tr("jam.noSavedProjects").to_string(),
        None => tr("jam.chooseAProject").to_string(),
    };

    let ids: Vec<String> = projects.iter().map(|p| p.id.clone()).collect();
    let items: Vec<DropdownItem> = projects
        .iter()
        .enumerate()
        .map(|(i, p)| {
            DropdownItem::new(
                if p.has_preset {
                    format!("{} ♪", p.name)
                } else {
                    p.name.clone()
                },
                sel == Some(i),
            )
        })
        .collect();
    let picker = dropdown("pt/proj", s, theme, &label, Some(170.0), 26.0, items, move |s, i| {
        if let Some(id) = ids.get(i) {
            let id = id.clone();
            s.recall_practice_project(&id);
        }
    });
    let sel_id = s.pt_project_sel.clone();
    let sel_name = sel.map(|i| projects[i].name.clone()).unwrap_or_default();
    let include = s.pt_project_include_preset;
    let hint = if sel.is_some() {
        tr("jam.recallsThisTrackItsLoops")
    } else if has_track {
        tr("practice.saveTheLoadedTrackIts")
    } else {
        tr("practice.loadATrackToSave")
    };
    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(fit_row(s, "pt/project-bar", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("common.practiceTool"))
                        .font(theme.ui_font(12.5, 800.0))
                        .color(theme.text()),
                )
                .child(picker)
                .child(skinned_button(
                    "pt/proj-del",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-trash"),
                    Some(tr("common.delete")),
                    None,
                    26.0,
                    10.5,
                    sel.is_none(),
                    move |s| {
                        s.ask_confirm(
                            tr("jam.deleteProject"),
                            tr_args("jam.deleteThePracticeProjectThe", &[("selName", &sel_name)]),
                            tr("common.delete"),
                            ConfirmAction::DeletePracticeProject(sel_id.clone()),
                        );
                    },
                ))
                .child(spacer())
                .child(
                    row()
                        .w(150.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.pt_project_name, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.projectName"))
                                .placeholder(tr("common.projectName"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.pt_project_name),
                        ),
                )
                .child(
                    row()
                        .key("pt/proj-preset")
                        .role("checkbox")
                        .focusable(true)
                        .h(26.0)
                        .gap(5.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .help(tr("jam.alsoRecallTheSelectedPreset"))
                        .on_press(move |s: &mut AppState| s.pt_project_include_preset = !include)
                        .child(
                            el().size(14.0, 14.0)
                                .radius(3.0)
                                .center()
                                .fill(if include { theme.accent() } else { theme.input() })
                                .border(
                                    1.5,
                                    if include {
                                        theme.accent()
                                    } else {
                                        set_alpha(theme.text(), 0.55)
                                    },
                                )
                                .child(if include {
                                    icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(tr("common.preset"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_secondary()),
                        ),
                )
                .child(skinned_button(
                    "pt/proj-save",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-save"),
                    Some(tr("common.save")),
                    None,
                    26.0,
                    10.5,
                    !has_track,
                    |s| {
                        let name = s.pt_project_name.text.trim().to_string();
                        let exists = !name.is_empty()
                            && crate::practice_projects::list(s)
                                .iter()
                                .any(|p| p.name.eq_ignore_ascii_case(&name));

                        if exists {
                            s.ask_confirm(
                                tr("practice.overwriteProject"),
                                tr_args("practice.overwriteTheSavedProject", &[("name", &name)]),
                                tr("effects.overwrite"),
                                ConfirmAction::OverwritePracticeProject,
                            );
                        } else {
                            s.save_practice_project();
                        }
                    },
                ))
        }))
        .child(
            text(hint)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
}

// ── Section 4: Practice Tool (Waveform, Speed/Pitch, Stems, Smart Metronome) ───

pub(super) fn build_practice_loops_tab(s: &AppState, theme: &Theme, pt: &crate::model_ext::PracticeToolState) -> El {
    // Loop A/B creation, activation, editing, and persistence
    let has_file = !pt.file_path.is_empty() && pt.duration_sec > 0.25;
    let a_sec = pt.loop_start_sec;
    let b_sec = pt.loop_end_sec;
    let mut lcol = col().w_full().gap(8.0).child(fit_row(s, "pt/loop-bar", || {
        row()
            .padding(10.0)
            .gap(6.0)
            .center_y()
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(skinned_button(
                "pt/set-a",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(&tr_args("jam.setAS", &[("aSec", &format!("{:.1}", a_sec))])),
                None,
                24.0,
                10.0,
                !has_file,
                |s| {
                    let pos = s.client.ext.practice.position_sec;
                    let dur = s.client.ext.practice.duration_sec;
                    s.client.ext.practice.loop_start_sec = pos;

                    if s.client.ext.practice.loop_end_sec <= pos + 0.25 {
                        s.client.ext.practice.loop_end_sec = (pos + 8.0).min(dur);
                    }

                    let a = s.client.ext.practice.loop_start_sec;
                    let b = s.client.ext.practice.loop_end_sec;

                    if b > a + 0.25 {
                        s.client.ext.practice.looping = true;
                        s.proto.practice_cmd(
                            "setPracticeToolLoopRegion",
                            json!({ "startSec": a, "endSec": b, "restart": false }),
                        );
                        s.proto
                            .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                    }
                },
            ))
            .child(skinned_button(
                "pt/set-b",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(&tr_args("jam.setBS", &[("bSec", &format!("{:.1}", b_sec))])),
                None,
                24.0,
                10.0,
                !has_file,
                |s| {
                    let pos = s.client.ext.practice.position_sec;

                    if pos > s.client.ext.practice.loop_start_sec + 0.25 {
                        s.client.ext.practice.loop_end_sec = pos;
                        let a = s.client.ext.practice.loop_start_sec;
                        s.client.ext.practice.looping = true;
                        s.proto.practice_cmd(
                            "setPracticeToolLoopRegion",
                            json!({ "startSec": a, "endSec": pos, "restart": false }),
                        );
                        s.proto
                            .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                    }
                },
            ))
            .child(skinned_button(
                "pt/clr-ab",
                theme,
                &s.assets,
                ButtonLook::Tool,
                narrow_icon("ui-close"),
                Some(tr("jam.clearAB")),
                None,
                24.0,
                10.0,
                b_sec <= a_sec,
                |s| {
                    s.client.ext.practice.loop_start_sec = 0.0;
                    s.client.ext.practice.loop_end_sec = 0.0;
                    s.client.ext.practice.active_loop_idx = None;
                    s.client.ext.practice.looping = false;
                    s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                    s.proto
                        .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                },
            ))
            .child(
                row()
                    .w(140.0)
                    .h(24.0)
                    .px(8.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.practice_loop_name, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("common.loopName"))
                            .placeholder(tr("jam.loopName"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.practice_loop_name),
                    ),
            )
            .child(skinned_button(
                "pt/save-ab",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-plus"),
                Some(tr("common.saveLoop")),
                None,
                24.0,
                10.0,
                !has_file || b_sec <= a_sec + 0.25,
                |s| {
                    let name = s.practice_loop_name.text.trim().to_string();
                    let label = if name.is_empty() {
                        tr_args("jam.loop", &[("count", &(s.client.ext.practice.saved_loops.len() + 1))])
                    } else {
                        name
                    };
                    let a = s.client.ext.practice.loop_start_sec;
                    let b = s.client.ext.practice.loop_end_sec;
                    let pr = &mut s.client.ext.practice;
                    let id = crate::model_ext::new_practice_loop_id(&pr.saved_loops);
                    let settings = Some(crate::model_ext::PracticeLoopSettings::of(pr));
                    pr.saved_loops.push(PracticeLoopItem {
                        id,
                        name: label,
                        start_sec: a,
                        end_sec: b,
                        settings,
                    });
                    s.proto.save_practice_loops(&mut s.client);
                    s.client.set_toast(tr("jam.savedPracticeLoop").to_string());
                },
            ))
    }));
    // Quick loop name templates
    lcol = lcol.child(
        row()
            .w_full()
            .gap(5.0)
            .center_y()
            .flex_wrap()
            .child(
                text(tr("jam.templates"))
                    .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                    .color(theme.text_muted()),
            )
            .child(skinned_button(
                "pt/tpl/intro",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("jam.intro")),
                None,
                20.0,
                9.0,
                false,
                |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.intro")),
            ))
            .child(skinned_button(
                "pt/tpl/verse",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("jam.verse")),
                None,
                20.0,
                9.0,
                false,
                |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.verse")),
            ))
            .child(skinned_button(
                "pt/tpl/chorus",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("jam.chorus")),
                None,
                20.0,
                9.0,
                false,
                |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.chorus")),
            ))
            .child(skinned_button(
                "pt/tpl/solo",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("common.solo")),
                None,
                20.0,
                9.0,
                false,
                |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("common.solo")),
            ))
            .child(skinned_button(
                "pt/tpl/bridge",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("jam.bridge")),
                None,
                20.0,
                9.0,
                false,
                |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.bridge")),
            )),
    );

    for (i, lp) in pt.saved_loops.iter().enumerate() {
        let start = lp.start_sec;
        let end = lp.end_sec;
        let is_active = pt.active_loop_idx == Some(i) && pt.looping;
        let is_renaming = s.pt_editing_loop_idx == Some(i);
        let lp_name_init = lp.name.clone();
        let name_widget = if is_renaming {
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(24.0)
                .px(6.0)
                .center_y()
                .radius(4.0)
                .fill(theme.input())
                .border(1.0, theme.accent())
                .child(
                    text_input(&s.pt_editing_loop_name, theme.ui_font(11.0, 600.0))
                        .single_line()
                        .label(tr("jam.renameLoop"))
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| &mut s.pt_editing_loop_name)
                        .on_submit(move |s: &mut AppState, _tx| {
                            let nn = s.pt_editing_loop_name.text.trim().to_string();

                            if !nn.is_empty() {
                                if let Some(l) = s.client.ext.practice.saved_loops.get_mut(i) {
                                    l.name = nn;
                                }

                                s.proto.save_practice_loops(&mut s.client);
                            }

                            s.pt_editing_loop_idx = None;
                        }),
                )
        } else {
            text(lp.name.as_str())
                .font(theme.ui_font(11.5, 600.0))
                .color(if is_active { theme.accent() } else { theme.text() })
                .grow(1.0)
        };
        let main_widget = if is_renaming {
            row().grow(1.0).min_w(0.0).gap(8.0).center_y().child(name_widget).child(
                text(format!("{start:.1}s – {end:.1}s"))
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.text_muted()),
            )
        } else {
            row()
                .key(format!("pt/lp-main/{i}"))
                .grow(1.0)
                .min_w(0.0)
                .py(4.0)
                .gap(8.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .on_double_press(move |s: &mut AppState| play_practice_loop_from_start(s, i))
                .child(name_widget)
                .child(
                    text(format!("{start:.1}s – {end:.1}s"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted()),
                )
        };
        lcol = lcol.child(
            row()
                .key(format!("pt/lp/{i}"))
                .w_full()
                .px(10.0)
                .py(if is_renaming { 6.0 } else { 2.0 })
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if is_active { theme.accent_tint() } else { theme.card() })
                .border(1.0, if is_active { theme.accent() } else { theme.border() })
                .child(main_widget)
                .child(
                    skinned_button(
                        &format!("pt/lp-ren/{i}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some(if is_renaming { "ui-check" } else { "ui-pencil" }),
                        None,
                        Some(22.0),
                        22.0,
                        10.0,
                        false,
                        move |s| {
                            if s.pt_editing_loop_idx == Some(i) {
                                let nn = s.pt_editing_loop_name.text.trim().to_string();

                                if !nn.is_empty() {
                                    if let Some(l) = s.client.ext.practice.saved_loops.get_mut(i) {
                                        l.name = nn;
                                    }

                                    s.proto.save_practice_loops(&mut s.client);
                                }

                                s.pt_editing_loop_idx = None;
                            } else {
                                s.pt_editing_loop_idx = Some(i);
                                s.pt_editing_loop_name = crate::text_field::TextEdit::new(&lp_name_init);
                            }
                        },
                    )
                    .help(tr("jam.renameLoop")),
                )
                .child(skinned_button(
                    &format!("pt/lp-go/{i}"),
                    theme,
                    &s.assets,
                    if is_active {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Primary
                    },
                    Some(if is_active { "ui-stop" } else { "ui-play" }),
                    Some(if is_active {
                        tr("common.active")
                    } else {
                        tr("common.loop")
                    }),
                    None,
                    22.0,
                    10.0,
                    false,
                    move |s| {
                        if is_active {
                            s.client.ext.practice.active_loop_idx = None;
                            s.client.ext.practice.looping = false;
                            s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                            s.proto
                                .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                        } else {
                            activate_practice_loop(s, i);
                        }
                    },
                ))
                .child(skinned_button(
                    &format!("pt/lp-del/{i}"),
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
                        let name = s
                            .client
                            .ext
                            .practice
                            .saved_loops
                            .get(i)
                            .map(|l| l.name.clone())
                            .unwrap_or_default();
                        s.ask_confirm(
                            tr("common.deleteLoop"),
                            format!("{} \"{name}\"?", tr("common.deleteLoop")),
                            tr("common.delete"),
                            ConfirmAction::DeletePracticeLoop(i),
                        );
                    },
                )),
        );
    }

    if pt.saved_loops.is_empty() {
        lcol = lcol.child(
            text(tr("jam.setABPointsDuring"))
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_muted()),
        );
    }

    lcol
}

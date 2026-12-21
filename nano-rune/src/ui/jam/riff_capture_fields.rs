use super::*;

pub(super) fn append_riff_capture_fields(
    s: &AppState,
    theme: &Theme,
    c: &crate::model_ext::RiffCaptureState,
    is_editing: bool,
    sr: f64,
    er: f64,
    card: El,
) -> El {
    card.child(fit_row(s, "rcap/transport", || {
        let edit_tid = c.editing_take_id.clone();
        row()
            .gap(8.0)
            .center_y()
            .child(if !is_editing {
                skinned_button(
                    "rcap/rec",
                    theme,
                    &s.assets,
                    if c.active || c.armed {
                        ButtonLook::Unsaved
                    } else {
                        ButtonLook::Primary
                    },
                    None,
                    Some(if c.active {
                        "■ Stop"
                    } else if c.armed {
                        tr("jam.armed")
                    } else {
                        "● Record"
                    }),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| {
                        let active = s.client.ext.riffs.capture.active || s.client.ext.riffs.capture.armed;

                        if active {
                            s.proto.send("stopRiffCapture", json!({ "canceled": false }));
                        } else {
                            let c = &s.client.ext.riffs.capture;
                            s.proto.send(
                                "armRiffCapture",
                                json!({
                                    "tempoBpm": c.tempo_bpm,
                                    "timeSigNum": c.time_sig_num,
                                    "timeSigDen": c.time_sig_den,
                                    "bars": 64,
                                    "countInBars": c.count_in_bars,
                                    "metronomeClickEnabled": c.click_enabled,
                                    "patternType": s.riff_cap_pattern_type,
                                }),
                            );
                        }
                    },
                )
            } else {
                let rates = ui_shared::RENDER_SAMPLE_RATES;
                let cur_sr = s.jam_riff_export_rate;
                let cur = rates.iter().find(|r| r.value == cur_sr).unwrap_or(&rates[0]);
                let cur_lbl = tr_args("jam.export", &[("label", &tr_text(cur.label))]);
                dropdown(
                    "rcap/exp-sr",
                    s,
                    theme,
                    &cur_lbl,
                    Some(164.0),
                    28.0,
                    rates
                        .iter()
                        .map(|r| {
                            DropdownItem::new(
                                tr_args("jam.export", &[("label", &tr_text(r.label))]),
                                r.value == cur.value,
                            )
                        })
                        .collect(),
                    move |s, i| {
                        s.jam_riff_export_rate = rates.get(i).map_or(0, |r| r.value);
                    },
                )
            })
            .child(spacer())
            .child(skinned_button(
                "rcap/prev",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-play"),
                Some(tr("common.preview")),
                None,
                28.0,
                11.0,
                !c.has_audio && !is_editing,
                move |s| {
                    let rep = s.jam_riff_repeat;

                    if is_editing && !edit_tid.is_empty() {
                        s.client.ext.riffs.playing_take_id = edit_tid.clone();
                        s.proto.send(
                            "previewRiffTake",
                            json!({
                                "takeId": edit_tid,
                                "useRiffPreset": s.client.ext.riffs.use_preset_on_playback,
                                "startRatio": sr,
                                "endRatio": er,
                                "repeat": rep,
                            }),
                        );
                    } else {
                        s.proto.send(
                            "previewCapturedRiff",
                            json!({ "startRatio": sr, "endRatio": er, "repeat": rep }),
                        );
                    }
                },
            ))
    }))
    .child(
        row()
            .w_full()
            .h(30.0)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.modal_border())
            .child(
                text_input(&s.jam_riff_save_title, theme.ui_font(12.0, 500.0))
                    .single_line()
                    .label(tr("jam.riffTitle"))
                    .placeholder(tr("jam.riffTitle2"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.jam_riff_save_title),
            ),
    )
    .child({
        let mut sug: Vec<String> = vec![
            "riff".to_string(),
            "solo".to_string(),
            "clean".to_string(),
            "heavy".to_string(),
            "acoustic".to_string(),
            "blues".to_string(),
            "metal".to_string(),
            "groove".to_string(),
        ];

        for r in &s.client.ext.riffs.riffs {
            for t in &r.tags {
                if !sug.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                    sug.push(t.clone());
                }
            }
        }

        tag_pill_input(
            "rcap/tags",
            theme,
            &s.assets,
            &s.riff_save_tag_list,
            &sug,
            &s.riff_save_tags,
            tr("jam.addTagPressEnter"),
            |s| &mut s.riff_save_tags,
            |s, tag| {
                if !s.riff_save_tag_list.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                    s.riff_save_tag_list.push(tag);
                }
            },
            |s, tag| {
                s.riff_save_tag_list.retain(|t| !t.eq_ignore_ascii_case(&tag));
            },
        )
    })
    .child(
        row()
            .w_full()
            .h(28.0)
            .px(8.0)
            .center_y()
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.modal_border())
            .child(
                text_input(&s.riff_save_notes, theme.ui_font(11.0, 400.0))
                    .single_line()
                    .label(tr("jam.riffNotes"))
                    .placeholder(tr("jam.notes"), theme.modal_text_muted())
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.riff_save_notes),
            ),
    )
    .child({
        let cur_pid = if !s.jam_riff_edit_preset_id.is_empty() {
            s.jam_riff_edit_preset_id.clone()
        } else {
            s.client.active_preset_id.clone()
        };
        let pname = s
            .client
            .preset_list
            .iter()
            .find(|p| p.id == cur_pid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| {
                if cur_pid.is_empty() {
                    tr("jam.noPresetLinked").to_string()
                } else {
                    cur_pid.clone()
                }
            });
        let preset_ids: Vec<String> = s.client.preset_list.iter().map(|p| p.id.clone()).collect();
        let preset_items: Vec<DropdownItem> = s
            .client
            .preset_list
            .iter()
            .map(|p| DropdownItem::new(p.name.as_str(), p.id == cur_pid))
            .collect();
        let pid_load = cur_pid.clone();
        let pname_load = pname.clone();
        fit_row(s, "rcap/preset", || {
            row()
                .px(8.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(
                    text(tr_upper("common.preset"))
                        .font(theme.ui_font(8.5, 700.0))
                        .color(theme.modal_text_muted()),
                )
                .child(dropdown(
                    "rcap/preset-dd",
                    s,
                    theme,
                    &pname,
                    Some(210.0),
                    24.0,
                    preset_items,
                    move |s, i| {
                        if let Some(pid) = preset_ids.get(i) {
                            s.jam_riff_edit_preset_id = pid.clone();
                        }
                    },
                ))
                .child(skinned_button(
                    "rcap/use-active",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("common.useActive")),
                    None,
                    22.0,
                    9.5,
                    s.client.active_preset_id.is_empty(),
                    |s| {
                        s.jam_riff_edit_preset_id = s.client.active_preset_id.clone();
                    },
                ))
                .child(spacer())
                .child(skinned_button(
                    "rcap/load-preset",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-play"),
                    Some(tr("common.load")),
                    None,
                    22.0,
                    9.5,
                    pid_load.is_empty(),
                    move |s| {
                        s.proto.load_preset(&pid_load);
                        s.client
                            .set_toast(tr_args("jam.loadedPreset", &[("pnameLoad", &pname_load)]));
                    },
                ))
        })
    })
    .child(
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .h(28.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.jam_riff_edit_categories, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("common.categories"))
                            .placeholder(tr("jam.categoriesEGVerseChorus"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.jam_riff_edit_categories),
                    ),
            )
            .child(
                row()
                    .grow(1.0)
                    .h(28.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.jam_riff_edit_song, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("jam.songTitle"))
                            .placeholder(tr("jam.usedInSong"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.jam_riff_edit_song),
                    ),
            )
            .child(skinned_button(
                "rcap/fav-t",
                theme,
                &s.assets,
                if s.jam_riff_edit_favorite {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some(if s.jam_riff_edit_favorite {
                    "ui-heart-filled"
                } else {
                    "ui-heart"
                }),
                None,
                Some(26.0),
                26.0,
                11.0,
                false,
                |s| {
                    s.jam_riff_edit_favorite = !s.jam_riff_edit_favorite;
                },
            ))
            .child(skinned_button(
                "rcap/used-t",
                theme,
                &s.assets,
                if s.jam_riff_edit_used {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(if s.jam_riff_edit_used {
                    tr("common.used")
                } else {
                    tr("common.unused")
                }),
                None,
                26.0,
                9.5,
                false,
                |s| {
                    s.jam_riff_edit_used = !s.jam_riff_edit_used;
                },
            )),
    )
    .child(
        row()
            .w_full()
            .justify_end()
            .gap(8.0)
            .child(skinned_button(
                "rcap/cancel",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.cancel")),
                None,
                28.0,
                11.0,
                false,
                |s| {
                    if s.client.ext.riffs.capture.active || s.client.ext.riffs.capture.armed {
                        s.proto.send("stopRiffCapture", json!({ "canceled": true }));
                    }

                    s.proto.stop_demo_audio();
                    s.close_all_popovers();
                },
            ))
            .child(skinned_button(
                "rcap/save",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-save"),
                Some(if is_editing {
                    tr("jam.updateRiff")
                } else {
                    tr("common.saveRiff")
                }),
                None,
                28.0,
                11.5,
                !c.has_audio && !is_editing,
                move |s| {
                    let title = s.jam_riff_save_title.text.trim().to_string();
                    let mut tags = s.riff_save_tag_list.clone();

                    for extra in s
                        .riff_save_tags
                        .text
                        .split(',')
                        .map(|x| x.trim())
                        .filter(|x| !x.is_empty())
                    {
                        if !tags.iter().any(|t| t.eq_ignore_ascii_case(extra)) {
                            tags.push(extra.to_string());
                        }
                    }

                    let cats: Vec<String> = s
                        .jam_riff_edit_categories
                        .text
                        .split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect();
                    let notes = s.riff_save_notes.text.trim().to_string();
                    let song = s.jam_riff_edit_song.text.trim().to_string();
                    let fav = s.jam_riff_edit_favorite;
                    let used = s.jam_riff_edit_used || !song.is_empty();
                    let chosen_pid = if !s.jam_riff_edit_preset_id.is_empty() {
                        s.jam_riff_edit_preset_id.clone()
                    } else {
                        s.client.active_preset_id.clone()
                    };
                    let chosen_pname = s
                        .client
                        .preset_list
                        .iter()
                        .find(|p| p.id == chosen_pid)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| s.client.preset_title());
                    let cap = &s.client.ext.riffs.capture;

                    if !cap.editing_riff_id.is_empty() {
                        s.proto.send(
                            "updateRiff",
                            json!({
                                "riffId": cap.editing_riff_id,
                                "takeId": cap.editing_take_id,
                                "title": if title.is_empty() { "Untitled Riff" } else { &title },
                                "categories": cats,
                                "tags": tags,
                                "notes": notes,
                                "favorite": fav,
                                "used": used,
                                "usedSongTitle": song,
                                "tempoBpm": cap.tempo_bpm,
                                "timeSigNum": cap.time_sig_num,
                                "timeSigDen": cap.time_sig_den,
                                "presetId": chosen_pid,
                                "presetName": chosen_pname,
                                "trimStartRatio": cap.start_ratio,
                                "trimEndRatio": cap.end_ratio,
                            }),
                        );
                    } else {
                        s.proto.send(
                            "saveRiffTake",
                            json!({
                                "title": if title.is_empty() { "New Riff" } else { &title },
                                "categories": cats,
                                "tags": tags,
                                "notes": notes,
                                "favorite": fav,
                                "used": used,
                                "usedSongTitle": song,
                                "tempoBpm": cap.tempo_bpm,
                                "timeSigNum": cap.time_sig_num,
                                "timeSigDen": cap.time_sig_den,
                                "bars": 64,
                                "metronomeClickEnabled": cap.click_enabled,
                                "presetId": chosen_pid,
                                "presetName": chosen_pname,
                                "trimStartRatio": cap.start_ratio,
                                "trimEndRatio": cap.end_ratio,
                            }),
                        );
                    }

                    s.close_all_popovers();
                },
            )),
    )
}

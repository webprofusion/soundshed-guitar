use super::*;

use crate::app_state::RiffFilter;

pub(super) fn riff_matches_filter(
    r: &crate::model_ext::RiffItem,
    filter: RiffFilter,
    sel_tags: &[String],
    query_lower: &str,
) -> bool {
    let matches_flag = match filter {
        RiffFilter::Favorites => r.favorite,
        RiffFilter::Unused => !r.used,
        RiffFilter::All => true,
    };

    if !matches_flag {
        return false;
    }

    let matches_tags = sel_tags.iter().all(|sel| {
        r.tags.iter().any(|t| t.eq_ignore_ascii_case(sel)) || r.categories.iter().any(|c| c.eq_ignore_ascii_case(sel))
    });

    if !matches_tags {
        return false;
    }

    query_lower.is_empty()
        || r.title.to_lowercase().contains(query_lower)
        || r.notes.to_lowercase().contains(query_lower)
        || r.tags.iter().any(|t| t.to_lowercase().contains(query_lower))
        || r.categories.iter().any(|c| c.to_lowercase().contains(query_lower))
}

pub(super) fn build_riff_library_section(s: &AppState, theme: &Theme) -> El {
    let q = s.jam_riff_search.text.to_lowercase();
    let sel_tags: Vec<String> = {
        let mut v: Vec<String> = s.jam_riff_selected_tags.iter().cloned().collect();
        v.sort_by_key(|a| a.to_lowercase());
        v
    };
    let mut tag_counts: std::collections::BTreeMap<String, (String, bool, usize)> = std::collections::BTreeMap::new();

    for r in &s.client.ext.riffs.riffs {
        let mut seen_in_riff: std::collections::HashSet<String> = std::collections::HashSet::new();

        for cat in &r.categories {
            let trimmed = cat.trim();

            if !trimmed.is_empty() {
                let key = format!("cat:{}", trimmed.to_lowercase());

                if seen_in_riff.insert(key.clone()) {
                    let entry = tag_counts.entry(key).or_insert_with(|| (trimmed.to_string(), true, 0));
                    entry.2 += 1;
                }
            }
        }

        for tg in &r.tags {
            let trimmed = tg.trim();

            if !trimmed.is_empty() {
                let key = format!("tag:{}", trimmed.to_lowercase());

                if seen_in_riff.insert(key.clone()) {
                    let entry = tag_counts.entry(key).or_insert_with(|| (trimmed.to_string(), false, 0));
                    entry.2 += 1;
                }
            }
        }
    }

    let filtered: Vec<_> = s
        .client
        .ext
        .riffs
        .riffs
        .iter()
        .filter(|r| riff_matches_filter(r, s.jam_riff_filter, &sel_tags, &q))
        .collect();

    let fbtn = |filter: RiffFilter, lbl: &'static str| {
        skinned_button(
            &format!("riff/f/{}", filter.as_usize()),
            theme,
            &s.assets,
            if s.jam_riff_filter == filter {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(lbl),
            None,
            26.0,
            10.5,
            false,
            move |s| s.jam_riff_filter = filter,
        )
    };

    let use_riff_preset = s.client.ext.riffs.use_preset_on_playback;
    let mut list = col().w_full().gap(8.0);

    for r in &filtered {
        let active_take_id = s
            .client
            .ext
            .riffs
            .selected_takes
            .get(&r.id)
            .cloned()
            .filter(|tid| r.takes.iter().any(|t| &t.id == tid))
            .unwrap_or_else(|| r.take_id.clone());
        let playing = s.client.ext.riffs.playing_take_id == active_take_id;
        let tid_play = active_take_id.clone();
        let tid_edit = active_take_id.clone();
        let tid_loop = active_take_id.clone();
        let tid_exp = active_take_id.clone();
        let rid_fav = r.id.clone();
        let rid_used = r.id.clone();
        let rid_del = r.id.clone();
        let title_edit = r.title.clone();
        let notes_edit = r.notes.clone();
        let tags_edit = r.tags.join(", ");
        let fav = r.favorite;
        let used = r.used;

        let mut take_chips = row().gap(4.0).flex_wrap();

        if r.takes.len() > 1 {
            for (ti, tk) in r.takes.iter().enumerate() {
                let is_sel = tk.id == active_take_id;
                let rid_c = r.id.clone();
                let tid_c = tk.id.clone();
                take_chips = take_chips.child(skinned_button(
                    &format!("riff/tk/{}/{ti}", r.id),
                    theme,
                    &s.assets,
                    if is_sel { ButtonLook::Active } else { ButtonLook::Tool },
                    None,
                    Some(&tr_args("jam.take", &[("value", &(ti + 1))])),
                    None,
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        s.client.ext.riffs.selected_takes.insert(rid_c.clone(), tid_c.clone());
                    },
                ));
            }
        }

        let looper_ok = s.looper_available();
        let rid_edit = r.id.clone();
        let song_edit = r.song_title.clone();
        let cat_edit = r.categories.join(", ");
        let pid_edit = r.preset_id.clone();
        let dur_edit = r.duration_sec;
        let rtitle_del = r.title.clone();
        let rate = s.jam_riff_export_rate;

        let mut more_items: Vec<DropdownItem> = Vec::new();

        if looper_ok {
            more_items.push(DropdownItem::new(tr("riffs.addToLooper"), false));
        }

        more_items.push(DropdownItem::new(tr("jam.exportRenderedWav"), false));
        more_items.push(DropdownItem::new(tr("jam.exportDiWav"), false));
        more_items.push(DropdownItem::new(tr("common.deleteRiff"), false));

        let more_dd = dropdown(
            &format!("riff/more/{}", r.id),
            s,
            theme,
            tr("common.more3"),
            None,
            26.0,
            more_items,
            move |s, idx| {
                let adj = if looper_ok { idx } else { idx + 1 };

                match adj {
                    0 => {
                        s.proto.send("addRiffAsLooperLayer", json!({ "takeId": tid_loop }));
                        s.client.set_toast(tr("jam.sentRiffToLooper"));
                    }
                    1 => {
                        let mut p = json!({ "takeId": tid_exp, "mode": "rendered" });

                        if rate > 0 {
                            p["renderSampleRate"] = json!(rate);
                        }

                        s.proto.send("exportRiffTake", p);
                        s.client.set_toast(tr("jam.exportingRenderedWav"));
                    }
                    2 => {
                        let mut p = json!({ "takeId": tid_exp, "mode": "di" });

                        if rate > 0 {
                            p["renderSampleRate"] = json!(rate);
                        }

                        s.proto.send("exportRiffTake", p);
                        s.client.set_toast(tr("jam.exportingDiWav"));
                    }
                    3 => {
                        s.ask_confirm(
                            tr("jam.deleteRiff"),
                            tr_args("jam.permanentlyDeleteRiffAndAll", &[("rtitleDel", &rtitle_del)]),
                            tr("common.delete"),
                            ConfirmAction::DeleteRiff(rid_del.clone()),
                        );
                    }
                    _ => {}
                }
            },
        );

        let mut title_row = row().w_full().gap(6.0).center_y().child(
            text(r.title.as_str())
                .font(theme.title_font(13.0))
                .color(theme.text())
                .truncate(),
        );

        if used {
            title_row = title_row.child(
                el().px(6.0)
                    .py(1.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.success(), 0.16))
                    .child(
                        text(tr("common.used"))
                            .font(theme.ui_font(8.5, 700.0))
                            .color(theme.success()),
                    ),
            );
        }

        let preset_badge = if !r.preset_id.is_empty() {
            s.client.find_preset_summary(&r.preset_id).map(|p| p.name.as_str())
        } else {
            None
        };

        if let Some(pname) = preset_badge {
            title_row = title_row.child(
                el().px(6.0)
                    .py(1.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.07))
                    .child(
                        text(pname)
                            .font(theme.ui_font(8.5, 500.0))
                            .color(theme.text_secondary())
                            .truncate(),
                    ),
            );
        }

        let rid_del_btn = r.id.clone();
        let rtitle_del_btn = r.title.clone();
        let beat_sec = if r.tempo_bpm > 1.0 { 60.0 / r.tempo_bpm } else { 0.5 };
        let bar_sec = beat_sec * r.time_sig_num.max(1) as f64 * (4.0 / r.time_sig_den.max(1) as f64);
        let est_bars = if bar_sec > 0.01 && r.duration_sec > 0.05 {
            (r.duration_sec / bar_sec).round().max(1.0) as i32
        } else {
            0
        };
        let bars_part = if est_bars > 0 {
            format!(" · {}", tr_args("riffs.barS2", &[("bars", &est_bars)]))
        } else {
            String::new()
        };
        let metrics_line = format!(
            "{}{bars_part}",
            tr_args(
                "jam.bpmS",
                &[
                    ("tempoBpm", &format!("{:.0}", r.tempo_bpm)),
                    ("timeSigNum", &r.time_sig_num),
                    ("timeSigDen", &r.time_sig_den),
                    ("durationSec", &format!("{:.1}", r.duration_sec)),
                    (
                        "count",
                        &(if r.takes.len() > 1 {
                            tr_args("common.takes", &[("count", &r.takes.len())])
                        } else {
                            String::new()
                        }),
                    ),
                ],
            )
        );
        list = list.child(
            col()
                .key(format!("riff/row/{}", r.id))
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, if playing { theme.accent() } else { theme.border() })
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(skinned_button(&format!("riff/play/{}", r.id), theme, &s.assets, if playing { ButtonLook::Active } else { ButtonLook::Primary }, Some(if playing { "ui-stop" } else { "ui-play" }), None, Some(30.0), 30.0, 12.0, false, move |s| {
                            if s.client.ext.riffs.playing_take_id == tid_play {
                                s.client.ext.riffs.playing_take_id.clear();
                                s.proto.stop_demo_audio();
                            } else {
                                s.client.ext.riffs.playing_take_id = tid_play.clone();
                                s.proto.send("previewRiffTake", json!({ "takeId": tid_play, "useRiffPreset": s.client.ext.riffs.use_preset_on_playback }));
                            }
                        }).help(if playing { tr("common.stopPreview") } else { tr("common.previewRiff") }))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(title_row)
                                .child(text(metrics_line).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())),
                        )
                        .child(skinned_button(&format!("riff/fav/{}", r.id), theme, &s.assets, if fav { ButtonLook::Active } else { ButtonLook::Tool }, Some(if fav { "ui-star-filled" } else { "ui-star" }), None, Some(26.0), 26.0, 11.5, false, move |s| {
                            s.proto.send("setRiffFavorite", json!({ "riffId": rid_fav, "favorite": !fav }));
                        }).help(if fav { tr("common.removeFromFavourites") } else { tr("jam.addToFavouritesAvailableIn") }))
                        .child(skinned_button(&format!("riff/used/{}", r.id), theme, &s.assets, if used { ButtonLook::Active } else { ButtonLook::Tool }, Some("ui-check"), None, Some(26.0), 26.0, 11.0, false, move |s| {
                            s.proto.send("markRiffUsed", json!({ "riffId": rid_used, "used": !used, "songTitle": "" }));
                        }).help(if used { tr("riffs.markAsUnused") } else { tr("common.markAsUsed") }))
                        .child(skinned_button(&format!("riff/edit/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-edit"), None, Some(26.0), 26.0, 11.0, false, move |s| {
                            s.client.ext.riffs.capture.editing_riff_id = rid_edit.clone();
                            s.client.ext.riffs.capture.editing_take_id = tid_edit.clone();
                            s.jam_riff_save_title = crate::text_field::TextEdit::new(&title_edit);
                            s.riff_save_tags = crate::text_field::TextEdit::new("");
                            s.riff_save_tag_list = tags_edit
                                .split(',')
                                .map(|x| x.trim().to_string())
                                .filter(|x| !x.is_empty())
                                .collect();
                            s.riff_save_notes = crate::text_field::TextEdit::new(&notes_edit);
                            s.jam_riff_edit_categories = crate::text_field::TextEdit::new(&cat_edit);
                            s.jam_riff_edit_favorite = fav;
                            s.jam_riff_edit_used = used;
                            s.jam_riff_edit_song = crate::text_field::TextEdit::new(&song_edit);
                            s.jam_riff_edit_preset_id = pid_edit.clone();
                            s.jam_riff_cap_tab = 0;
                            s.jam_riff_edit_adv_open = false;
                            s.jam_riff_bound_start = crate::text_field::TextEdit::new("0.00");
                            s.jam_riff_bound_end = crate::text_field::TextEdit::new(format!("{dur_edit:.2}"));
                            s.proto.send("loadRiffTakeForEdit", json!({ "takeId": tid_edit }));
                            s.jam_riff_capture_open = true;
                        }).help(tr("common.editRiff")))
                        .child(skinned_button(&format!("riff/del/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(26.0), 26.0, 11.0, false, move |s| {
                            s.ask_confirm(
                                tr("jam.deleteRiff"),
                                tr_args("jam.permanentlyDeleteRiffAndAll", &[("rtitleDel", &rtitle_del_btn)]),
                                tr("common.delete"),
                                ConfirmAction::DeleteRiff(rid_del_btn.clone()),
                            );
                        }).help(tr("common.delete")))
                        .child(more_dd),
                )
                .child(if !r.categories.is_empty() || !r.tags.is_empty() || !r.notes.trim().is_empty() {
                    let mut tr_row = row().w_full().gap(5.0).center_y().flex_wrap();

                    for cat in &r.categories {
                        let cat_c = cat.clone();
                        let is_sel = s
                            .jam_riff_selected_tags
                            .iter()
                            .any(|x| x.eq_ignore_ascii_case(&cat_c));
                        tr_row = tr_row.child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(if is_sel {
                                    theme.accent()
                                } else {
                                    theme.accent_tint()
                                })
                                .border(1.0, set_alpha(theme.accent(), 0.4))
                                .hover_fill(set_alpha(theme.accent(), 0.25))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| {
                                    if let Some(existing) = s
                                        .jam_riff_selected_tags
                                        .iter()
                                        .find(|x| x.eq_ignore_ascii_case(&cat_c))
                                        .cloned()
                                    {
                                        s.jam_riff_selected_tags.remove(&existing);
                                    } else {
                                        s.jam_riff_selected_tags.insert(cat_c.clone());
                                    }
                                })
                                .child(
                                    text(cat.as_str())
                                        .font(theme.ui_font(9.0, 600.0))
                                        .color(if is_sel { theme.on_accent() } else { theme.accent() }),
                                ),
                        );
                    }

                    for tg in &r.tags {
                        let tg_c = tg.clone();
                        let is_sel = s
                            .jam_riff_selected_tags
                            .iter()
                            .any(|x| x.eq_ignore_ascii_case(&tg_c));
                        tr_row = tr_row.child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(if is_sel {
                                    theme.accent()
                                } else {
                                    set_alpha(theme.text(), 0.07)
                                })
                                .hover_fill(theme.accent_tint())
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| {
                                    if let Some(existing) = s
                                        .jam_riff_selected_tags
                                        .iter()
                                        .find(|x| x.eq_ignore_ascii_case(&tg_c))
                                        .cloned()
                                    {
                                        s.jam_riff_selected_tags.remove(&existing);
                                    } else {
                                        s.jam_riff_selected_tags.insert(tg_c.clone());
                                    }
                                })
                                .child(text(format!("#{tg}")).font(theme.ui_font(9.0, 500.0)).color(if is_sel {
                                    theme.on_accent()
                                } else {
                                    theme.text_secondary()
                                })),
                        );
                    }

                    if !r.notes.trim().is_empty() {
                        tr_row = tr_row.child(text(r.notes.trim()).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted()).truncate());
                    }

                    tr_row
                } else {
                    el()
                })
                .child(if r.takes.len() > 1 { take_chips } else { el() }),
        );
    }

    if filtered.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(22.0)
                .gap(6.0)
                .center()
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(if s.client.ext.riffs.riffs.is_empty() {
                        tr("riffs.noRiffsYet")
                    } else {
                        tr("riffs.noMatchingRiffs")
                    })
                    .font(theme.ui_font(12.5, 700.0))
                    .color(theme.text()),
                )
                .child(
                    text(if s.client.ext.riffs.riffs.is_empty() {
                        tr("riffs.clickNewRiffToRecord")
                    } else {
                        tr("riffs.tryClearingYourSearchTags")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_secondary())
                    .max_w(s.viewport[0] - 80.0)
                    .wrap(),
                ),
        );
    }

    let total_riffs = s.client.ext.riffs.riffs.len();
    let count_badge = if total_riffs == 0 || filtered.len() == total_riffs {
        tr_args("riffs.count", &[("count", &total_riffs)])
    } else {
        tr_args("common.of", &[("count", &filtered.len()), ("total", &total_riffs)])
    };

    let inner = col()
        .w_full()
        .max_w(860.0)
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .child(fit_row(s, "riff/head", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("jam.riffLibrary"))
                        .font(theme.title_font(15.5))
                        .color(theme.text()),
                )
                .child(
                    el().px(7.0)
                        .py(2.0)
                        .radius(10.0)
                        .fill(set_alpha(theme.text(), 0.08))
                        .child(
                            text(count_badge.as_str())
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_muted()),
                        ),
                )
                .child(spacer())
                .child(
                    row()
                        .key("riff/new")
                        .role("button")
                        .focusable(true)
                        .h(30.0)
                        .px(12.0)
                        .gap(6.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.tab_bg())
                        .border(1.0, theme.border_medium())
                        .hover_fill(set_alpha(theme.text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .help(tr("jam.recordANewRiff"))
                        .on_press(|s: &mut AppState| {
                            s.client.ext.riffs.capture.editing_riff_id.clear();
                            s.client.ext.riffs.capture.editing_take_id.clear();
                            s.jam_riff_save_title = crate::text_field::TextEdit::new(tr("common.newRiff"));
                            s.riff_save_tags = crate::text_field::TextEdit::new("");
                            s.riff_save_tag_list.clear();
                            s.riff_save_notes = crate::text_field::TextEdit::new("");
                            s.jam_riff_edit_preset_id.clear();
                            s.jam_riff_cap_tab = 0;
                            s.jam_riff_edit_adv_open = false;
                            s.jam_riff_capture_open = true;
                        })
                        .child(icon_el(&s.assets, "ui-dot", 9.0, theme.error()))
                        .child(
                            text(tr("common.newRiff"))
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text()),
                        ),
                )
                .child(
                    skinned_button(
                        "riff/import",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-folder"),
                        Some(tr("common.import2")),
                        None,
                        30.0,
                        11.5,
                        false,
                        |s| {
                            s.proto.send(
                                "browseRiffImportFile",
                                json!({ "tempoBpm": s.client.ext.metronome.bpm, "timeSigNum": 4, "timeSigDen": 4 }),
                            );
                        },
                    )
                    .help(tr("jam.importAWavAiffOr")),
                )
                .child(
                    skinned_button(
                        "riff/refresh",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-refresh"),
                        None,
                        Some(30.0),
                        30.0,
                        12.0,
                        false,
                        |s| {
                            s.proto.get_riff_library();
                        },
                    )
                    .help(tr("common.refresh")),
                )
        }))
        .child({
            let tags_lbl = if sel_tags.is_empty() {
                tr("common.tags").to_string()
            } else {
                format!("{} ({})", tr("common.tags"), sel_tags.len())
            };
            let tags_btn = skinned_button(
                "riff/tags-btn",
                theme,
                &s.assets,
                if s.jam_riff_tags_popover_open || !sel_tags.is_empty() {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some("ui-caret"),
                Some(&tags_lbl),
                None,
                28.0,
                10.5,
                false,
                |s| s.jam_riff_tags_popover_open = !s.jam_riff_tags_popover_open,
            );
            let tb = col().w_full().gap(6.0).child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .flex_wrap()
                    .child(
                        row()
                            .w(0.0)
                            .grow(1.0)
                            .min_w(150.0)
                            .max_w(400.0)
                            .h(28.0)
                            .px(10.0)
                            .gap(6.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.jam_riff_search, theme.ui_font(11.5, 400.0))
                                    .single_line()
                                    .label(tr("jam.searchRiffs"))
                                    .placeholder(tr("jam.searchRiffsTagsNotes"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.jam_riff_search),
                            ),
                    )
                    .child(tags_btn)
                    .child(fbtn(RiffFilter::All, tr("common.all")))
                    .child(fbtn(RiffFilter::Favorites, tr("common.favourites")))
                    .child(fbtn(RiffFilter::Unused, tr("common.unused")))
                    .child(
                        row()
                            .key("riff/use-p")
                            .role("checkbox")
                            .focusable(true)
                            .h(26.0)
                            .px(8.0)
                            .gap(6.0)
                            .center_y()
                            .radius(6.0)
                            .border(1.0, theme.border())
                            .cursor(Cursor::Pointer)
                            .help(tr("jam.playRiffsBackThroughThe"))
                            .on_press(move |s: &mut AppState| {
                                let next = !use_riff_preset;
                                s.client.ext.riffs.use_preset_on_playback = next;
                                s.proto.set_app_setting(
                                    &mut s.client,
                                    app_config::RIFF_LIBRARY_USE_PRESET_ON_PLAYBACK,
                                    json!(next),
                                );
                            })
                            .child(
                                el().size(14.0, 14.0)
                                    .radius(3.0)
                                    .center()
                                    .fill(if use_riff_preset { theme.accent() } else { theme.input() })
                                    .border(
                                        1.5,
                                        if use_riff_preset {
                                            theme.accent()
                                        } else {
                                            set_alpha(theme.text(), 0.55)
                                        },
                                    )
                                    .child(if use_riff_preset {
                                        icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                                    } else {
                                        el()
                                    }),
                            )
                            .child(
                                text(tr("jam.useRiffPreset"))
                                    .font(theme.ui_font(10.5, 500.0))
                                    .color(theme.text_secondary()),
                            ),
                    ),
            );

            riff_tags_popover::append_riff_tags_popover_and_chips(s, theme, &tag_counts, &sel_tags, tb)
        })
        .child(
            text(tr("jam.tipStarFavouriteARiff"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        );
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .items_center()
        .child(inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_riff() -> crate::model_ext::RiffItem {
        crate::model_ext::RiffItem {
            id: "r1".into(),
            take_id: "t1".into(),
            preferred_take_id: String::new(),
            takes: Vec::new(),
            title: "Drop C Chug".into(),
            favorite: true,
            used: false,
            song_title: String::new(),
            notes: "Palm muted".into(),
            categories: vec!["Chorus".into(), "Rock".into()],
            tags: vec!["metal".into(), "drop-c".into()],
            tempo_bpm: 136.0,
            time_sig_num: 4,
            time_sig_den: 4,
            preset_id: String::new(),
            duration_sec: 12.0,
            waveform_peaks: Vec::new(),
        }
    }

    #[test]
    fn riff_filter_matches_multi_select_tags_and_categories() {
        let r = sample_riff();
        assert!(riff_matches_filter(
            &r,
            RiffFilter::All,
            &["CHORUS".into(), "metal".into()],
            ""
        ));
        assert!(!riff_matches_filter(
            &r,
            RiffFilter::All,
            &["Chorus".into(), "jazz".into()],
            ""
        ));
        assert!(riff_matches_filter(&r, RiffFilter::Favorites, &[], "rock"));
        assert!(riff_matches_filter(&r, RiffFilter::Unused, &[], "palm"));
    }
}

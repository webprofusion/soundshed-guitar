use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_preset_chooser_body(
    s: &AppState,
    theme: &Theme,
    narrow: bool,
    folder: &str,
    folder_preset_set: &Option<std::collections::HashSet<String>>,
    filtered: &[&crate::model::PresetSummary],
    folder_tree: El,
    new_folder_bar: El,
) -> El {
    if s.preset_chooser_tab == crate::app_state::PresetChooserTab::MultiRig {
        // Multi-Rig Composite Presets tab
        let mut mr_list = col().w_full().gap(6.0);

        if s.client.ext.mixer.active_preset_ids.len() >= 2 {
            mr_list = mr_list.child(
                col()
                    .w_full()
                    .gap(5.0)
                    .pb(6.0)
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .center_y()
                            .child(
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .h(28.0)
                                    .px(8.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text_input(&s.multi_rig_save_name, theme.ui_font(11.5, 500.0))
                                            .single_line()
                                            .label(tr("app.multiRigMixName"))
                                            .placeholder(tr("app.multiRigMixName"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .on_edit(|s: &mut AppState| &mut s.multi_rig_save_name),
                                    ),
                            )
                            .child(skinned_button(
                                "pc/mr-save",
                                theme,
                                &s.assets,
                                ButtonLook::Primary,
                                Some("ui-save"),
                                Some(tr("app.saveCurrentMix")),
                                None,
                                28.0,
                                10.5,
                                s.multi_rig_save_name.text.trim().is_empty(),
                                |s| {
                                    let name = s.multi_rig_save_name.text.trim().to_string();
                                    let desc = s.multi_rig_save_desc.text.trim().to_string();
                                    let tags: Vec<String> = s
                                        .multi_rig_save_tags
                                        .text
                                        .split(',')
                                        .map(|x| x.trim().to_string())
                                        .filter(|x| !x.is_empty())
                                        .collect();

                                    if !name.is_empty() {
                                        s.proto.save_composite_preset_with_tags(&name, &desc, &tags);
                                        s.client.set_toast(tr_args("app.savedMultiRigMix", &[("name", &name)]));
                                    }
                                },
                            )),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .child(
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .h(26.0)
                                    .px(8.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text_input(&s.multi_rig_save_desc, theme.ui_font(10.5, 400.0))
                                            .single_line()
                                            .label(tr("app.multiRigDescription"))
                                            .placeholder(tr("app.descriptionOptional"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.multi_rig_save_desc),
                                    ),
                            )
                            .child(
                                row()
                                    .w(180.0)
                                    .h(26.0)
                                    .px(8.0)
                                    .center_y()
                                    .radius(6.0)
                                    .fill(theme.input())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text_input(&s.multi_rig_save_tags, theme.ui_font(10.5, 400.0))
                                            .single_line()
                                            .label(tr("app.multiRigTags"))
                                            .placeholder(tr("app.tagsCommaSep"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.multi_rig_save_tags),
                                    ),
                            ),
                    ),
            );
        }

        let mr_q = s.preset_search.text.trim().to_ascii_lowercase();

        for cp in s.client.ext.mixer.composite_presets.iter().filter(|cp| {
            mr_q.is_empty()
                || cp.name.to_ascii_lowercase().contains(&mr_q)
                || cp.description.to_ascii_lowercase().contains(&mr_q)
                || cp.tags.iter().any(|t| t.to_ascii_lowercase().contains(&mr_q))
        }) {
            let cid = &cp.id;
            let cid1 = cid.clone();
            let cid2 = cid.clone();
            let cname_del = cp.name.clone();
            let is_active_mr = s.client.ext.mixer.active_composite_preset_id == *cid;
            let slot_names: Vec<String> = if !cp.slot_names.is_empty() {
                cp.slot_names.clone()
            } else {
                cp.slot_preset_ids
                    .iter()
                    .map(|pid| {
                        s.client
                            .find_preset_summary(pid)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| pid.clone())
                    })
                    .collect()
            };
            let slot_count = cp.slot_preset_ids.len().max(slot_names.len());
            let mut card = col()
                .key(format!("pc/mr/{cid}"))
                .role("button")
                .focusable(true)
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(5.0)
                .radius(8.0)
                .fill(if is_active_mr {
                    theme.accent_tint()
                } else {
                    theme.modal_bg_raised()
                })
                .border(
                    if is_active_mr { 1.5 } else { 1.0 },
                    if is_active_mr {
                        theme.accent()
                    } else {
                        theme.modal_border()
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.07))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.request_preset_action(PendingPresetAction::LoadComposite(cid1.clone()));
                })
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(cp.name.as_str())
                                .font(theme.ui_font(12.5, 700.0))
                                .color(theme.modal_text())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .children((slot_count > 0).then(|| {
                            text(tr_args("mixer.presets", &[("count", &slot_count)]))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.modal_text_muted())
                        }))
                        .child(skinned_button(
                            &format!("pc/mr-del/{cid}"),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-trash"),
                            None,
                            Some(22.0),
                            22.0,
                            11.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("effects.deleteMultiRigMix"),
                                    tr_args("app.permanentlyDeleteMultiRigMix", &[("cnameDel", &cname_del)]),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteMultiRigPreset(cid2.clone()),
                                );
                            },
                        )),
                );

            if !slot_names.is_empty() {
                let mut slots_row = row().w_full().gap(4.0).flex_wrap();

                for sn in &slot_names {
                    slots_row = slots_row.child(
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.modal_text(), 0.08))
                            .child(
                                text(sn.as_str())
                                    .font(theme.ui_font(9.5, 500.0))
                                    .color(theme.modal_text_secondary()),
                            ),
                    );
                }

                card = card.child(slots_row);
            }

            if !cp.description.is_empty() {
                card = card.child(
                    text(cp.description.as_str())
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_muted())
                        .truncate(),
                );
            }

            if !cp.tags.is_empty() {
                let mut tags_row = row().w_full().gap(4.0).flex_wrap();

                for t in &cp.tags {
                    tags_row = tags_row.child(
                        el().px(6.0)
                            .py(1.5)
                            .radius(10.0)
                            .fill(set_alpha(theme.accent(), 0.12))
                            .child(text(t.as_str()).font(theme.ui_font(9.0, 600.0)).color(theme.accent())),
                    );
                }

                card = card.child(tags_row);
            }

            mr_list = mr_list.child(card);
        }

        if s.client.ext.mixer.composite_presets.is_empty() {
            mr_list = mr_list.child(
                el().w_full().py(32.0).center().child(
                    text(tr("app.noSavedMultiRigMixes"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }

        col()
            .key("pc/scroll-mr")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(mr_list)
    } else {
        const PC_PAGE_SIZE: usize = 40;
        let total_pages = filtered.len().div_ceil(PC_PAGE_SIZE);
        let page = if total_pages == 0 {
            0
        } else {
            s.preset_chooser_page.min(total_pages - 1)
        };
        let start_i = page * PC_PAGE_SIZE;

        let mut list = col().w_full().gap(8.0).pr(6.0);

        for p in filtered.iter().skip(start_i).take(PC_PAGE_SIZE) {
            let active = p.id == s.client.active_preset_id;
            let loading = !active && p.id == s.client.loading_preset_id;
            let fav = s.client.favorite_preset_ids.contains(&p.id);
            let rating = s.client.ext.preset_ratings.get(&p.id).copied().unwrap_or(0);
            let pid_load = p.id.clone();
            let pid_fav = p.id.clone();
            let pid_mix = p.id.clone();
            let pid_det = p.id.clone();

            let mut stars = row().center_y().gap(1.0);

            for st in 1..=5 {
                let pid_r = p.id.clone();
                let filled = st <= rating;
                stars = stars.child(
                    el().key(format!("pc/st/{}/{st}", p.id))
                        .size(13.0, 16.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            let new_r = if rating == st { 0 } else { st };
                            s.proto.set_preset_rating(&mut s.client, &pid_r, new_r);
                        })
                        .child(
                            text(if filled { "★" } else { "☆" })
                                .font(theme.ui_font(10.5, 600.0))
                                .color(if filled {
                                    theme.warning()
                                } else {
                                    set_alpha(theme.modal_text_muted(), 0.45)
                                }),
                        ),
                );
            }

            let path = crate::ui::tones::folder_path_for(&s.client.ext.preset_folders, &p.id).unwrap_or_default();
            let in_mixer = s.client.ext.mixer.active_preset_ids.iter().any(|x| x == &p.id);
            let mut row_el = col()
                .key(format!("pc/row/{}", p.id))
                .role("button")
                .focusable(true)
                .w_full()
                .px(12.0)
                .py(9.0)
                .gap(5.0)
                .radius(8.0)
                .fill(if active || loading {
                    theme.accent_tint()
                } else {
                    theme.modal_bg_raised()
                })
                .border(
                    if active || loading { 1.5 } else { 1.0 },
                    if active || loading {
                        theme.accent()
                    } else {
                        theme.modal_border()
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.07))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.request_preset_action(PendingPresetAction::LoadPreset(pid_load.clone()));
                })
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(p.name.as_str())
                                .font(theme.ui_font(12.5, 700.0))
                                .color(theme.modal_text())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .children(loading.then(|| {
                            text(tr("common.loading"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.accent())
                        }))
                        .child(
                            el().size(18.0, 18.0)
                                .center()
                                .cursor(Cursor::Pointer)
                                .help(if fav {
                                    tr("common.removeFromFavourites")
                                } else {
                                    tr("common.addToFavourites")
                                })
                                .on_press(move |s: &mut AppState| {
                                    s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav);
                                })
                                .child(icon_el(
                                    &s.assets,
                                    if fav { "ui-heart-filled" } else { "ui-heart" },
                                    11.5,
                                    if fav {
                                        theme.preset_favorite()
                                    } else {
                                        theme.modal_text_muted()
                                    },
                                )),
                        )
                        .child(skinned_button(
                            &format!("pc/det/{}", p.id),
                            theme,
                            &s.assets,
                            ButtonLook::Plain,
                            None,
                            Some(tr("common.details")),
                            None,
                            22.0,
                            10.5,
                            false,
                            move |s| {
                                s.preset_chooser_open = false;
                                s.open_preset_details(&pid_det);
                            },
                        ))
                        .child(if s.client.ext.feature_enabled("multiRig") {
                            skinned_button(
                                &format!("pc/mix/{}", p.id),
                                theme,
                                &s.assets,
                                if in_mixer {
                                    ButtonLook::Active
                                } else {
                                    ButtonLook::Edged
                                },
                                if in_mixer { Some("ui-check") } else { None },
                                Some(if in_mixer {
                                    tr("app.inMixer2")
                                } else {
                                    tr("common.mixer")
                                }),
                                None,
                                22.0,
                                10.0,
                                false,
                                move |s| {
                                    if in_mixer {
                                        s.proto.remove_active_preset_from_mixer(&pid_mix);
                                        return;
                                    }

                                    s.proto.add_active_preset_to_mixer(&pid_mix);
                                },
                            )
                        } else {
                            el()
                        }),
                );

            if !p.description.is_empty() {
                row_el = row_el.child(
                    text(p.description.as_str())
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_muted())
                        .truncate(),
                );
            }

            let mut meta_row = row().w_full().gap(6.0).center_y().child(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.modal_text(), 0.09))
                    .child(
                        text(if p.source == "factory" {
                            tr("common.factory")
                        } else {
                            tr("common.user")
                        })
                        .font(theme.ui_font(9.0, 600.0))
                        .color(theme.modal_text_secondary()),
                    ),
            );

            for tag in p.tags.iter().take(4) {
                meta_row = meta_row.child(
                    el().px(5.0)
                        .py(1.5)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.12))
                        .child(text(tag.as_str()).font(theme.ui_font(8.5, 600.0)).color(theme.accent())),
                );
            }

            meta_row = meta_row
                .child(
                    text(path)
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.modal_text_muted())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    text(if rating == 0 {
                        tr("common.notRated").to_string()
                    } else {
                        format!("{rating}/5")
                    })
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.modal_text_muted()),
                )
                .child(stars);

            row_el = row_el.child(meta_row);
            list = list.child(row_el);
        }

        if total_pages > 1 {
            list = list.child(
                row()
                    .w_full()
                    .pt(6.0)
                    .justify_center()
                    .center_y()
                    .gap(8.0)
                    .child(skinned_button(
                        "pc/prev-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-prev"),
                        Some(tr("common.prev")),
                        None,
                        22.0,
                        10.0,
                        page == 0,
                        |s| {
                            s.preset_chooser_page = s.preset_chooser_page.saturating_sub(1);
                        },
                    ))
                    .child(
                        text(tr_args(
                            "common.page3",
                            &[("page", &(page + 1)), ("total", &total_pages)],
                        ))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.modal_text_secondary()),
                    )
                    .child(skinned_button(
                        "pc/next-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-next"),
                        Some(tr("common.next")),
                        None,
                        22.0,
                        10.0,
                        page + 1 >= total_pages,
                        |s| {
                            s.preset_chooser_page += 1;
                        },
                    )),
            );
        }

        if filtered.is_empty() {
            list = list.child(
                el().w_full().py(24.0).center().child(
                    text(tr("app.noMatchingPresets"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }

        let export_folder_ids: Vec<String> = if let Some(set) = folder_preset_set {
            s.client
                .preset_list
                .iter()
                .filter(|p| set.contains(p.id.as_str()))
                .map(|p| p.id.clone())
                .collect()
        } else {
            Vec::new()
        };
        let export_folder_name = if !folder.is_empty() && !folder.starts_with("__") {
            crate::ui::tones::find_folder_recursive(&s.client.ext.preset_folders, folder)
                .map(|f| f.name.clone())
                .unwrap_or_else(|| tr("common.folder").to_string())
        } else {
            String::new()
        };
        let all_user_ids: Vec<String> = s
            .client
            .preset_list
            .iter()
            .filter(|p| p.source != "factory")
            .map(|p| p.id.clone())
            .collect();
        let mut export_row = row().w_full().gap(5.0).center_y().flex_wrap();

        if !export_folder_name.is_empty() && !export_folder_ids.is_empty() {
            let ids = export_folder_ids.clone();
            let nm = export_folder_name.clone();
            export_row = export_row.child(skinned_button(
                "pc/exp-fld",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-share"),
                Some(tr("app.exportFolder")),
                None,
                22.0,
                9.5,
                false,
                move |s| s.proto.export_preset_archive(&ids, &nm),
            ));
        }

        export_row = export_row.child(skinned_button(
            "pc/exp-all",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-share"),
            Some(tr("app.exportAll")),
            None,
            22.0,
            9.5,
            all_user_ids.is_empty(),
            move |s| s.proto.export_preset_archive(&all_user_ids, tr("app.allUserPresets")),
        ));

        let scroller = |k: &'static str, inner: El| {
            col()
                .key(k)
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(inner)
        };
        let folders = col()
            .min_h(0.0)
            .gap(6.0)
            .child(scroller("pc/scroll-folders", folder_tree))
            .child(export_row);
        let presets = col()
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .gap(8.0)
            .child(new_folder_bar)
            .child(scroller("pc/scroll-presets", list));

        // A phone held upright has the folders over the list, a few of them in view.
        if narrow {
            let folders_h = (s.viewport[1] * 0.28).min(180.0);
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(folders.w_full().h(folders_h))
                .child(presets.w_full())
        } else {
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(10.0)
                .child(folders.w(172.0).h_full())
                .child(presets.h_full())
        }
    }
}

use super::*;

pub(crate) fn find_folder_recursive<'a>(
    folders: &'a [crate::model_ext::PresetFolder],
    id: &str,
) -> Option<&'a crate::model_ext::PresetFolder> {
    for f in folders {
        if f.id == id {
            return Some(f);
        }

        if let Some(found) = find_folder_recursive(&f.children, id) {
            return Some(found);
        }
    }

    None
}

pub(super) fn collect_folder_preset_ids<'a>(
    f: &'a crate::model_ext::PresetFolder,
    out: &mut std::collections::HashSet<&'a str>,
) {
    for pid in &f.preset_ids {
        out.insert(pid.as_str());
    }

    for ch in &f.children {
        collect_folder_preset_ids(ch, out);
    }
}

/// "Pack > Sub-folder" for the deepest folder holding `pid` (the WebView card subtitle).
pub fn folder_path_for(folders: &[crate::model_ext::PresetFolder], pid: &str) -> Option<String> {
    for f in folders {
        if let Some(child) = folder_path_for(&f.children, pid) {
            return Some(format!("{} > {child}", f.name));
        }

        if f.preset_ids.iter().any(|p| p == pid) {
            return Some(f.name.clone());
        }
    }

    None
}

/// One preset of the "Your Presets" grid.
pub(super) fn preset_card(s: &AppState, theme: &Theme, p: &crate::model::PresetSummary) -> El {
    let active = p.id == s.client.active_preset_id;
    let fav = s.client.favorite_preset_ids.contains(&p.id);
    let rating = s.client.ext.preset_ratings.get(&p.id).copied().unwrap_or(0);
    let pid_load = p.id.clone();
    let pid_fav = p.id.clone();
    let pid_det = p.id.clone();

    let mut stars = row().gap(2.0);

    for st in 1..=5 {
        let pid_r = p.id.clone();
        stars = stars.child(
            text("★")
                .font(theme.ui_font(13.0, 600.0))
                .color(if st <= rating {
                    theme.warning()
                } else {
                    set_alpha(theme.text_muted(), 0.55)
                })
                .size(15.0, 18.0)
                .align(Align::Center)
                .align_y(Align::Center)
                .cursor(Cursor::Pointer)
                .help(tr_args("tones.rateStars", &[("count", &st)]))
                .on_press(move |s: &mut AppState| {
                    s.proto
                        .set_preset_rating(&mut s.client, &pid_r, if rating == st { 0 } else { st });
                }),
        );
    }

    let pid_card = p.id.clone();
    let described = p.description.trim();
    let folder_subtitle = folder_path_for(&s.client.ext.preset_folders, &p.id);
    let mut tag_pills = row().gap(4.0).flex_wrap();

    for tg in &p.tags {
        if !tg.trim().is_empty() {
            tag_pills = tag_pills.child(
                text(tg.trim())
                    .font(theme.ui_font(9.0, 500.0))
                    .color(theme.text_secondary())
                    .px(6.0)
                    .py(1.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.07)),
            );
        }
    }

    let body = col()
        .w_full()
        .grow(1.0)
        .px(12.0)
        .pt(10.0)
        .pb(8.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text(p.name.as_str())
                        .font(theme.title_font(13.5))
                        .color(theme.text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    el().size(22.0, 22.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .help(if fav {
                            tr("common.removeFromFavourites")
                        } else {
                            tr("common.addToFavourites")
                        })
                        .on_press(move |s: &mut AppState| s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav))
                        .child(icon_el(
                            &s.assets,
                            if fav { "ui-heart-filled" } else { "ui-heart" },
                            13.0,
                            if fav {
                                theme.preset_favorite()
                            } else {
                                theme.text_secondary()
                            },
                        )),
                ),
        )
        .children((!described.is_empty()).then(|| {
            text(described.replace('\n', " "))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_secondary())
                .truncate()
        }))
        .children(folder_subtitle.map(|sub| {
            text(sub)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .truncate()
                .mt(if described.is_empty() { 2.0 } else { 0.0 })
        }))
        .child(if !p.tags.is_empty() { tag_pills } else { el() })
        .child(spacer());

    let footer = col().w_full().child(el().w_full().h(1.0).fill(theme.border())).child(
        row()
            .w_full()
            .px(12.0)
            .py(6.0)
            .fill(set_alpha(theme.text(), 0.025))
            .child(fit_row(s, &format!("tl/card-foot/{}", p.id), || {
                row()
                    .center_y()
                    .gap(8.0)
                    .child(stars)
                    .child(spacer())
                    .child(skinned_button(
                        &format!("tl/det/{}", p.id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        narrow_icon("ui-list"),
                        Some(tr("common.details")),
                        None,
                        26.0,
                        10.5,
                        false,
                        move |s| {
                            s.open_preset_details(&pid_det);
                        },
                    ))
                    .child(skinned_button(
                        &format!("tl/load/{}", p.id),
                        theme,
                        &s.assets,
                        if active { ButtonLook::Edged } else { ButtonLook::Primary },
                        narrow_icon(if active { "ui-check" } else { "ui-next" }),
                        Some(if active { tr("common.loaded") } else { tr("common.load") }),
                        (!icons_only()).then_some(68.0),
                        26.0,
                        10.5,
                        false,
                        move |s| {
                            s.request_preset_action(PendingPresetAction::LoadPreset(pid_load.clone()));
                        },
                    ))
            })),
    );

    let card_r = theme.corner(8.0);
    col()
        .key(format!("tl/card/{}", p.id))
        .grow(1.0)
        .min_w(0.0)
        .min_h(124.0)
        .radius(card_r)
        .clip_rounded(card_r)
        .fill(theme.card())
        .border(
            if active { 1.5 } else { 1.0 },
            if active { theme.accent() } else { theme.border() },
        )
        .hover_border(if active {
            theme.accent()
        } else {
            set_alpha(theme.accent(), 0.55)
        })
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.request_preset_action(PendingPresetAction::LoadPreset(pid_card.clone()));
        })
        // Drag the card onto a pad of the setlist builder beside it.
        .drag_payload(crate::app_state::PresetDrag {
            preset_id: p.id.clone(),
            name: p.name.clone(),
        })
        .drag_preview_label(p.name.clone())
        .on_payload_drag_start({
            let d = crate::app_state::PresetDrag {
                preset_id: p.id.clone(),
                name: p.name.clone(),
            };
            move |s: &mut AppState, _p, _tx| s.dragging_preset = Some(d.clone())
        })
        .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
            s.dragging_preset = None;
        })
        .help(if p.description.is_empty() {
            p.name.clone()
        } else {
            p.description.clone()
        })
        .child(body)
        .child(footer)
}

pub(super) fn build_local_folder_rail(
    s: &AppState,
    theme: &Theme,
    folder: &str,
    count_in_folder: &dyn Fn(&str) -> usize,
) -> (bool, El) {
    let make_fld = |id: String, name: String, count: usize, depth: usize, deletable: bool| {
        let active = folder == id;
        let renaming = s.tones_local_renaming_folder.as_deref() == Some(id.as_str());

        if renaming {
            let id_save = id.clone();
            return row()
                .key(format!("tl/fld-ren/{id}"))
                .w_full()
                .h(28.0)
                .pl(10.0 + (depth as f32) * 12.0)
                .pr(4.0)
                .gap(4.0)
                .center_y()
                .child(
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
                            text_input(&s.tones_local_rename_edit, theme.ui_font(11.0, 500.0))
                                .single_line()
                                .label(tr("common.renameFolder"))
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.tones_local_rename_edit)
                                .on_submit(move |s: &mut AppState, _tx| {
                                    let nn = s.tones_local_rename_edit.text.trim().to_string();

                                    if !nn.is_empty() {
                                        s.proto
                                            .send("renamePresetFolder", json!({ "folderId": id_save, "name": nn }));
                                    }

                                    s.tones_local_renaming_folder = None;
                                })
                                .on_key(|s: &mut AppState, ev, _tx| {
                                    if ev.key == Key::Escape {
                                        s.tones_local_renaming_folder = None;
                                        true
                                    } else {
                                        false
                                    }
                                }),
                        ),
                );
        }

        let id_c = id.clone();
        let id_del = id.clone();
        let id_ren = id.clone();
        let name_ren = name.clone();
        let name_del = name.clone();
        let mut r = row()
            .key(format!("tl/fld/{id}"))
            .w_full()
            .h(34.0)
            .pl(12.0 + (depth as f32) * 14.0)
            .pr(10.0)
            .gap(4.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.7)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.06))
            .hover_group()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_local_folder = id_c.clone();
                s.tones_presets_page = 0;
            })
            .child(
                text(name)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                text(format!("{count}"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted()),
            );

        // Accept preset card drops onto any real folder or All Presets (moves preset into folder)
        if id != "__recents__" && id != "__favorites__" {
            let target_fid = if id.is_empty() {
                "__all__".to_string()
            } else {
                id.clone()
            };
            let target_lbl = if id.is_empty() {
                tr("common.allPresets").to_string()
            } else {
                name_ren.clone()
            };
            r = r
                .accepts_payload(|_s: &AppState, payload| payload.is::<crate::app_state::PresetDrag>())
                .on_payload_drop_as::<AppState, crate::app_state::PresetDrag>(move |s, drag, _pt, _tx| {
                    s.dragging_preset = None;
                    s.proto.move_preset_to_folder(&drag.preset_id, &target_fid);
                    s.client.set_toast(tr_args(
                        "tones.movedTo",
                        &[("name", &drag.name), ("targetLbl", &target_lbl)],
                    ));
                });
        }

        if deletable && depth > 0 {
            let id_up = id.clone();
            r = r.child(
                skinned_button(
                    &format!("tl/fup/{id}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-chevron-left"),
                    None,
                    Some(18.0),
                    18.0,
                    8.5,
                    false,
                    move |s| {
                        s.proto.move_preset_folder(&id_up, "");
                        s.client.set_toast(tr("tones.movedSubfolderToRoot"));
                    },
                )
                .help(tr("tones.moveFolderToRoot"))
                .group_opacity(0.0, 1.0),
            );
        }

        if deletable {
            let id_hover = id.clone();
            r = r.on_hover_change(move |s: &mut AppState, inside, _tx| {
                if inside {
                    s.tones_local_hover_folder = Some(id_hover.clone());
                } else if s.tones_local_hover_folder.as_ref() == Some(&id_hover) {
                    s.tones_local_hover_folder = None;
                }
            });
        }

        // Only one row can show its tools, so the others don't build them.
        if deletable && (active || s.tones_local_hover_folder.as_ref() == Some(&id)) {
            r = r
                .child(
                    skinned_button(
                        &format!("tl/fren/{id}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-pencil"),
                        None,
                        Some(18.0),
                        18.0,
                        8.5,
                        false,
                        move |s| {
                            s.tones_local_renaming_folder = Some(id_ren.clone());
                            s.tones_local_rename_edit = crate::text_field::TextEdit::new(&name_ren);
                        },
                    )
                    .help(tr("common.renameFolder"))
                    .group_opacity(0.0, 1.0),
                )
                .child(
                    skinned_button(
                        &format!("tl/fdel/{id}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(18.0),
                        18.0,
                        8.5,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("common.deleteFolder2"),
                                tr_args("tones.deleteFolderPresetsInsideWill", &[("nameDel", &name_del)]),
                                tr("common.delete"),
                                ConfirmAction::DeleteFolder(id_del.clone()),
                            );
                        },
                    )
                    .help(tr("common.deleteFolder"))
                    .group_opacity(0.0, 1.0),
                );
        }

        r
    };

    let mut folder_rows: Vec<El> = Vec::new();
    fn push_folders<F, C>(
        folders: &[crate::model_ext::PresetFolder],
        depth: usize,
        make: &F,
        count_fn: &C,
        out: &mut Vec<El>,
    ) where
        F: Fn(String, String, usize, usize, bool) -> El,
        C: Fn(&str) -> usize,
    {
        let mut sorted: Vec<&crate::model_ext::PresetFolder> = folders.iter().collect();
        sorted.sort_by(|a, b| compare_names(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)));

        for f in sorted {
            let is_factory_folder = f.id.starts_with("factory-archive::")
                || f.id.starts_with("factory-archive-folder::")
                || f.id.starts_with("factory::");
            out.push(make(
                f.id.clone(),
                f.name.clone(),
                count_fn(&f.id),
                depth,
                !is_factory_folder,
            ));

            if !f.children.is_empty() {
                push_folders(&f.children, depth + 1, make, count_fn, out);
            }
        }
    }
    push_folders(
        &s.client.ext.preset_folders,
        0,
        &make_fld,
        &count_in_folder,
        &mut folder_rows,
    );

    let narrow = s.is_narrow();
    let mut folder_rail = if narrow {
        col().w_full().h(150.0).px(10.0)
    } else {
        col().w(220.0).h_full().px(24.0).pr(12.0)
    };
    folder_rail = folder_rail
        .py(10.0)
        .gap(5.0)
        .scroll(ScrollSpec::default())
        .child(make_fld(
            "__recents__".into(),
            tr("common.recents").into(),
            count_in_folder("__recents__"),
            0,
            false,
        ))
        .child(make_fld(
            "__favorites__".into(),
            tr("common.favourites").into(),
            count_in_folder("__favorites__"),
            0,
            false,
        ))
        .child(make_fld(
            "".into(),
            tr("common.allPresets").into(),
            count_in_folder(""),
            0,
            false,
        ));

    for fr in folder_rows {
        folder_rail = folder_rail.child(fr);
    }

    folder_rail = folder_rail
        .child(el().w_full().h(1.0).my(6.0).fill(theme.border()))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(24.0)
                        .px(6.0)
                        .center_y()
                        .radius(5.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.tones_local_new_folder, theme.ui_font(10.5, 400.0))
                                .single_line()
                                .label(tr("common.newFolderName"))
                                .placeholder(tr("common.newFolder"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.tones_local_new_folder)
                                .on_submit(|s: &mut AppState, _tx| {
                                    let name = s.tones_local_new_folder.text.trim().to_string();

                                    if !name.is_empty() {
                                        let parent = if s.tones_local_folder.is_empty()
                                            || s.tones_local_folder.starts_with("__")
                                        {
                                            ""
                                        } else {
                                            s.tones_local_folder.as_str()
                                        };
                                        s.proto.create_preset_folder(&name, parent);
                                        s.tones_local_new_folder = crate::text_field::TextEdit::new("");
                                    }
                                }),
                        ),
                )
                .child(skinned_button(
                    "tl/new-fld",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-plus"),
                    None,
                    Some(24.0),
                    24.0,
                    10.0,
                    s.tones_local_new_folder.text.trim().is_empty(),
                    |s| {
                        let name = s.tones_local_new_folder.text.trim().to_string();

                        if !name.is_empty() {
                            let parent = if s.tones_local_folder.is_empty() || s.tones_local_folder.starts_with("__") {
                                ""
                            } else {
                                s.tones_local_folder.as_str()
                            };
                            s.proto.create_preset_folder(&name, parent);
                            s.tones_local_new_folder = crate::text_field::TextEdit::new("");
                        }
                    },
                )),
        );

    (narrow, folder_rail)
}

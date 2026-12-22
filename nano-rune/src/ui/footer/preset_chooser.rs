use super::*;

/// WebView Preset Library Popover (`preset-library-popover.html`):
/// Presets / Multi-Rig tabs, left Folder Tree (`Recents`, `Favourites`, `All Presets`, nested folders),
/// Search + All/User/Factory, 5-star ratings, `+ Mixer`, Details modal trigger.
/// The chooser's Presets / Multi-Rig switch: full-round pills, the open one filled with the accent.
pub(super) fn pc_pill(
    key: &str,
    theme: &Theme,
    label: &'static str,
    active: bool,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key.to_string())
        .role("tab")
        .focusable(true)
        .h(28.0)
        .px(14.0)
        .center()
        .radius(14.0)
        .fill(if active {
            theme.accent()
        } else {
            set_alpha(theme.modal_text(), 0.08)
        })
        .cursor(Cursor::Pointer)
        .on_press(on_press)
        .child(text(label).font(theme.ui_font(11.5, 700.0)).color(if active {
            theme.on_accent()
        } else {
            theme.modal_text()
        }))
}

pub fn build_preset_chooser_overlay(s: &AppState, theme: &Theme) -> El {
    let query = s.preset_search.text.to_lowercase();
    let folder = s.preset_chooser_folder.as_str();

    let folder_preset_set: Option<std::collections::HashSet<String>> = if folder == "__recents__" {
        Some(s.client.ext.preset_recents.iter().cloned().collect())
    } else if folder == "__favorites__" {
        Some(s.client.favorite_preset_ids.iter().cloned().collect())
    } else if !folder.is_empty() {
        crate::ui::tones::find_folder_recursive(&s.client.ext.preset_folders, folder).map(|f| {
            let mut set = std::collections::HashSet::new();
            f.collect_all_preset_ids(&mut set);
            set
        })
    } else {
        None
    };

    // The source filter is the shared presets.sourceFilter setting (WebView, Your Presets, Nano Q);
    // Favourites is this chooser's own. Factory presets are hidden when the packs feature is off.
    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let effective = s.effective_preset_filter(s.preset_filter);
    let mut filtered: Vec<_> = s
        .client
        .preset_list
        .iter()
        .filter(|p| {
            s.client.preset_passes_source(p)
                || effective == PresetFilter::Favorites && (factory_on || p.source != "factory")
        })
        .filter(|p| {
            if let Some(set) = &folder_preset_set
                && !set.contains(p.id.as_str())
            {
                return false;
            }

            match effective {
                PresetFilter::All => true,
                PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
                PresetFilter::Factory => p.source == "factory",
                PresetFilter::User => p.source != "factory",
            }
        })
        .filter(|p| {
            s.preset_chooser_tags.is_empty()
                || s.preset_chooser_tags
                    .iter()
                    .all(|sel| p.tags.iter().any(|t| t.eq_ignore_ascii_case(sel)))
        })
        .filter(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
                || p.description.to_lowercase().contains(&query)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .collect();

    // Preserve MRU order in Recents; sort A–Z by name everywhere else (matches presets/filter.ts).
    if s.preset_chooser_folder == "__recents__" {
        filtered.sort_by_key(|p| {
            s.client
                .ext
                .preset_recents
                .iter()
                .position(|r| r == &p.id)
                .unwrap_or(usize::MAX)
        });
    } else {
        filtered.sort_by(|a, b| compare_names(&a.name, &b.name));
    }

    let chip = |label: &'static str, f: PresetFilter| {
        let active = effective == f;
        skinned_button(
            &format!("pc/f/{label}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                s.preset_filter = s.choose_preset_filter(f);
                s.preset_chooser_page = 0;
            },
        )
    };

    // Left folder tree sidebar (recursive with nested subfolders & total counts)
    let narrow = s.is_narrow();
    let mut folder_tree = col().gap(3.0);
    folder_tree = if narrow {
        folder_tree.w_full()
    } else {
        folder_tree.w(176.0)
    };
    let make_folder_row = |id: String, name: String, count: usize, depth: usize| {
        let active = s.preset_chooser_folder == id;
        let id_click = id.clone();
        row()
            .key(format!("pc/fld/{id}"))
            .hover_group()
            .w_full()
            .h(25.0)
            .pl(8.0 + (depth as f32) * 12.0)
            .pr(8.0)
            .gap(6.0)
            .center_y()
            .radius(5.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.preset_chooser_folder = id_click.clone();
                s.preset_chooser_page = 0;
            })
            .child(
                text(name)
                    .font(theme.ui_font(11.0, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.modal_text() })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                text(format!("{count}"))
                    .font(theme.ui_font(9.5, 600.0))
                    .color(theme.modal_text_muted()),
            )
    };

    // Filtered folder counts respecting active source filter (WebView presets/filter.ts parity)
    let visible_ids: std::collections::HashSet<&str> = s
        .client
        .preset_list
        .iter()
        .filter(|p| s.client.preset_passes_source(p))
        .filter(|p| match effective {
            PresetFilter::All => true,
            PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
            PresetFilter::Factory => p.source == "factory",
            PresetFilter::User => p.source != "factory",
        })
        .map(|p| p.id.as_str())
        .collect();
    let recents_cnt = s
        .client
        .ext
        .preset_recents
        .iter()
        .filter(|id| visible_ids.contains(id.as_str()))
        .count();
    let favs_cnt = s
        .client
        .favorite_preset_ids
        .iter()
        .filter(|id| visible_ids.contains(id.as_str()))
        .count();

    folder_tree = folder_tree
        .child(make_folder_row(
            "__recents__".into(),
            tr("common.recents").into(),
            recents_cnt,
            0,
        ))
        .child(make_folder_row(
            "__favorites__".into(),
            tr("common.favourites").into(),
            favs_cnt,
            0,
        ))
        .child(make_folder_row(
            "".into(),
            tr("common.allPresets").into(),
            visible_ids.len(),
            0,
        ));

    fn append_folder_tree_rows(
        folders: &[crate::model_ext::PresetFolder],
        visible_ids: &std::collections::HashSet<&str>,
        factory_ids: &std::collections::HashSet<&str>,
        depth: usize,
        out: &mut Vec<(String, String, usize, usize, bool)>,
    ) {
        let mut sorted: Vec<&crate::model_ext::PresetFolder> = folders.iter().collect();
        sorted.sort_by(|a, b| compare_names(&a.name, &b.name));

        for f in sorted {
            let mut ids = std::collections::HashSet::new();
            f.collect_all_preset_ids(&mut ids);
            let cnt = ids.iter().filter(|id| visible_ids.contains(id.as_str())).count();
            let all_factory = !ids.is_empty() && ids.iter().all(|id| factory_ids.contains(id.as_str()));
            let is_factory_fld = f.id.starts_with("factory") || f.id.starts_with("__") || all_factory;
            out.push((f.id.clone(), f.name.clone(), cnt, depth, is_factory_fld));
            append_folder_tree_rows(&f.children, visible_ids, factory_ids, depth + 1, out);
        }
    }

    if !s.client.ext.preset_folders.is_empty() {
        folder_tree = folder_tree.child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()));
        let factory_ids: std::collections::HashSet<&str> = s
            .client
            .preset_list
            .iter()
            .filter(|p| p.source == "factory")
            .map(|p| p.id.as_str())
            .collect();
        let mut flat = Vec::new();
        append_folder_tree_rows(&s.client.ext.preset_folders, &visible_ids, &factory_ids, 0, &mut flat);

        for (fid, fname, fcount, fdepth, is_factory_fld) in flat {
            let is_user_fld = !is_factory_fld;
            let mut r = make_folder_row(fid.clone(), fname.clone(), fcount, fdepth);

            if is_user_fld {
                let fid_ren = fid.clone();
                let fname_ren = fname.clone();
                let fid_del = fid.clone();
                let fname_del = fname.clone();
                r = r
                    .child(
                        el().key(format!("pc/fld-ren/{fid}"))
                            .size(18.0, 18.0)
                            .center()
                            .radius(4.0)
                            .hover_fill(set_alpha(theme.modal_text(), 0.12))
                            .group_opacity(0.0, 1.0)
                            .cursor(Cursor::Pointer)
                            .help(tr("common.renameFolder"))
                            .on_press(move |s: &mut AppState| {
                                s.ask_prompt(
                                    tr("common.renameFolder"),
                                    tr_args("app.enterANewNameFor", &[("fnameRen", &fname_ren)]),
                                    tr("app.folderName"),
                                    &fname_ren,
                                    tr("common.rename"),
                                    crate::app_state::ConfirmAction::RenamePresetFolder(fid_ren.clone()),
                                );
                            })
                            .child(icon_el(&s.assets, "ui-pencil", 9.0, theme.modal_text_muted())),
                    )
                    .child(
                        el().key(format!("pc/fld-del/{fid}"))
                            .size(18.0, 18.0)
                            .center()
                            .radius(4.0)
                            .hover_fill(set_alpha(theme.error(), 0.18))
                            .group_opacity(0.0, 1.0)
                            .cursor(Cursor::Pointer)
                            .help(tr("common.deleteFolder"))
                            .on_press(move |s: &mut AppState| {
                                s.ask_confirm(
                                    tr("common.deleteFolder2"),
                                    tr_args("app.deleteFolderPresetsInsideWill", &[("fnameDel", &fname_del)]),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteFolder(fid_del.clone()),
                                );
                            })
                            .child(icon_el(&s.assets, "ui-trash", 9.0, theme.modal_text_muted())),
                    );
            }

            folder_tree = folder_tree.child(r);
        }
    }

    // New folder mini row
    let new_folder_bar = row()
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
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.preset_new_folder_name, theme.ui_font(10.5, 400.0))
                        .single_line()
                        .label(tr("common.newFolderName"))
                        .placeholder(tr("common.newFolder"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.preset_new_folder_name)
                        .on_submit(|s: &mut AppState, _tx| {
                            let name = s.preset_new_folder_name.text.trim().to_string();

                            if !name.is_empty() {
                                let parent = if s.preset_chooser_folder.is_empty()
                                    || s.preset_chooser_folder == "__recents__"
                                    || s.preset_chooser_folder == "__favorites__"
                                {
                                    ""
                                } else {
                                    s.preset_chooser_folder.as_str()
                                };
                                s.proto.create_preset_folder(&name, parent);
                                s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                            }
                        }),
                ),
        )
        .child(skinned_button(
            "pc/add-fld",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-plus"),
            None,
            Some(24.0),
            24.0,
            11.0,
            s.preset_new_folder_name.text.trim().is_empty(),
            |s| {
                let name = s.preset_new_folder_name.text.trim().to_string();

                if !name.is_empty() {
                    let parent = if s.preset_chooser_folder.is_empty()
                        || s.preset_chooser_folder == "__recents__"
                        || s.preset_chooser_folder == "__favorites__"
                    {
                        ""
                    } else {
                        s.preset_chooser_folder.as_str()
                    };
                    s.proto.create_preset_folder(&name, parent);
                    s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                }
            },
        ));

    let body = preset_chooser_body::build_preset_chooser_body(
        s,
        theme,
        narrow,
        folder,
        &folder_preset_set,
        &filtered,
        folder_tree,
        new_folder_bar,
    );
    let search_box = row()
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(
            text_input(&s.preset_search, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(tr("app.searchPresets"))
                .placeholder(tr("common.searchPresets"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| {
                    s.preset_chooser_page = 0;
                    &mut s.preset_search
                }),
        );

    let card_w = s.fit_w((s.viewport[0] - 80.0).clamp(560.0, 760.0));
    // Below the preset bar, as the WebView's chooser drops from it.
    let card_h = s.fit_h((s.viewport[1] - if s.viewport[1] >= 700.0 { 236.0 } else { 116.0 }).clamp(360.0, 600.0));
    let top = if s.viewport[1] >= 700.0 {
        176.0
    } else {
        56.0_f32.min(s.viewport[1] - card_h - 8.0)
    };
    let head = || row().w_full().center_y().gap(8.0);
    let tabs = |head: El| {
        head.child(pc_pill(
            "pc/tab-p",
            theme,
            tr("common.presets"),
            s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets,
            |s| s.preset_chooser_tab = crate::app_state::PresetChooserTab::Presets,
        ))
        .child(if s.client.ext.feature_enabled("multiRig") {
            pc_pill(
                "pc/tab-mr",
                theme,
                tr("common.multiRig"),
                s.preset_chooser_tab == crate::app_state::PresetChooserTab::MultiRig,
                |s| s.preset_chooser_tab = crate::app_state::PresetChooserTab::MultiRig,
            )
        } else {
            el()
        })
    };
    let finds = |head: El| {
        let on_presets = s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets;
        head.child(search_box.w(0.0).grow(1.0).min_w(0.0))
            .child(if on_presets {
                chip(tr("common.all"), PresetFilter::All)
            } else {
                el()
            })
            .child(if on_presets {
                chip(tr("common.user"), PresetFilter::User)
            } else {
                el()
            })
            .child(if on_presets && factory_on {
                chip(tr("common.factory"), PresetFilter::Factory)
            } else {
                el()
            })
    };
    let close = skinned_button(
        "pc/close",
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(24.0),
        24.0,
        12.5,
        false,
        |s| {
            s.preset_chooser_open = false;
            s.client.loading_preset_id.clear();
        },
    )
    .help(tr("common.close"));
    let header = if narrow {
        col()
            .w_full()
            .gap(8.0)
            .child(tabs(head()).child(spacer()).child(close))
            .child(finds(head()))
    } else {
        finds(tabs(head())).child(close)
    };
    let card = col()
        .key("preset-chooser/card")
        .w(card_w)
        .h(card_h)
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(header)
        .child(if s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets {
            let mut tags = row().w_full().gap(4.0).center_y().flex_wrap();

            for tg in ui_shared::STANDARD_PRESET_TAGS {
                let on = s.preset_chooser_tags.iter().any(|t| t.eq_ignore_ascii_case(tg));
                let tg_owned = tg.to_string();
                tags = tags.child(
                    row()
                        .key(format!("pc/tag/{tg}"))
                        .role("button")
                        .focusable(true)
                        .h(22.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
                        .border(1.0, if on { theme.accent() } else { Color::TRANSPARENT })
                        .hover_fill(set_alpha(theme.modal_text(), 0.06))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            let lower = tg_owned.to_lowercase();

                            if s.preset_chooser_tags.iter().any(|t| t.eq_ignore_ascii_case(&lower)) {
                                s.preset_chooser_tags.retain(|t| !t.eq_ignore_ascii_case(&lower));
                            } else {
                                s.preset_chooser_tags.insert(lower);
                            }

                            s.preset_chooser_page = 0;
                        })
                        .child(text(*tg).font(theme.ui_font(10.5, 500.0)).color(if on {
                            theme.accent()
                        } else {
                            theme.modal_text_secondary()
                        })),
                );
            }

            if !s.preset_chooser_tags.is_empty() {
                tags = tags.child(skinned_button(
                    "pc/tag-clear",
                    theme,
                    &s.assets,
                    ButtonLook::Plain,
                    None,
                    Some(tr("common.clear")),
                    None,
                    22.0,
                    10.0,
                    false,
                    |s| {
                        s.preset_chooser_tags.clear();
                        s.preset_chooser_page = 0;
                    },
                ));
            }

            tags
        } else {
            el()
        })
        .child(body);

    let x = ((s.viewport[0] - card_w) * 0.5).max(8.0);
    el().key("preset-chooser/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x55000000))
        .on_press(|s: &mut AppState| {
            s.preset_chooser_open = false;
            s.client.loading_preset_id.clear();
        })
        .child(card.absolute(x, top))
}

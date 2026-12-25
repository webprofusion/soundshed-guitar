use super::*;
use crate::app_state::offered_preset_tags;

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
    let folder = s.preset_chooser_folder.as_str();
    let folder_preset_set = s.chooser_folder_ids();
    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let effective = s.effective_preset_filter(s.preset_filter);
    let filtered = s.chooser_presets();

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
        let label = name.clone();
        let fld = row()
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
                s.open_chooser_folder(&id_click);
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
            );
        preset_chooser_menu::with_folder_moves(s, theme, fld, &id, &label)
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

    let mut open_user_folder: Option<(String, String)> = None;
    let mut folder_rows = 3;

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

        folder_rows += flat.len();

        for (fid, fname, fcount, fdepth, is_factory_fld) in flat {
            let is_user_fld = !is_factory_fld;

            if is_user_fld && fid == folder {
                open_user_folder = Some((fid.clone(), fname.clone()));
            }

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
                                s.ask_rename_preset_folder(&fid_ren, &fname_ren);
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
                                s.ask_delete_preset_folder(&fid_del, &fname_del);
                            })
                            .child(icon_el(&s.assets, "ui-trash", 9.0, theme.modal_text_muted())),
                    );
            }

            folder_tree = folder_tree.child(r);
        }
    }

    let folder_tool = |key: &str, icon, help, off, act: Box<dyn Fn(&mut AppState)>| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some(icon),
            None,
            Some(24.0),
            24.0,
            11.0,
            off,
            act,
        )
        .help(help)
    };

    // New folder field, and the tools for the open folder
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
                            s.create_chooser_folder();
                        }),
                ),
        )
        .child(folder_tool(
            "pc/add-fld",
            "ui-plus",
            tr("library.createFolderInCurrentFolder"),
            false,
            Box::new(|s| s.create_chooser_folder()),
        ))
        .child(folder_tool(
            "pc/ren-fld",
            "ui-pencil",
            tr("library.renameCurrentFolder"),
            open_user_folder.is_none(),
            {
                let open = open_user_folder.clone();
                Box::new(move |s| {
                    if let Some((id, name)) = &open {
                        s.ask_rename_preset_folder(id, name);
                    }
                })
            },
        ))
        .child(folder_tool(
            "pc/del-fld",
            "ui-trash",
            tr("library.deleteCurrentFolder"),
            open_user_folder.is_none(),
            Box::new(move |s| {
                if let Some((id, name)) = &open_user_folder {
                    s.ask_delete_preset_folder(id, name);
                }
            }),
        ));

    let body = preset_chooser_body::build_preset_chooser_body(s, theme, narrow, &filtered, folder_tree, new_folder_bar);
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
    let mut card_h = s.fit_h((s.viewport[1] - if s.viewport[1] >= 700.0 { 236.0 } else { 116.0 }).clamp(360.0, 600.0));

    // No taller than its two lists need.
    if !narrow && s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets {
        let longest = (folder_rows as f32 * 28.0 + 8.0).max(filtered.len() as f32 * 87.0 + 32.0);
        card_h = card_h.min((longest + 110.0).max(240.0));
    }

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
    // The open folder's presets, or all the user's own.
    let export = (s.preset_chooser_tab == crate::app_state::PresetChooserTab::Presets).then(|| {
        let folder_name = is_real_folder(folder)
            .then(|| crate::ui::tones::find_folder_recursive(&s.client.ext.preset_folders, folder))
            .flatten()
            .map(|f| f.name.clone());
        let ids: Vec<String> = s
            .client
            .preset_list
            .iter()
            .filter(|p| match (&folder_name, &folder_preset_set) {
                (Some(_), Some(set)) => set.contains(&p.id),
                _ => p.source != "factory",
            })
            .map(|p| p.id.clone())
            .collect();
        let name = folder_name.unwrap_or_else(|| tr("app.allUserPresets").to_string());
        skinned_button(
            "pc/export",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-share"),
            None,
            Some(24.0),
            24.0,
            12.5,
            ids.is_empty(),
            move |s| s.proto.export_preset_archive(&ids, &name),
        )
        .help(tr("library.exportPresets"))
    });
    let header = if narrow {
        col()
            .w_full()
            .gap(8.0)
            .child(tabs(head()).child(spacer()).children(export).child(close))
            .child(finds(head()))
    } else {
        finds(tabs(head())).children(export).child(close)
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

            for tg in offered_preset_tags(s.chooser_folder_presets(), &s.preset_chooser_tags) {
                let on = s.preset_chooser_tags.contains(&tg);
                let tg_owned = tg.clone();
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
                            if !s.preset_chooser_tags.remove(&tg_owned) {
                                s.preset_chooser_tags.insert(tg_owned.clone());
                            }

                            s.preset_chooser_page = 0;
                        })
                        .child(text(tg).font(theme.ui_font(10.5, 500.0)).color(if on {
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
    let backdrop = el().key("preset-chooser/backdrop").absolute(0.0, 0.0);
    // Out of the way while a preset is dragged, as it may go to a setlist pad beside the chooser.
    let backdrop = if s.dragging_preset.is_some() {
        backdrop.size(0.0, 0.0)
    } else {
        backdrop
            .w_full()
            .h_full()
            .fill(argb(0x55000000))
            .on_press(|s: &mut AppState| {
                s.preset_chooser_open = false;
                s.client.loading_preset_id.clear();
            })
    };
    backdrop
        .child(card.absolute(x, top))
        .children(preset_chooser_menu::build(s, theme))
}

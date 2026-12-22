use super::*;

/// Save / Edit Preset Details modal (`save-preset-modal.html`):
/// Details / Advanced tabs, Folder selector, Preset Name/Category/Description,
/// selectable Tag Chips (`STANDARD_TAGS` + custom tags), and Input Peak Level.
pub fn build_save_preset_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let heading = if s.save_preset_as_mode {
        tr("presets.savePresetAs")
    } else if s.client.active_preset_created {
        tr("common.savePreset")
    } else {
        tr("common.overwritePreset")
    };
    let confirm_lbl = if s.save_preset_as_mode {
        tr("presets.saveNewPreset")
    } else if s.client.active_preset_created {
        tr("common.savePreset")
    } else {
        tr("common.overwritePreset")
    };

    let mut flat_folders: Vec<(String, String, usize)> = Vec::new();
    flatten_folders(&s.client.ext.preset_folders, 0, &mut flat_folders);
    let current_folder_label = if s.save_preset_folder_id.is_empty() {
        tr("app.allPresetsRoot").to_string()
    } else {
        flat_folders
            .iter()
            .find(|(id, _, _)| id == &s.save_preset_folder_id)
            .map(|(_, name, _)| name.clone())
            .unwrap_or_else(|| tr("app.allPresetsRoot").to_string())
    };

    let mut folder_section = col()
        .w_full()
        .gap(4.0)
        .child(
            text(tr_upper("common.saveFolder"))
                .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                .color(theme.modal_text_secondary()),
        )
        .child(
            row()
                .key("sp/folder-trigger")
                .role("combobox")
                .focusable(true)
                .w_full()
                .h(32.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(
                    1.0,
                    if s.save_preset_folder_open {
                        theme.accent()
                    } else {
                        theme.modal_border()
                    },
                )
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.save_preset_folder_open = !s.save_preset_folder_open)
                .child(icon_el(&s.assets, "ui-folder", 13.0, theme.accent()))
                .child(
                    text(current_folder_label)
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.modal_text_muted())),
        );

    if s.save_preset_folder_open {
        let mut flist = col().w_full().gap(2.0);
        let root_active = s.save_preset_folder_id.is_empty();
        flist = flist.child(
            row()
                .key("sp/fld/root")
                .role("option")
                .focusable(true)
                .w_full()
                .h(26.0)
                .px(8.0)
                .center_y()
                .radius(4.0)
                .fill(if root_active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    s.save_preset_folder_id.clear();
                    s.save_preset_folder_open = false;
                })
                .child(
                    text(tr("app.allPresetsRoot"))
                        .font(theme.ui_font(11.5, if root_active { 600.0 } else { 400.0 }))
                        .color(if root_active {
                            theme.accent()
                        } else {
                            theme.modal_text()
                        }),
                ),
        );

        for (fid, fname, depth) in &flat_folders {
            let active = s.save_preset_folder_id == *fid;
            let fid_c = fid.clone();
            let indent = "  ".repeat(*depth + 1);
            flist = flist.child(
                row()
                    .key(format!("sp/fld/{fid}"))
                    .role("option")
                    .focusable(true)
                    .w_full()
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(4.0)
                    .fill(if active {
                        theme.accent_tint()
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(set_alpha(theme.modal_text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.save_preset_folder_id = fid_c.clone();
                        s.save_preset_folder_open = false;
                    })
                    .child(
                        text(format!("{indent}{fname}"))
                            .font(theme.ui_font(11.5, if active { 600.0 } else { 400.0 }))
                            .color(if active { theme.accent() } else { theme.modal_text() }),
                    ),
            );
        }

        // Quick create folder inside Save Preset modal
        let new_fld_row = row()
            .w_full()
            .pt(4.0)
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
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.preset_new_folder_name, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("common.newFolderName"))
                            .placeholder(tr("app.createNewFolder"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.preset_new_folder_name)
                            .on_submit(|s: &mut AppState, _tx| {
                                let nm = s.preset_new_folder_name.text.trim().to_string();

                                if !nm.is_empty() {
                                    s.proto.create_preset_folder(&nm, "");
                                    s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                                }
                            }),
                    ),
            )
            .child(skinned_button(
                "sp/new-fld",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-plus"),
                Some(tr("common.add")),
                None,
                24.0,
                10.0,
                s.preset_new_folder_name.text.trim().is_empty(),
                |s| {
                    let nm = s.preset_new_folder_name.text.trim().to_string();

                    if !nm.is_empty() {
                        s.proto.create_preset_folder(&nm, "");
                        s.preset_new_folder_name = crate::text_field::TextEdit::new("");
                    }
                },
            ));

        folder_section = folder_section.child(
            col()
                .w_full()
                .max_h(148.0)
                .padding(6.0)
                .gap(2.0)
                .radius(6.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .scroll(ScrollSpec::default())
                .child(flist)
                .child(new_fld_row),
        );
    }

    // Build selectable tag chip rows (explicit 4-per-row chunking to avoid Rune wrap-inside-scroll quirks)
    let std_tags = ui_shared::STANDARD_PRESET_TAGS;
    let mut all_tags: Vec<String> = std_tags.iter().map(|t| t.to_string()).collect();
    let mut custom_tags: Vec<String> = s
        .save_preset_selected_tags
        .iter()
        .filter(|t| !std_tags.iter().any(|st| st == *t))
        .cloned()
        .collect();
    custom_tags.sort();
    all_tags.extend(custom_tags);

    let mut tag_grid = col().w_full().gap(5.0);

    for chunk in all_tags.chunks(4) {
        let mut r = row().w_full().gap(6.0).center_y();

        for tag in chunk {
            let selected = s.save_preset_selected_tags.contains(tag);
            let tag_c = tag.clone();
            r = r.child(
                row()
                    .key(format!("sp/tag/{tag}"))
                    .role("checkbox")
                    .checked(selected)
                    .focusable(true)
                    .px(9.0)
                    .py(4.0)
                    .gap(4.0)
                    .center_y()
                    .radius(12.0)
                    .fill(if selected {
                        theme.accent()
                    } else {
                        theme.modal_bg_raised()
                    })
                    .border(1.0, if selected { theme.accent() } else { theme.modal_border() })
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if !s.save_preset_selected_tags.remove(&tag_c) {
                            s.save_preset_selected_tags.insert(tag_c.clone());
                        }
                    })
                    .child(
                        text(tag.as_str())
                            .font(theme.ui_font(10.5, if selected { 700.0 } else { 500.0 }))
                            .color(if selected {
                                theme.on_accent()
                            } else {
                                theme.modal_text_secondary()
                            }),
                    ),
            );
        }

        tag_grid = tag_grid.child(r);
    }

    let custom_tag_row = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(26.0)
                .px(8.0)
                .center_y()
                .radius(5.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.save_preset_tags, theme.ui_font(11.0, 400.0))
                        .single_line()
                        .label(tr("app.addCustomTag"))
                        .placeholder(tr("app.addCustomTagEnter"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.save_preset_tags)
                        .on_submit(|s: &mut AppState, _tx| {
                            for part in s.save_preset_tags.text.split(',') {
                                let t = part.trim().to_lowercase();

                                if !t.is_empty() {
                                    s.save_preset_selected_tags.insert(t);
                                }
                            }

                            s.save_preset_tags = crate::text_field::TextEdit::new("");
                        }),
                ),
        )
        .child(skinned_button(
            "sp/add-tag",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("app.addTag")),
            None,
            26.0,
            10.0,
            s.save_preset_tags.text.trim().is_empty(),
            |s| {
                for part in s.save_preset_tags.text.split(',') {
                    let t = part.trim().to_lowercase();

                    if !t.is_empty() {
                        s.save_preset_selected_tags.insert(t);
                    }
                }

                s.save_preset_tags = crate::text_field::TextEdit::new("");
            },
        ));

    let tags_section = col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr_upper("common.tags"))
                        .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(
                    text(tr_args(
                        "library.selected3",
                        &[("selected", &s.save_preset_selected_tags.len())],
                    ))
                    .font(theme.ui_font(9.5, 600.0))
                    .color(theme.modal_text_muted()),
                ),
        )
        .child(tag_grid)
        .child(custom_tag_row);

    let live_peak = s
        .client
        .ext
        .raw_input_peak_hold
        .filter(|(_, t)| t.elapsed().as_secs_f64() < 10.0)
        .map(|(p, _)| p)
        .unwrap_or(s.levels().input.peak_db);
    let peak_row = row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    text(tr_upper("presets.inputPeakLevel"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr("presets.rawInputPeak10s"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text()),
                        )
                        .child(spacer())
                        .child(
                            text(if live_peak <= -80.0 {
                                "—".to_string()
                            } else {
                                format!("{live_peak:.1} dBFS")
                            })
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.modal_text()),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr("presets.designedPeak"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            text(
                                s.save_preset_designed_peak
                                    .map(|p| format!("{p:.1} dBFS"))
                                    .unwrap_or_else(|| "—".to_string()),
                            )
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.modal_text_secondary()),
                        ),
                ),
        )
        .child(skinned_button(
            "sp/apply-peak",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.applyCurrent")),
            None,
            24.0,
            10.0,
            live_peak <= -80.0,
            move |s| {
                s.save_preset_designed_peak = Some(live_peak);
            },
        ));

    let tabs = row()
        .w_full()
        .gap(6.0)
        .child(skinned_button(
            "sp/tab-details",
            theme,
            &s.assets,
            if s.save_preset_tab == crate::app_state::SavePresetTab::Details {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(tr("common.details")),
            None,
            24.0,
            10.5,
            false,
            |s| s.save_preset_tab = crate::app_state::SavePresetTab::Details,
        ))
        .child(skinned_button(
            "sp/tab-adv",
            theme,
            &s.assets,
            if s.save_preset_tab == crate::app_state::SavePresetTab::Advanced {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(tr("common.advanced")),
            None,
            24.0,
            10.5,
            false,
            |s| {
                s.save_preset_tab = crate::app_state::SavePresetTab::Advanced;
                s.proto.validate_preset(None);
            },
        ));

    let tab_body = save_modal_tabs::build_save_preset_tab_body(s, theme, folder_section, tags_section, peak_row);
    let card = col()
        .key("save-preset/card")
        .w(s.fit_w(540.0))
        // A fixed height: its scroll body grows into it (with only max_h it collapses to 0).
        .h(s.fit_h((s.viewport[1] - 48.0).clamp(360.0, 720.0)))
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text(heading).font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(
                    skinned_button(
                        "sp/close",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(26.0),
                        26.0,
                        13.0,
                        false,
                        |s| {
                            s.save_preset_modal_open = false;
                            s.after_save_action = None;
                        },
                    )
                    .help(tr("common.close")),
                ),
        )
        .child(tabs)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(tab_body),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "sp/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| {
                        s.save_preset_modal_open = false;
                        s.after_save_action = None;
                    },
                ))
                .child(skinned_button(
                    "sp/confirm",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(confirm_lbl),
                    None,
                    28.0,
                    11.5,
                    s.save_preset_name.text.trim().is_empty(),
                    |s| {
                        commit_save_preset_modal(s);
                    },
                )),
        );

    el().key("save-preset/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            s.save_preset_modal_open = false;
            s.after_save_action = None;
        })
        .child(card)
}

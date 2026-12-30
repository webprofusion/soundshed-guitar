use super::*;
use crate::ui::dialog::Centred;
use crate::ui::scroll_bar::ScrollBar;

/// The save dialog (`save-preset-modal.html`): a name, a folder, tags and a description. It keeps a
/// new preset or a copy, or changes the details of a saved one.
pub fn build_save_preset_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let (heading, confirm_lbl) = if s.save_preset_as_mode {
        (tr("presets.savePresetAs"), tr("common.save"))
    } else if s.client.active_preset_created {
        (tr("common.savePreset"), tr("common.savePreset"))
    } else {
        (tr("presets.editDetails"), tr("common.save"))
    };

    let folder = s.save_preset_folder_id.as_str();
    let folder_label = s
        .save_preset_folders
        .iter()
        .find(|(id, ..)| id == folder)
        .map_or(tr("common.noFolder"), |(_, name, _)| name.as_str());

    let mut folder_section = col()
        .w_full()
        .gap(4.0)
        .child(save_modal_tabs::field_name(theme, tr("common.folder")))
        .child(
            row()
                .key("sp/folder-trigger")
                .role("combobox")
                .focusable(true)
                .w_full()
                .h(34.0)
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
                    text(folder_label)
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
                    text(tr("common.noFolder"))
                        .font(theme.ui_font(11.5, if root_active { 600.0 } else { 400.0 }))
                        .color(if root_active {
                            theme.accent()
                        } else {
                            theme.modal_text()
                        }),
                ),
        );

        for (fid, fname, depth) in &s.save_preset_folders {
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
                            .help(tr("common.newFolderName"))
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
                .key("save-preset/folders")
                .scroll_with_bar(theme)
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

    let mut tag_grid = row().w_full().gap(6.0).center_y().flex_wrap();

    for tag in &all_tags {
        let selected = s.save_preset_selected_tags.contains(tag);
        let tag_c = tag.clone();
        tag_grid = tag_grid.child(
            row()
                .key(format!("sp/tag/{tag}"))
                .role("checkbox")
                .checked(selected)
                .focusable(true)
                .h(24.0)
                .px(9.0)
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
                        .help(tr("app.addCustomTag"))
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
                .child(save_modal_tabs::field_name(theme, tr("common.tags")))
                .child(spacer())
                .child(
                    text(tr_args(
                        "library.selected3",
                        &[("selected", &s.save_preset_selected_tags.len())],
                    ))
                    .font(theme.ui_font(11.0, 600.0))
                    .color(theme.modal_text_muted()),
                ),
        )
        .child(tag_grid)
        .child(custom_tag_row);

    let name = save_modal_tabs::field(
        theme,
        tr("common.name"),
        text_input(&s.save_preset_name, theme.ui_font(13.0, 500.0))
            .key("sp/name-input")
            .single_line()
            .label(tr("common.name"))
            .help(tr("common.name"))
            .placeholder(tr("app.enterPresetName"), theme.modal_text_muted())
            .color(theme.modal_text())
            .grow(1.0)
            .min_w(0.0)
            .autofocus()
            .select_all_on_focus(true)
            .on_layout_tx(|s: &mut AppState, _r, tx: &mut rune::Tx| {
                if s.pending_focus_key.as_deref() == Some("sp/name-input") {
                    s.pending_focus_key = None;
                    tx.focus("sp/name-input", true);
                } else {
                    tx.live_only();
                }
            })
            .on_edit(|s: &mut AppState| &mut s.save_preset_name)
            .on_submit(|s: &mut AppState, _tx| commit_save_preset_modal(s)),
    );
    let card = col()
        .key("save-preset/card")
        .w(s.fit_w(540.0))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(18.0)
        .gap(12.0)
        .radius(theme.corner(12.0))
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(crate::ui::dialog::title_bar(
            s,
            theme,
            "sp/close",
            heading,
            Vec::new(),
            |s| s.close_form(OpenForm::SavePreset),
        ))
        .child(name)
        .child(folder_section)
        .child(tags_section)
        .child(save_modal_tabs::description_field(s, theme))
        .children(save_debug_tools_shown(s).then(|| save_modal_tabs::build_debug_tools(s, theme)))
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
                    |s| s.close_form(OpenForm::SavePreset),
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
                    commit_save_preset_modal,
                )),
        );

    el().key("save-preset/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_in_reach(s)
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.close_form(OpenForm::SavePreset))
        .child(card)
}

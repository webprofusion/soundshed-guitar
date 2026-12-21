use super::*;

pub(super) fn find_folder_for_preset(folders: &[crate::model_ext::PresetFolder], pid: &str) -> String {
    for f in folders {
        if f.preset_ids.iter().any(|p| p == pid) {
            return f.id.clone();
        }

        let child = find_folder_for_preset(&f.children, pid);

        if !child.is_empty() {
            return child;
        }
    }

    String::new()
}

pub fn open_save_modal(s: &mut AppState, save_as: bool) {
    let pending_after = s.after_save_action.take();
    s.close_all_popovers();
    s.after_save_action = pending_after;
    s.save_preset_as_mode = save_as;
    s.save_preset_tab = crate::app_state::SavePresetTab::Details;
    s.save_preset_folder_open = false;
    s.save_preset_designed_peak = s.client.active_preset.as_ref().and_then(|p| p.designed_peak_input_dbfs);

    if let Some(p) = &s.client.active_preset {
        let name = p.name.clone();
        let tag_list: Vec<String> = if !p.tags.is_empty() {
            p.tags.clone()
        } else {
            s.client
                .find_preset_summary(&p.id)
                .map(|sum| sum.tags.clone())
                .unwrap_or_default()
        };
        s.save_preset_name = crate::text_field::TextEdit::new(&name);
        let cat = if p.category.trim().is_empty() || (save_as && p.category.trim().eq_ignore_ascii_case("factory")) {
            tr("common.user")
        } else {
            p.category.as_str()
        };
        s.save_preset_category = crate::text_field::TextEdit::new(cat);
        s.save_preset_desc = crate::text_field::TextEdit::new(&p.description);
        s.save_preset_tags = crate::text_field::TextEdit::new("");
        s.save_preset_selected_tags = tag_list
            .into_iter()
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        let mut fid = find_folder_for_preset(&s.client.ext.preset_folders, &p.id);

        if fid.is_empty() {
            let active_f = s.client.ext.active_folder_id.as_str();

            if !active_f.is_empty() && !active_f.starts_with("__") {
                fid = active_f.to_string();
            }
        }

        s.save_preset_folder_id = fid;
    }

    s.save_preset_modal_open = true;
    s.pending_focus_key = Some("sp/name-input".to_string());
}

/// `New ▾` dropdown menu (`Empty Preset`, `Basic Signal Chain`).
pub fn build_new_preset_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let item = |key: &str, title: &str, sub: &str, cfg: &'static str| {
        col()
            .key(key)
            .role("button")
            .focusable(true)
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(2.0)
            .radius(6.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.new_preset_menu_open = false;
                s.request_preset_action(PendingPresetAction::NewPreset(cfg.to_string()));
            })
            .child(text(title).font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()))
            .child(
                text(sub)
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.modal_text_muted()),
            )
    };
    let card = col()
        .key("new-preset-menu/card")
        .w(s.fit_w(230.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item(
            "np/empty",
            tr("common.emptyPreset"),
            tr("app.cleanInputOutputChain"),
            "empty",
        ))
        .child(item(
            "np/basic",
            tr("app.basicSignalChain"),
            tr("app.starterAmpCabinetRig"),
            "basic",
        ));

    let x = ((s.viewport[0] - 230.0) * 0.5 - 120.0).max(16.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/tb-new", 230.0, 140.0, false, x, 86.0);
    el().key("new-preset-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.new_preset_menu_open = false)
        .child(card.absolute(ax, ay))
}

/// `⋯` Extra Preset Actions dropdown (`Save As`, `Export preset`, `Import preset`, `Delete preset`).
pub fn build_preset_extra_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory")
        && !s.client.ext.feature_enabled("factoryPresetArchives");

    let item =
        |key: &str, icon: &str, label: &str, danger: bool, disabled: bool, on_click: Box<dyn Fn(&mut AppState)>| {
            let ink = if disabled {
                theme.modal_text_muted()
            } else if danger {
                theme.error()
            } else {
                theme.modal_text()
            };
            let mut r = row()
                .key(key)
                .w_full()
                .h(30.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(5.0)
                .child(icon_el(&s.assets, icon, 13.0, ink))
                .child(text(label).font(theme.ui_font(11.5, 500.0)).color(ink));

            if !disabled {
                r = r
                    .hover_fill(set_alpha(theme.modal_text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        on_click(s);
                        s.preset_extra_menu_open = false;
                    });
            }

            r
        };

    let mut card = col()
        .key("preset-extra/card")
        .w(s.fit_w(218.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item(
            "px/save-as",
            "ui-save",
            tr("app.saveAs"),
            false,
            s.client.active_preset.is_none(),
            Box::new(|s| open_save_modal(s, true)),
        ))
        .child(item(
            "px/duplicate",
            "ui-copy",
            tr("app.duplicatePreset"),
            false,
            s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                let dup_name = tr_args("common.copy", &[("forkedFrom", &s.client.preset_title())]);
                let fld = find_folder_for_preset(&s.client.ext.preset_folders, &pid);
                let fld_opt = if fld.is_empty() { None } else { Some(fld.as_str()) };
                s.proto.duplicate_preset(&pid, Some(&dup_name), fld_opt);
            }),
        ))
        .child(item(
            "px/details",
            "ui-chain",
            tr("app.presetDetails"),
            false,
            s.client.active_preset.is_none(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                s.preset_details_scene_idx = 0;
                s.open_preset_details(&pid);
            }),
        ));

    if s.client.ext.feature_enabled("multiRig") {
        card = card.child(item(
            "px/mixer",
            "ui-plus",
            tr("app.addToMultiRigMixer"),
            false,
            s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                s.proto.add_active_preset_to_mixer(&pid);
            }),
        ));
    }

    if s.client.ext.feature_enabled("compositeEffects") {
        card = card.child(item(
            "px/composite",
            "ui-effect",
            tr("app.saveAsCompositeEffect"),
            false,
            s.client.active_preset.is_none(),
            Box::new(|s| {
                crate::ui::designers::open_composite_editor_for_active(s, "");
            }),
        ));
    }

    card = card
        .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
        .child(item(
            "px/export",
            "ui-share",
            tr("app.exportPreset"),
            false,
            s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                let title = s.client.preset_title();
                s.proto.export_preset_archive(&[pid], &title);
            }),
        ))
        .child(item(
            "px/import",
            "ui-new",
            tr("app.importPreset"),
            false,
            false,
            Box::new(|s| {
                s.proto.import_preset_archive();
            }),
        ))
        .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
        .child(item(
            "px/delete",
            "ui-trash",
            tr("common.deletePreset2"),
            true,
            is_factory || s.client.active_preset_id.is_empty(),
            Box::new(|s| {
                let pid = s.client.active_preset_id.clone();
                let pname = s.client.preset_title();
                s.ask_confirm(
                    tr("app.deletePreset2"),
                    tr_args("app.permanentlyDeleteThisCannotBe", &[("pname", &pname)]),
                    tr("common.delete"),
                    crate::app_state::ConfirmAction::DeletePreset(pid),
                );
            }),
        ));

    let x = ((s.viewport[0] - 210.0) * 0.5 + 160.0)
        .min(s.viewport[0] - 224.0)
        .max(16.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/tb-more", 218.0, 280.0, false, x, 86.0);
    el().key("preset-extra/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.preset_extra_menu_open = false)
        .child(card.absolute(ax, ay))
}

pub(super) fn flatten_folders(
    folders: &[crate::model_ext::PresetFolder],
    depth: usize,
    out: &mut Vec<(String, String, usize)>,
) {
    let mut sorted: Vec<&crate::model_ext::PresetFolder> = folders.iter().collect();
    sorted.sort_by(|a, b| compare_names(&a.name, &b.name));

    for f in sorted {
        out.push((f.id.clone(), f.name.clone(), depth));
        flatten_folders(&f.children, depth + 1, out);
    }
}

pub(super) fn commit_save_preset_modal(s: &mut AppState) {
    let name = s.save_preset_name.text.trim().to_string();

    if name.is_empty() {
        return;
    }

    let cat = s.save_preset_category.text.trim().to_string();
    let desc = s.save_preset_desc.text.trim().to_string();
    let mut tag_set = s.save_preset_selected_tags.clone();

    for extra in s.save_preset_tags.text.split(',') {
        let t = extra.trim().to_lowercase();

        if !t.is_empty() {
            tag_set.insert(t);
        }
    }

    let mut tags: Vec<String> = tag_set.into_iter().collect();
    tags.sort();
    let mode = if s.save_preset_as_mode {
        "save-as"
    } else if s.client.active_preset_created {
        "save-new"
    } else {
        "overwrite"
    };
    let pid = s.client.active_preset_id.clone();
    let fid = s.save_preset_folder_id.clone();
    let peak = s.save_preset_designed_peak;
    let cleaned = s.client.ext.preset_cleanup_cleaned.take();
    s.proto
        .save_preset_detailed(&pid, &name, &cat, &desc, &tags, &fid, mode, peak, cleaned.as_ref());
    s.client.active_preset_dirty = false;
    s.save_preset_modal_open = false;
    s.save_preset_folder_open = false;
    // Wait for engine `presetSaved` confirmation (handled in AppState::poll_engine) before
    // executing `after_save_action` so navigation never races ahead of saving.
}

use super::*;

pub(crate) fn find_folder_for_preset(folders: &[crate::model_ext::PresetFolder], pid: &str) -> String {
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
            // The folder open in the chooser.
            if crate::app_state::is_real_folder(&s.preset_chooser_folder) {
                fid = s.preset_chooser_folder.clone();
            }
        }

        s.save_preset_folder_id = fid;
    }

    s.save_preset_modal_open = true;
    s.pending_focus_key = Some("sp/name-input".to_string());
}

/// What New goes on to from the "..." menu: an empty preset, or a basic chain.
pub fn build_new_preset_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let item = |key: &str, title: &str, cfg: &'static str| {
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
        .child(item("np/empty", tr("common.emptyPreset"), "empty"))
        .child(item("np/basic", tr("app.basicSignalChain"), "basic"));

    let x = ((s.viewport[0] - 230.0) * 0.5 - 120.0).max(16.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/tb-more", 230.0, 140.0, false, x, 86.0);
    el().key("new-preset-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.new_preset_menu_open = false)
        .child(card.absolute(ax, ay))
}

/// The "..." menu beside Save: everything that can be done to a preset besides stepping, saving and
/// hearting it. A choice closes it; New goes on to a small menu of its own.
pub fn build_preset_extra_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let client = &s.client;
    let none = client.active_preset.is_none();
    let unknown = client.active_preset_id.is_empty();
    let composite = client.ext.composite_edit.active;
    let sharing = client.ext.feature_enabled("toneSharing");
    let trail = client.preset_trail_pos;
    let locked = s.preset_read_only() && !composite;

    let item = |key: &str, label: &str, disabled: bool, on_click: fn(&mut AppState)| {
        let danger = key == "px/delete";
        let ink = if disabled {
            theme.modal_text_muted()
        } else if danger {
            theme.error()
        } else {
            theme.modal_text()
        };
        let r = row()
            .key(key)
            .role("menuitem")
            .w_full()
            .min_h(32.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(5.0)
            .child(
                text(label)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(ink)
                    .w(0.0)
                    .grow(1.0)
                    .wrap(),
            );

        if disabled {
            return r.disabled(true);
        }

        r.focusable(true)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.preset_extra_menu_open = false;
                on_click(s);
            })
    };
    let rule = || el().w_full().h(1.0).my(3.0).fill(theme.modal_border());
    let new = item("px/new", tr("common.newPreset"), false, |s| {
        s.close_all_popovers();
        s.new_preset_menu_open = true;
    })
    .child(icon_el(&s.assets, "ui-chevron-right", 9.0, theme.modal_text_muted()));
    let mut groups = vec![
        vec![
            new,
            item("px/save-as", tr("common.saveAs"), none, |s| open_save_modal(s, true)),
            item("px/edit", tr("presets.editPresetDetails"), none || locked, |s| {
                if s.client.ext.composite_edit.active {
                    let id = s.client.ext.composite_edit.composite_id.clone();
                    crate::ui::designers::open_composite_editor_for_active(s, &id);
                } else {
                    open_save_modal(s, false);
                }
            })
            .help(if locked {
                tr("presets.saveAsToEditFactory")
            } else {
                tr("presets.editPresetDetails")
            }),
            item("px/details", tr("app.presetDetails"), none, |s| {
                let id = s.client.active_preset_id.clone();
                s.preset_details_scene_idx = 0;
                s.open_preset_details(&id);
            }),
            item("px/duplicate", tr("app.duplicatePreset"), unknown, duplicate_preset),
        ],
        vec![
            item("px/random", tr("presets.loadRandomPreset"), false, |s| {
                s.request_preset_action(PendingPresetAction::RandomPreset)
            }),
            item("px/back", tr("app.backToPreviousPreset"), trail == 0, |s| {
                if let Some(to) = s.client.preset_trail_pos.checked_sub(1) {
                    s.request_preset_action(PendingPresetAction::TrailNav(to));
                }
            }),
            item(
                "px/forward",
                tr("app.forwardToNextPreset"),
                trail + 1 >= client.preset_trail.len(),
                |s| {
                    let to = s.client.preset_trail_pos + 1;

                    if to < s.client.preset_trail.len() {
                        s.request_preset_action(PendingPresetAction::TrailNav(to));
                    }
                },
            ),
        ],
    ];
    let mut share = Vec::new();

    if sharing {
        let playing_theirs = !client.ext.previewing_community_title.is_empty();
        share.push(
            item(
                "px/publish",
                tr("presets.publishToToneSharing"),
                none || playing_theirs,
                open_publish,
            )
            .help(publish_hint(s)),
        );
    }

    if client.ext.feature_enabled("multiRig") {
        share.push(item("px/mixer", tr("app.addToMultiRigMixer"), unknown, |s| {
            let id = s.client.active_preset_id.clone();
            s.proto.add_active_preset_to_mixer(&id);
        }));
    }

    if client.ext.feature_enabled("compositeEffects") {
        share.push(item("px/composite", tr("app.saveAsCompositeEffect"), none, |s| {
            crate::ui::designers::open_composite_editor_for_active(s, "")
        }));
    }

    share.push(item("px/export", tr("presets.exportPreset"), unknown, |s| {
        let id = s.client.active_preset_id.clone();
        let title = s.client.preset_title();
        s.proto.export_preset_archive(&[id], &title);
    }));
    share.push(item("px/import", tr("presets.importPreset"), false, |s| {
        s.proto.import_preset_archive()
    }));
    groups.push(share);
    groups.push(vec![item(
        "px/delete",
        tr("common.deletePreset"),
        s.preset_read_only() || unknown,
        |s| {
            let id = s.client.active_preset_id.clone();
            let name = s.client.preset_title();
            s.ask_confirm(
                tr("common.deletePreset"),
                tr_args("presets.areYouSureYouWant", &[("presetName", &name)]),
                tr("common.delete"),
                crate::app_state::ConfirmAction::DeletePreset(id),
            );
        },
    )]);

    let mut card = col()
        .key("preset-extra/card")
        .w(s.fit_w(MENU_W))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(1.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {});

    for (i, group) in groups.into_iter().enumerate() {
        card = card.children((i > 0).then(rule)).children(group);
    }

    let x = (s.viewport[0] - MENU_W - 16.0).max(16.0);
    let (ax, ay) = anchored_popover_pos(s, "anchor/tb-more", MENU_W, 500.0, false, x, 86.0);
    el().key("preset-extra/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.preset_extra_menu_open = false)
        .child(card.absolute(ax, ay))
}

const MENU_W: f32 = 236.0;

fn duplicate_preset(s: &mut AppState) {
    let id = s.client.active_preset_id.clone();
    let name = tr_args("common.copy", &[("forkedFrom", &s.client.preset_title())]);
    let folder = find_folder_for_preset(&s.client.ext.preset_folders, &id);
    let folder = (!folder.is_empty()).then_some(folder.as_str());
    s.proto.duplicate_preset(&id, Some(&name), folder);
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
        s.client.set_toast(format!(
            "{}: {}",
            tr("common.error"),
            tr("presets.presetNameIsRequired")
        ));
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

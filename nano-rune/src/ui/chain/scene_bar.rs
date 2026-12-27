use super::*;

pub(super) fn build_scene_bar(s: &AppState, theme: &Theme) -> El {
    let collapse_btn = el()
        .key("chain/collapse")
        .role("button")
        .help(tr("app.collapseSignalChain"))
        .size(22.0, 22.0)
        .center()
        .radius(5.0)
        .hover_fill(set_alpha(theme.text(), 0.08))
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| s.toggle_chain_collapsed())
        .child(icon_el(&s.assets, "ui-caret-up", 11.0, theme.text_muted()));

    let mut chips = row().center_y().gap(6.0);
    let scene_count = s.client.active_preset.as_ref().map(|p| p.scenes.len()).unwrap_or(0);

    if let Some(preset) = &s.client.active_preset {
        let can_remove = preset.scenes.len() > 1;

        // One scene shows no badge of its own, only "+ Scene".
        for (idx, sc) in preset.scenes.iter().enumerate().filter(|_| can_remove) {
            let active = sc.id == s.client.active_scene_id
                || (s.client.active_scene_id.is_empty() && preset.scenes.first().is_some_and(|f| f.id == sc.id));
            let sid_select = sc.id.clone();
            let sid_rename = sc.id.clone();
            let sid_commit = sc.id.clone();
            let sid_commit_sub = sc.id.clone();
            let sid_remove = sc.id.clone();
            let title_init = sc.title.clone();
            let is_renaming = s.scene_rename_id.as_deref() == Some(sc.id.as_str());
            let hover_ind = s.scene_drag_hover.filter(|(ti, _)| *ti == idx);

            let mut chip = row()
                .key(format!("scene/{}", sc.id))
                .role("tab")
                .focusable(true)
                .h(20.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    set_alpha(theme.elevated(), 0.85)
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.7)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.select_scene(&mut s.client, &sid_select);
                    s.ensure_valid_selection();
                })
                .on_double_press(move |s: &mut AppState| {
                    s.scene_rename_id = Some(sid_rename.clone());
                    s.scene_rename_edit = crate::text_field::TextEdit::new(&title_init);
                    s.pending_focus_key = Some(format!("sc/ren-input/{sid_rename}"));
                });

            if !is_renaming && can_remove {
                let drag_sid = sc.id.clone();
                let drag_lbl = sc.title.clone();
                chip = chip
                    .drag_payload(SceneDrag {
                        scene_id: drag_sid,
                        from_index: idx,
                    })
                    .drag_preview_label(drag_lbl)
                    .on_payload_drag_end(|s: &mut AppState, _outcome, _tx| {
                        s.scene_drag_hover = None;
                    })
                    .accepts_payload(move |_s: &AppState, payload| {
                        payload.downcast_ref::<SceneDrag>().is_some_and(|d| d.from_index != idx)
                    })
                    .on_payload_hover(move |s: &mut AppState, hover, _tx| {
                        if hover.left() {
                            if s.scene_drag_hover.is_some_and(|(ti, _)| ti == idx) {
                                s.scene_drag_hover = None;
                            }
                        } else if let Some(d) = hover.payload().downcast_ref::<SceneDrag>() {
                            s.scene_drag_hover = Some((idx, idx > d.from_index));
                        }
                    })
                    .on_payload_drop_as::<AppState, SceneDrag>(move |s, drag, _pt, _tx| {
                        s.scene_drag_hover = None;

                        if idx != drag.from_index {
                            s.proto.move_scene(&drag.scene_id, idx);
                            s.client.active_preset_dirty = true;
                        }
                    });
            }

            if is_renaming {
                let sc_key = format!("sc/ren-input/{}", sc.id);
                let sc_key_l = sc_key.clone();
                chip = chip
                    .child(
                        text_input(&s.scene_rename_edit, theme.ui_font(11.0, 600.0))
                            .key(sc_key)
                            .single_line()
                            .label(tr("effects.sceneName"))
                            .help(tr("effects.sceneName"))
                            .color(theme.text())
                            .w(88.0)
                            .autofocus()
                            .select_all_on_focus(true)
                            .on_layout_tx(move |s: &mut AppState, _r, tx: &mut rune::Tx| {
                                if s.pending_focus_key.as_deref() == Some(sc_key_l.as_str()) {
                                    s.pending_focus_key = None;
                                    tx.focus(sc_key_l.clone(), true);
                                } else {
                                    tx.live_only();
                                }
                            })
                            .on_edit(|s: &mut AppState| &mut s.scene_rename_edit)
                            .on_submit({
                                let sid_sub = sid_commit_sub.clone();
                                move |s: &mut AppState, _tx| {
                                    let t = s.scene_rename_edit.text.trim().to_string();

                                    if !t.is_empty() {
                                        s.proto.rename_scene(&sid_sub, &t);
                                        s.client.active_preset_dirty = true;
                                    }

                                    s.scene_rename_id = None;
                                }
                            })
                            .on_focus_lost(move |s: &mut AppState, _tx| {
                                if s.scene_rename_id.as_deref() == Some(sid_commit_sub.as_str()) {
                                    let t = s.scene_rename_edit.text.trim().to_string();

                                    if !t.is_empty() {
                                        s.proto.rename_scene(&sid_commit_sub, &t);
                                        s.client.active_preset_dirty = true;
                                    }

                                    s.scene_rename_id = None;
                                }
                            }),
                    )
                    .child(
                        el().size(14.0, 14.0)
                            .center()
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                let t = s.scene_rename_edit.text.trim().to_string();

                                if !t.is_empty() {
                                    s.proto.rename_scene(&sid_commit, &t);
                                    s.client.active_preset_dirty = true;
                                }

                                s.scene_rename_id = None;
                            })
                            .child(icon_el(&s.assets, "ui-check", 9.0, theme.success())),
                    );
            } else {
                chip = chip.child(
                    text(sc.title.as_str())
                        .font(theme.ui_font(10.5, 700.0))
                        .color(if active { theme.accent() } else { theme.text_secondary() }),
                );
            }

            if can_remove {
                let sc_title_del = sc.title.clone();
                chip = chip.child(
                    el().size(14.0, 14.0)
                        .center()
                        .radius(7.0)
                        .hover_fill(set_alpha(theme.text(), 0.14))
                        .cursor(Cursor::Pointer)
                        .help(tr("common.removeScene"))
                        .on_press(move |s: &mut AppState| {
                            s.ask_confirm(
                                tr("common.removeScene"),
                                tr_args("effects.removeTheSceneFromThis", &[("title", &sc_title_del)]),
                                tr("common.remove"),
                                crate::app_state::ConfirmAction::DeleteScene(sid_remove.clone()),
                            );
                        })
                        .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_muted())),
                );
            }

            if idx < 4 {
                chip = crate::ui::widgets::with_midi_learn(
                    chip,
                    format!("scene.select{}", idx + 1),
                    tr_args("effects.scene", &[("idx", &(idx + 1)), ("title", &sc.title)]),
                );
            }

            if let Some((_, after)) = hover_ind {
                let bar = el().w(2.5).h(20.0).radius(1.5).fill(theme.accent());
                let wrapped = if after {
                    row().center_y().gap(3.0).child(chip).child(bar)
                } else {
                    row().center_y().gap(3.0).child(bar).child(chip)
                };
                chips = chips.child(wrapped);
            } else {
                chips = chips.child(chip);
            }
        }
    }

    let add_scene = el()
        .key("scene/add")
        .role("button")
        .focusable(true)
        .h(18.0)
        .min_w(18.0)
        .radius(9.0)
        .center()
        .help(tr("common.addScene"))
        .fill(set_alpha(theme.elevated(), 0.85))
        .border(1.0, Color::TRANSPARENT)
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.proto.add_scene(&s.client);
            s.client.active_preset_dirty = true;
        })
        .accepts_payload(|_s: &AppState, payload| payload.is::<SceneDrag>())
        .on_payload_drop_as::<AppState, SceneDrag>(move |s, drag, _pt, _tx| {
            s.scene_drag_hover = None;

            if scene_count > 1 && drag.from_index + 1 < scene_count {
                s.proto.move_scene(&drag.scene_id, scene_count - 1);
                s.client.active_preset_dirty = true;
            }
        })
        .child(if scene_count > 1 {
            icon_el(&s.assets, "ui-plus", 11.0, theme.text_secondary())
        } else {
            text(tr("common.scene2"))
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.text_secondary())
                .px(8.0)
        });
    chips = chips.child(add_scene);

    let wrap_btn = el()
        .key("chain/wrap-toggle")
        .size(24.0, 24.0)
        .radius(5.0)
        .center()
        .fill(Color::TRANSPARENT)
        .hover_fill(set_alpha(theme.text(), 0.08))
        .cursor(Cursor::Pointer)
        .help(if s.chain_wrap() {
            tr("effects.wrappedMultiRowChainClick")
        } else {
            tr("effects.singleRowChainClickTo")
        })
        .on_press(|s: &mut AppState| s.toggle_chain_wrap())
        .child(icon_el(
            &s.assets,
            "ui-wrap",
            14.0,
            if s.chain_wrap() {
                theme.text_secondary()
            } else {
                theme.text_muted()
            },
        ));

    row()
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .child(collapse_btn)
        .child(chips)
        .child(spacer())
        .child(wrap_btn)
}

pub(super) fn build_composite_edit_banner(s: &AppState, theme: &Theme) -> El {
    let ce = &s.client.ext.composite_edit;
    row()
        .w_full()
        .h(34.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(set_alpha(theme.accent(), 0.16))
        .border(1.0, set_alpha(theme.accent(), 0.5))
        .child(icon_el(&s.assets, "ui-effect", 13.0, theme.accent()))
        .child(
            text(tr_args(
                "effects.editingComposite",
                &[("name", &ce.name), ("dirty", &(if ce.dirty { " *" } else { "" }))],
            ))
            .font(theme.ui_font(11.5, 700.0))
            .color(theme.text())
            .truncate()
            .grow(1.0)
            .min_w(0.0),
        )
        .child(skinned_button(
            "comp-edit/props",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.properties")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                let cid = s.client.ext.composite_edit.composite_id.clone();
                crate::ui::designers::open_composite_editor_for_active(s, &cid);
            },
        ))
        .child(skinned_button(
            "comp-edit/save",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-save"),
            Some(tr("common.save")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                let cid = s.client.ext.composite_edit.composite_id.clone();
                let name = s.client.ext.composite_edit.name.trim().to_string();

                if !cid.is_empty() && !name.is_empty() {
                    let existing = s.client.ext.composites.iter().find(|c| c.id == cid).cloned();
                    let (cat, desc, tags, params, resources) = if let Some(c) = existing {
                        (c.category, c.description, c.tags, c.exposed_params, c.exposed_resources)
                    } else if s.composite_editor.id == cid {
                        let tags: Vec<String> = s
                            .composite_editor
                            .tags
                            .text
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();
                        (
                            s.composite_editor.category.clone(),
                            s.composite_editor.desc.text.trim().to_string(),
                            tags,
                            s.composite_editor.params.clone(),
                            s.composite_editor.resources.clone(),
                        )
                    } else {
                        let cat = s
                            .client
                            .active_preset
                            .as_ref()
                            .map(|p| p.category.clone())
                            .filter(|c| !c.is_empty())
                            .unwrap_or_else(|| "channel".to_string());
                        let desc = s
                            .client
                            .active_preset
                            .as_ref()
                            .map(|p| p.description.clone())
                            .unwrap_or_default();
                        let tags = s
                            .client
                            .active_preset
                            .as_ref()
                            .map(|p| p.tags.clone())
                            .unwrap_or_default();
                        (cat, desc, tags, Vec::new(), Vec::new())
                    };
                    s.proto
                        .save_active_as_composite(false, &cid, &name, &cat, &desc, &tags, &params, &resources);
                } else {
                    crate::ui::designers::open_composite_editor_for_active(s, &cid);
                }
            },
        ))
        .child(skinned_button(
            "comp-edit/save-as",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.saveAs")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                crate::ui::designers::open_composite_editor_for_active(s, "");
            },
        ))
        .child(skinned_button(
            "comp-edit/cancel",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.exitEdit")),
            None,
            24.0,
            10.0,
            false,
            |s| s.discard_edits_then(crate::app_state::ConfirmAction::ExitCompositeEdit),
        ))
}

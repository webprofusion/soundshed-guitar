use super::wide_bar::{wide_measured, wide_pill_btn_base, wide_stack_label};
use super::*;

pub(super) fn build_wide_centre(
    s: &AppState,
    theme: &Theme,
    meter_col_w: f32,
    outer_pad: f32,
    col_gap: f32,
    cell_gap: f32,
) -> El {
    // Centre: Preset Toolbar over Preset Selector
    let can_back = s.client.preset_trail_pos > 0;
    let can_fwd = s.client.preset_trail_pos + 1 < s.client.preset_trail.len();
    let sharing = s.client.ext.feature_enabled("toneSharing");
    let left_w = if s.control_bar_sides[0] > 1.0 {
        s.control_bar_sides[0]
    } else {
        meter_col_w + 67.0 + 57.0 + 59.0 + 3.0 * cell_gap
    };
    let right_w = if s.control_bar_sides[1] > 1.0 {
        s.control_bar_sides[1]
    } else {
        48.0 + 68.0 + 46.0 + 16.0 + meter_col_w + 2.0 * cell_gap
    };
    let room = (s.viewport[0] - 2.0 * (outer_pad + col_gap) - left_w - right_w).max(0.0);
    let toolbar_room = (room.min(800.0) - 16.0).max(0.0);
    let keys = PresetKeys::that_fit(toolbar_room, s.viewport[0], sharing);
    let tight = !(keys.labels || keys.essential_labels);
    let save_lbl = |label: &'static str| keys.labels.then_some(label);
    let essential_lbl = |label: &'static str| keys.essential_labels.then_some(label);
    let vdiv = || {
        keys.dividers
            .then(|| el().w(1.0).h(24.0).fill(set_alpha(theme.text(), 0.14)))
    };

    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory")
        && !s.client.ext.feature_enabled("factoryPresetArchives");

    let is_previewing = !s.client.ext.previewing_community_title.is_empty();
    let save_disabled = s.client.active_preset.is_none() || is_factory || is_previewing;
    let group1 = row()
        .center_y()
        .gap(keys.key_gap)
        .child(record_anchor(
            tb_btn(
                "tb/new",
                s,
                theme,
                Some("ui-new"),
                essential_lbl(tr_upper("common.new")),
                true,
                tight,
                TbLook::Tool(s.new_preset_menu_open),
                false,
                |s| {
                    let open = !s.new_preset_menu_open;
                    s.close_all_popovers();
                    s.new_preset_menu_open = open;
                },
            )
            .help(tr("presets.chooseANewPresetConfiguration")),
            "anchor/tb-new",
        ))
        .child(
            tb_btn(
                "tb/edit",
                s,
                theme,
                Some("ui-edit"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                save_disabled && !s.client.ext.composite_edit.active,
                |s| {
                    if s.client.ext.composite_edit.active {
                        let cid = s.client.ext.composite_edit.composite_id.clone();
                        crate::ui::designers::open_composite_editor_for_active(s, &cid);
                    } else {
                        open_save_modal(s, false);
                    }
                },
            )
            .help(if is_factory && !s.client.ext.composite_edit.active {
                tr("presets.cannotEditFactoryPresetsUse")
            } else {
                tr("presets.editPresetDetails")
            }),
        )
        .child(
            tb_btn(
                "tb/save",
                s,
                theme,
                Some("ui-save"),
                save_lbl(tr_upper("common.save")),
                false,
                tight,
                if (s.client.active_preset_dirty && !save_disabled)
                    || (s.client.ext.composite_edit.active && s.client.ext.composite_edit.dirty)
                {
                    TbLook::Unsaved
                } else {
                    TbLook::Tool(false)
                },
                save_disabled && !s.client.ext.composite_edit.active,
                |s| {
                    if s.client.ext.composite_edit.active {
                        let cid = s.client.ext.composite_edit.composite_id.clone();
                        let name = s.client.ext.composite_edit.name.trim().to_string();

                        if !cid.is_empty() && !name.is_empty() {
                            let cat = s.composite_editor.category.clone();
                            let desc = s.composite_editor.desc.text.trim().to_string();
                            s.proto.save_active_as_composite(
                                false,
                                &cid,
                                &name,
                                &cat,
                                &desc,
                                &[],
                                &s.composite_editor.params,
                                &s.composite_editor.resources,
                            );
                        } else {
                            crate::ui::designers::open_composite_editor_for_active(s, &cid);
                        }
                    } else if s.client.active_preset_created {
                        open_save_modal(s, false);
                    } else {
                        s.proto.save_preset(&s.client);
                    }
                },
            )
            .help(if is_factory && !s.client.ext.composite_edit.active {
                tr("presets.factoryPresetsCannotBeOverwritten")
            } else {
                tr("common.savePreset2")
            }),
        )
        .child(
            tb_btn(
                "tb/save-as",
                s,
                theme,
                Some("ui-save-as"),
                save_lbl(tr_upper("common.saveAs")),
                false,
                tight,
                if s.client.active_preset_dirty && save_disabled {
                    TbLook::Unsaved
                } else {
                    TbLook::Tool(false)
                },
                s.client.active_preset.is_none(),
                |s| open_save_modal(s, true),
            )
            .help(tr("presets.saveThisPresetAsA")),
        );

    let history_group = row()
        .center_y()
        .gap(keys.key_gap)
        .child(
            tb_btn(
                "tb/back",
                s,
                theme,
                Some("ui-undo"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                !can_back,
                |s| {
                    if s.client.preset_trail_pos > 0 {
                        let target = s.client.preset_trail_pos - 1;
                        s.request_preset_action(PendingPresetAction::TrailNav(target));
                    }
                },
            )
            .help(tr("presets.backToPreviouslyLoadedPreset")),
        )
        .child(
            tb_btn(
                "tb/fwd",
                s,
                theme,
                Some("ui-redo"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                !can_fwd,
                |s| {
                    if s.client.preset_trail_pos + 1 < s.client.preset_trail.len() {
                        let target = s.client.preset_trail_pos + 1;
                        s.request_preset_action(PendingPresetAction::TrailNav(target));
                    }
                },
            )
            .help(tr("presets.forwardToNextLoadedPreset")),
        );

    let toolbar = row()
        .h(28.0)
        .center_y()
        .gap(keys.group_gap)
        .child(group1)
        .children(vdiv())
        .child(
            tb_btn(
                "tb/random",
                s,
                theme,
                Some("ui-random"),
                None,
                false,
                tight,
                TbLook::Tool(false),
                false,
                |s| s.request_preset_action(PendingPresetAction::RandomPreset),
            )
            .help(tr("presets.loadARandomPreset")),
        )
        .children(vdiv())
        .child(history_group)
        .children(vdiv())
        .children(sharing.then(|| {
            tb_btn(
                "tb/publish",
                s,
                theme,
                Some("ui-share"),
                essential_lbl(tr_upper("common.publish")),
                false,
                tight,
                TbLook::Share,
                false,
                |s| {
                    s.close_all_popovers();
                    open_publish(s);
                },
            )
            .help(publish_hint(s))
        }))
        .children(vdiv().filter(|_| sharing))
        .child(record_anchor(
            tb_btn(
                "tb/more",
                s,
                theme,
                Some("ui-more"),
                None,
                true,
                tight,
                TbLook::Tool(s.preset_extra_menu_open),
                false,
                |s| {
                    let open = !s.preset_extra_menu_open;
                    s.close_all_popovers();
                    s.preset_extra_menu_open = open;
                },
            )
            .help(tr("presets.extraPresetFunctions")),
            "anchor/tb-more",
        ));

    let selector_row = row()
        .w_full()
        .h(36.0)
        .center_y()
        .gap(6.0)
        .child(with_midi_learn(
            skinned_button(
                "sel/prev",
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some("ui-prev"),
                None,
                Some(28.0),
                28.0,
                20.0,
                false,
                |s| s.request_preset_action(PendingPresetAction::StepPreset(-1)),
            )
            .help(tr("common.previousPreset")),
            "preset.previous".to_string(),
            tr("common.previousPreset").to_string(),
        ))
        .child(
            build_preset_pill(s, theme, 36.0, room.min(800.0) - 84.0 >= BADGE_ROOM)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(with_midi_learn(
            skinned_button(
                "sel/next",
                theme,
                &s.assets,
                ButtonLook::Soft,
                Some("ui-next"),
                None,
                Some(28.0),
                28.0,
                20.0,
                false,
                |s| s.request_preset_action(PendingPresetAction::StepPreset(1)),
            )
            .help(tr("common.nextPreset")),
            "preset.next".to_string(),
            tr("common.nextPreset").to_string(),
        ));

    let mut centre = col()
        .grow(1.0)
        .min_w(320.0)
        .max_w(800.0)
        .px(8.0)
        .pt(6.0)
        .pb(6.0)
        .items_center()
        .gap(14.0)
        .child(toolbar)
        .child(selector_row);

    if !s.client.ext.previewing_community_title.is_empty() {
        centre = centre.child(build_community_preview_banner(s, theme, "wide"));
    } else if s.client.ext.preset_archive_session.active {
        let pas = &s.client.ext.preset_archive_session;
        centre = centre.child(
            row()
                .w_full()
                .px(8.0)
                .py(3.0)
                .gap(8.0)
                .center_y()
                .radius(theme.corner(5.0))
                .fill(set_alpha(theme.warning(), 0.15))
                .border(1.0, set_alpha(theme.warning(), 0.45))
                .child(
                    text(tr_args(
                        "app.archiveSessionPresets",
                        &[("archiveName", &pas.archive_name), ("presetCount", &pas.preset_count)],
                    ))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.warning())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(skinned_button(
                    "ctrl/end-arch",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.exitArchive")),
                    None,
                    20.0,
                    9.0,
                    false,
                    |s| {
                        s.proto.end_preset_archive_session();
                    },
                )),
        );
    }

    centre
}

pub(super) fn build_wide_right_group(
    s: &AppState,
    theme: &Theme,
    gc: &crate::model::GlobalChainConfig,
    meter_col_w: f32,
    cell_gap: f32,
) -> El {
    let stack_label = |label: &str| wide_stack_label(theme, label);
    let pill_btn_base = |key: &str, w: f32, h: f32, active: bool, active_col: Color| {
        wide_pill_btn_base(theme, key, w, h, active, active_col)
    };
    let measured = wide_measured;
    // Right global group: EQ + DOUBLER + (OUT + 16 px + Output meter & mute)
    let eq_lit = gc.eq_enabled || s.global_eq_open;
    let eq_skin_key = if eq_lit && theme.skin.keys.on.drawn {
        Some((&theme.skin.keys.on, &theme.skin.backdrops.key_on))
    } else if super::tool_key_has_box(theme) {
        Some((&theme.skin.keys.tool, &theme.skin.backdrops.key_tool))
    } else {
        None
    };
    let eq_radius = if let Some((ks, _)) = eq_skin_key {
        ks.box_.radius.min(6.0)
    } else if theme.skin.keys.plain.drawn {
        theme.skin.keys.plain.box_.radius.min(6.0)
    } else {
        6.0
    };
    let mut eq_btn = el()
        .key("ctrl/eq-edit")
        .role("button")
        .focusable(true)
        .size(48.0, 48.0)
        .center();

    let eq_icon_col = if let Some((ks, bd)) = eq_skin_key {
        eq_btn = apply_control_box(eq_btn, &ks.box_, Some(eq_radius));

        if ks.wall > 0.0 && visible(ks.wall_bottom) {
            eq_btn = eq_btn.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(ks.wall.min(4.0))
                    .radius(eq_radius)
                    .gradient(argb(ks.wall_top), argb(ks.wall_bottom)),
            );

            if ks.wall_edge > 0.0 && visible(ks.wall_edge_colour) {
                eq_btn = eq_btn.child(
                    el().pin(Some(0.0), None, Some(0.0), Some(ks.wall.min(4.0)))
                        .h(ks.wall_edge.min(1.5))
                        .fill(argb(ks.wall_edge_colour)),
                );
            }
        }

        for layer in backdrop_layers(bd, eq_radius, |rel| s.assets.image(rel)) {
            eq_btn = eq_btn.child(layer);
        }

        eq_btn = eq_btn.hover_brightness(1.06);

        if eq_lit {
            theme.accent()
        } else if visible(ks.ink) {
            argb(ks.ink)
        } else {
            theme.text_muted()
        }
    } else {
        eq_btn = eq_btn
            .radius(eq_radius)
            .fill(set_alpha(theme.text(), if eq_lit { 0.12 } else { 0.05 }))
            .border(
                1.0,
                if s.global_eq_open {
                    theme.accent()
                } else {
                    theme.border()
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.12));

        if eq_lit { theme.accent() } else { theme.text_muted() }
    };

    eq_btn = eq_btn
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.global_eq_open;
            s.close_all_popovers();
            s.global_eq_open = open;

            if open {
                s.proto.watch_spectrum("post", "global_eq");
                s.last_spectrum_watch_key = "post::global_eq".to_string();
            }
        })
        .help(tr("common.eq"))
        .child(icon_el(&s.assets, "ui-eq-bars", 18.0, eq_icon_col));

    if gc.eq_enabled {
        eq_btn = eq_btn.shadow(0.0, 8.0, set_alpha(theme.accent(), 0.65));
    }

    let eq_cell = col()
        .w(48.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.eq")))
                .child(mini_toggle_switch("ctrl/eq-on", theme, gc.eq_enabled, |s| {
                    s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
                    let on = s.client.global_chain.eq_enabled;
                    s.proto.set_global_chain_param("eq.enabled", json!(on));
                })),
        )
        .child(eq_btn);

    let doubler_cell = col()
        .min_w(68.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.doubler")))
                .child(mini_toggle_switch("ctrl/doubler-on", theme, gc.doubler_enabled, |s| {
                    s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
                    let on = s.client.global_chain.doubler_enabled;
                    s.proto.set_global_chain_param("doubler.enabled", json!(on));
                })),
        )
        .child(control_bar_knob_editable(
            s,
            "ctrl/doubler-delay",
            theme,
            ((gc.doubler_delay_ms - 0.5) / 49.5).clamp(0.0, 1.0) as f32,
            ((6.0 - 0.5) / 49.5) as f32,
            tr("common.doubler"),
            &format!("{:.2} ms", gc.doubler_delay_ms),
            format!("{:.2}", gc.doubler_delay_ms),
            None,
            !gc.doubler_enabled,
            None,
            |s, norm| {
                let ms = (0.5 + (norm as f64) * 49.5).clamp(0.5, 50.0);
                s.client.global_chain.doubler_delay_ms = ms;
                s.proto.set_global_chain_param("doubler.delay", json!(ms));
            },
            |s, v| {
                let ms = v.clamp(0.5, 50.0);
                s.client.global_chain.doubler_delay_ms = ms;
                s.proto.set_global_chain_param("doubler.delay", json!(ms));
            },
        ));

    let out_knob = col()
        .min_w(46.0)
        .items_center()
        .gap(8.0)
        .child(row().h(22.0).center().child(stack_label(tr("common.out"))))
        .child(with_midi_learn(
            control_bar_knob_editable(
                s,
                "ctrl/out-gain",
                theme,
                ((gc.output_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                0.5,
                tr("common.out"),
                &fmt_signed_db(gc.output_gain_db),
                format!("{:.1}", gc.output_gain_db),
                Some(46.0),
                false,
                None,
                |s, norm| {
                    let db = ((norm as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                    s.client.global_chain.output_gain_db = db;
                    s.proto.set_global_chain_param("output.gain", json!(db));
                },
                |s, v| {
                    let db = v.clamp(-12.0, 12.0);
                    s.client.global_chain.output_gain_db = db;
                    s.proto.set_global_chain_param("output.gain", json!(db));
                },
            ),
            "global.outputTrim".to_string(),
            tr("effects.outputLevel").to_string(),
        ));

    let mute_coral = argb(0xFFF08A65);
    let out_mute_btn = pill_btn_base("ctrl/mute", 18.0, 14.0, s.client.output_muted, mute_coral)
        .help(if s.client.output_muted {
            tr("common.unmuteOutput")
        } else {
            tr("common.muteOutput")
        })
        .on_press(|s: &mut AppState| {
            let m = !s.client.output_muted;
            s.proto.set_output_muted(&mut s.client, m);
        })
        .child(icon_el(
            &s.assets,
            if s.client.output_muted {
                "ui-out-muted"
            } else {
                "ui-out-speaker"
            },
            10.0,
            if s.client.output_muted {
                mute_coral
            } else {
                theme.text_secondary()
            },
        ));

    let out_status_btn = record_anchor(
        pill_btn_base(
            "ctrl/out-status",
            18.0,
            10.0,
            s.output_status_flyout_open,
            theme.accent(),
        )
        .help(tr("audio.outputDspStatus"))
        .on_press(|s: &mut AppState| {
            let open = !s.output_status_flyout_open;
            s.close_all_popovers();
            s.output_status_flyout_open = open;

            if open && output_status_shows_loudness(&output_status_shown_items(s)) {
                s.proto.watch_loudness("output", "");
            }
        })
        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_secondary())),
        "anchor/out-status",
    );

    let out_meter = col()
        .w(meter_col_w)
        .mt(2.0)
        .items_center()
        .gap(4.0)
        .child(meter_readout("ctrl/out-readout", theme, s, |t| t.output, meter_col_w))
        .child(level_meter("ctrl/out-meter", theme, s, |t| t.output, 54.0))
        .child(col().items_center().gap(2.0).child(out_mute_btn).child(out_status_btn));

    let out_pair = row().items_start().gap(16.0).child(out_knob).child(out_meter);

    row()
        .items_start()
        .gap(cell_gap)
        .on_layout_tx(measured(1))
        .child(eq_cell)
        .child(doubler_cell)
        .child(out_pair)
}

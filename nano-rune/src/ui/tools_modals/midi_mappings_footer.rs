use super::midi::*;
use super::*;
use crate::app_config;

#[allow(clippy::too_many_arguments)]
pub(super) fn build_midi_mappings_footer(
    s: &AppState,
    theme: &Theme,
    auto: &crate::model_ext::AutomationState,
    sysex_disp: bool,
    send_pc: bool,
    pc_ch: i64,
    bank_sel_mode: &str,
    list: El,
) -> El {
    let checkbox_row = |key: &'static str,
                        checked: bool,
                        label: &'static str,
                        tip: &'static str,
                        on_toggle: Box<dyn Fn(&mut AppState)>| {
        row()
            .key(key)
            .role("checkbox")
            .focusable(true)
            .w_full()
            .gap(8.0)
            .center_y()
            .cursor(Cursor::Pointer)
            .help(tip)
            .on_press(move |s: &mut AppState| on_toggle(s))
            .child(
                el().size(15.0, 15.0)
                    .radius(3.5)
                    .center()
                    .fill(if checked { theme.accent() } else { theme.input() })
                    .border(
                        1.5,
                        if checked {
                            theme.accent()
                        } else {
                            set_alpha(theme.modal_text(), 0.55)
                        },
                    )
                    .child(if checked {
                        icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                    } else {
                        el()
                    }),
            )
            .child(
                text(label)
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.modal_text())
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            )
    };

    let ch_items: Vec<DropdownItem> = (1..=16)
        .map(|c| DropdownItem::new(format!("{c}"), c == pc_ch))
        .collect();
    let bank_opts: [(&str, &str); 4] = [
        ("msbLsb", tr("midi.cc0Cc32")),
        ("msb", tr("midi.cc0Only")),
        ("lsb", tr("midi.cc32Only")),
        ("none", tr("midi.dontSend")),
    ];
    let bank_label = bank_opts
        .iter()
        .find(|(v, _)| bank_sel_mode.eq_ignore_ascii_case(v))
        .map(|(_, l)| *l)
        .unwrap_or(tr("midi.cc0Cc32"));
    let bank_items: Vec<DropdownItem> = bank_opts
        .iter()
        .map(|(v, l)| DropdownItem::new(*l, bank_sel_mode.eq_ignore_ascii_case(v)))
        .collect();

    let mut pc_fields = row()
        .pl(23.0)
        .gap(14.0)
        .center_y()
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    text(tr("midi.channel"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(if send_pc {
                            theme.modal_text_secondary()
                        } else {
                            theme.modal_text_muted()
                        }),
                )
                .child(if send_pc {
                    dropdown(
                        "midi/pc-ch",
                        s,
                        theme,
                        &format!("{pc_ch}"),
                        Some(64.0),
                        26.0,
                        ch_items,
                        |s, idx| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::MIDI_SETLIST_OUT_CHANNEL,
                                json!((idx as i64 + 1).clamp(1, 16)),
                            );
                        },
                    )
                } else {
                    row()
                        .w(64.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text(format!("{pc_ch}"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_muted())
                                .grow(1.0),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.modal_text_muted()))
                }),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .help(tr("midi.howTheSetlistsBankNumber"))
                .child(
                    text(tr("midi.bankSelect"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(if send_pc {
                            theme.modal_text_secondary()
                        } else {
                            theme.modal_text_muted()
                        }),
                )
                .child(if send_pc {
                    dropdown(
                        "midi/pc-bs",
                        s,
                        theme,
                        bank_label,
                        Some(126.0),
                        26.0,
                        bank_items,
                        move |s, idx| {
                            if let Some((val, _)) = bank_opts.get(idx) {
                                s.proto.set_app_setting(
                                    &mut s.client,
                                    app_config::MIDI_SETLIST_OUT_BANK_SELECT,
                                    json!(*val),
                                );
                            }
                        },
                    )
                } else {
                    row()
                        .w(126.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text(bank_label)
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_muted())
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.modal_text_muted()))
                }),
        );

    if !send_pc {
        pc_fields = pc_fields.opacity(0.68);
    }

    let custom_count = auto.slots.iter().filter(|sl| !sl.is_default).count();
    let slots_full = custom_count >= MAX_AUTOMATION_SLOTS;
    let add_slot = row()
        .gap(8.0)
        .center_y()
        .child(
            text(tr_args(
                "midi.customSlots",
                &[("count", &custom_count), ("maxCustomSlots", &MAX_AUTOMATION_SLOTS)],
            ))
            .font(theme.ui_font(10.0, 600.0))
            .color(if slots_full {
                theme.warning()
            } else {
                theme.modal_text_muted()
            }),
        )
        .child(skinned_button(
            "midi/add-slot",
            theme,
            &s.assets,
            if s.midi_add_target_open {
                ButtonLook::Active
            } else {
                ButtonLook::Primary
            },
            Some("ui-plus"),
            Some(if s.midi_add_target_open {
                tr("app.closePicker")
            } else {
                tr("app.addMapping")
            }),
            None,
            26.0,
            10.5,
            slots_full && !s.midi_add_target_open,
            |s| {
                s.midi_add_target_open = !s.midi_add_target_open;

                if s.midi_add_target_open {
                    s.midi_add_target_search = crate::text_field::TextEdit::new("");

                    if s.client.ext.automation.registry.is_empty() {
                        s.proto.get_automation();
                    }
                }
            },
        ));
    let pc_fields = if s.is_narrow() {
        col()
            .w_full()
            .gap(8.0)
            .child(pc_fields.flex_wrap())
            .child(row().w_full().justify_end().child(add_slot))
    } else {
        row()
            .w_full()
            .center_y()
            .gap(10.0)
            .child(pc_fields)
            .child(spacer())
            .child(add_slot)
    };

    let settings_bar = col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(8.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(checkbox_row(
            "midi/sysex",
            sysex_disp,
            tr("midi.showThePresetNameOn"),
            tr("midi.sentAsSysexWheneverThe"),
            Box::new(move |s| {
                s.proto.set_app_setting(
                    &mut s.client,
                    app_config::MIDI_CONTROLLER_DISPLAY_PRESET_NAME,
                    json!(!sysex_disp),
                );
            }),
        ))
        .child(checkbox_row(
            "midi/pc",
            send_pc,
            tr("midi.sendAProgramChangeTo"),
            tr("app.aSetlistSendsItsBank"),
            Box::new(move |s| {
                s.proto
                    .set_app_setting(&mut s.client, app_config::MIDI_SETLIST_OUT_ENABLED, json!(!send_pc));
            }),
        ))
        .child(pc_fields);

    // Too low a window for the slots to scroll under what is over them: all of it scrolls.
    let low = s.viewport[1] < 700.0 || (s.midi_add_target_open && s.viewport[1] < 900.0 && s.is_narrow());
    let mut out_col = col().w_full().gap(8.0).child(settings_bar).child(
        text(tr("midi.mapAutomationSlotsToMidi"))
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.modal_text_muted())
            .w_full()
            .wrap(),
    );

    // Searchable General Target Picker (Registry targets + Active Preset nodes & parameters)
    if s.midi_add_target_open {
        let q = s.midi_add_target_search.text.trim().to_lowercase();
        let is_preset_scope = s.midi_add_target_scope == "preset";
        let active_pid = s.client.active_preset_id.clone();

        // Collect candidate targets: (group, label, address, node_selector)
        let mut targets: Vec<(String, String, String, String)> = Vec::new();

        if !auto.registry.is_empty() {
            for r in &auto.registry {
                let grp = r.address.split('.').next().unwrap_or("global").to_uppercase();
                targets.push((grp, r.label.clone(), r.address.clone(), String::new()));
            }
        } else {
            for (grp, lbl, addr) in [
                (tr_upper("midi.global"), tr("presets.inputTrim"), "global.inputTrim"),
                (tr_upper("midi.global"), tr("presets.outputTrim"), "global.outputTrim"),
                (tr_upper("midi.global"), tr("app.tunerToggle"), "global.tuner"),
                (
                    tr_upper("common.preset"),
                    tr("common.previousPreset"),
                    "preset.previous",
                ),
                (tr_upper("common.preset"), tr("common.nextPreset"), "preset.next"),
                (tr_upper("app.scene"), tr("app.selectScene1"), "scene.select1"),
                (tr_upper("app.scene"), tr("app.selectScene2"), "scene.select2"),
                (tr_upper("app.scene"), tr("app.selectScene3"), "scene.select3"),
                (tr_upper("app.scene"), tr("app.selectScene4"), "scene.select4"),
                (tr_upper("common.setlist"), tr("app.setlistPad1"), "setlist.preset1"),
                (tr_upper("common.setlist"), tr("app.setlistPad2"), "setlist.preset2"),
                (tr_upper("common.setlist"), tr("app.setlistPad3"), "setlist.preset3"),
                (tr_upper("common.setlist"), tr("app.setlistPad4"), "setlist.preset4"),
                (tr_upper("common.setlist"), tr("app.setlistBankUp"), "setlist.bankUp"),
                (
                    tr_upper("common.setlist"),
                    tr("app.setlistBankDown"),
                    "setlist.bankDown",
                ),
                (tr_upper("app.looper"), tr("app.looperRecPlayDub"), "looper.recPlayDub"),
                (tr_upper("app.looper"), tr("app.looperStop"), "looper.stop"),
                (tr_upper("app.looper"), tr("app.looperUndo"), "looper.undo"),
                (tr_upper("app.looper"), tr("app.looperClear"), "looper.clear"),
            ] {
                targets.push((grp.to_string(), lbl.to_string(), addr.to_string(), String::new()));
            }
        }

        if let Some(preset) = &s.client.active_preset {
            for n in &preset.graph.nodes {
                if n.id == crate::model::INPUT_NODE_ID {
                    targets.push((
                        tr_upper("app.chain").into(),
                        tr("app.inputGain").into(),
                        "node.input.gainDb".into(),
                        String::new(),
                    ));
                    continue;
                }

                if n.id == crate::model::OUTPUT_NODE_ID {
                    targets.push((
                        tr_upper("app.chain").into(),
                        tr("app.outputGain").into(),
                        "node.output.gainDb".into(),
                        String::new(),
                    ));
                    continue;
                }

                let disp = s.client.node_display_name(n);
                let sel = format!("id:{}", n.id);
                targets.push((
                    tr_upper("common.effect").into(),
                    tr_args("app.bypassEnabled", &[("disp", &disp)]),
                    format!("node.{}.enabled", n.node_type),
                    sel.clone(),
                ));

                if let Some(et) = s.client.find_effect_type(&n.node_type) {
                    for p in &et.parameters {
                        targets.push((
                            tr_upper("app.param").into(),
                            format!("{disp} · {}", p.name),
                            format!("node.{}.{}", n.node_type, p.key),
                            sel.clone(),
                        ));
                    }
                }
            }
        }

        let mut pick_list = col().w_full().gap(3.0);
        let mut shown = 0usize;

        for (grp, lbl, addr, sel) in targets {
            if !q.is_empty()
                && !lbl.to_lowercase().contains(&q)
                && !addr.to_lowercase().contains(&q)
                && !grp.to_lowercase().contains(&q)
            {
                continue;
            }

            shown += 1;

            if shown > 80 {
                break;
            }

            let addr_c = addr.clone();
            let sel_c = sel.clone();
            let lbl_c = lbl.clone();
            let pid_c = if is_preset_scope {
                active_pid.clone()
            } else {
                String::new()
            };
            pick_list = pick_list.child(
                row()
                    .key(format!("midi/pick/{addr}/{sel}/{shown}"))
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(8.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .hover_fill(theme.accent_tint())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if let Some(sid) = find_or_create_slot_for_target(s, &addr_c, &sel_c, &pid_c, &lbl_c) {
                            s.client.ext.automation.midi_learn_slot_id = sid.clone();
                            s.proto.send("armMidiLearn", json!({ "slotId": sid }));
                            s.midi_add_target_open = false;
                            s.client
                                .set_toast(tr_args("app.addedMoveAMidiController", &[("lblC", &lbl_c)]));
                        }
                    })
                    .child(
                        el().px(5.0)
                            .py(1.0)
                            .radius(3.0)
                            .fill(set_alpha(theme.accent(), 0.16))
                            .child(text(grp).font(theme.ui_font(8.5, 700.0)).color(theme.accent())),
                    )
                    .child(
                        text(lbl)
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.modal_text())
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(
                        text(addr)
                            .font(theme.ui_font(9.5, 400.0))
                            .color(theme.modal_text_muted())
                            .truncate(),
                    ),
            );
        }

        if shown == 0 {
            pick_list = pick_list.child(
                text(tr("app.noMatchingAutomationTargets"))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.modal_text_muted())
                    .py(12.0),
            );
        }

        out_col = out_col.child(
            col()
                .w_full()
                .h(196.0)
                .padding(8.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.accent())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(
                            row()
                                .grow(1.0)
                                .h(24.0)
                                .px(8.0)
                                .center_y()
                                .radius(5.0)
                                .fill(theme.input())
                                .border(1.0, theme.modal_border())
                                .child(
                                    text_input(&s.midi_add_target_search, theme.ui_font(11.0, 400.0))
                                        .single_line()
                                        .label(tr("app.searchTargets"))
                                        .placeholder(tr("app.searchGlobalLooperSetlistOr"), theme.modal_text_muted())
                                        .color(theme.modal_text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.midi_add_target_search),
                                ),
                        )
                        .child(skinned_button(
                            "midi/sc-glob",
                            theme,
                            &s.assets,
                            if !is_preset_scope {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("midi.global")),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.midi_add_target_scope = "global".to_string();
                            },
                        ))
                        .child(skinned_button(
                            "midi/sc-pre",
                            theme,
                            &s.assets,
                            if is_preset_scope {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("app.perPreset")),
                            None,
                            24.0,
                            10.0,
                            active_pid.is_empty(),
                            |s| {
                                s.midi_add_target_scope = "preset".to_string();
                            },
                        )),
                )
                .child(
                    col()
                        .key("midi/pick-scroll")
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(pick_list),
                ),
        );
    }

    let scroller = |k: &'static str, inner: El| {
        col()
            .key(k)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(inner)
    };

    if low {
        scroller("midi/map-scroll-low", out_col.child(list))
    } else {
        out_col.grow(1.0).min_h(0.0).child(scroller("midi/map-scroll", list))
    }
}

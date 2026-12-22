use super::midi::*;
use super::*;
use crate::app_config;

pub(super) fn build_midi_mappings_tab(s: &AppState, theme: &Theme, auto: &crate::model_ext::AutomationState) -> El {
    let sysex_disp = s
        .client
        .ext
        .setting_bool(app_config::MIDI_CONTROLLER_DISPLAY_PRESET_NAME, true);
    let send_pc = s.client.ext.setting_bool(app_config::MIDI_SETLIST_OUT_ENABLED, false);
    let pc_ch = (s
        .client
        .ext
        .setting_f64(app_config::MIDI_SETLIST_OUT_CHANNEL, 1.0)
        .round() as i64)
        .clamp(1, 16);
    // 4-way string enum matching WebView/C++ ("msbLsb" | "msb" | "lsb" | "none")
    let bank_sel_mode = s
        .client
        .ext
        .setting_str(app_config::MIDI_SETLIST_OUT_BANK_SELECT, "msbLsb");

    let mut list = col().w_full().gap(4.0);

    if auto.slots.is_empty() {
        list = list.child(
            el().w_full().py(28.0).center().child(
                text(tr("app.noMidiAutomationMappingsYet"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text_muted()),
            ),
        );
    } else {
        // Group slots cleanly into Default, Custom Global, and Per-Preset sections
        let groups: [(&str, Vec<&crate::model_ext::AutomationSlot>); 3] = [
            (
                tr_upper("midi.defaultSlots"),
                auto.slots.iter().filter(|sl| sl.is_default).collect(),
            ),
            (
                tr("app.customGlobalSlots"),
                auto.slots
                    .iter()
                    .filter(|sl| !sl.is_default && sl.preset_id.is_empty())
                    .collect(),
            ),
            (
                tr("app.perPresetSlots"),
                auto.slots
                    .iter()
                    .filter(|sl| !sl.is_default && !sl.preset_id.is_empty())
                    .collect(),
            ),
        ];

        for (grp_title, grp_slots) in groups {
            if grp_slots.is_empty() {
                continue;
            }

            list = list.child(
                text(format!("{grp_title} ({})", grp_slots.len()))
                    .font(theme.ui_font(8.5, 700.0).tracking(0.8))
                    .color(theme.modal_text_muted())
                    .pt(4.0),
            );

            for slot in grp_slots {
                let sid1 = slot.slot_id.clone();
                let sid2 = slot.slot_id.clone();
                let sid_clr = slot.slot_id.clone();
                let sid_mode = slot.slot_id.clone();
                let sid_test = slot.slot_id.clone();
                let lbl_mode = slot.label.clone();
                let addr_mode = slot.address.clone();
                let sel_mode = slot.node_selector.clone();
                let pid_mode = slot.preset_id.clone();
                let lbl_clr = slot.label.clone();
                let addr_clr = slot.address.clone();
                let sel_clr = slot.node_selector.clone();
                let pid_clr = slot.preset_id.clone();
                let cur_mode = slot.midi_mode;
                let ev_type = slot.midi_event_type;
                let ev_ch = slot.midi_channel;
                let ev_cc = slot.midi_controller;
                let has_midi = !slot.midi_desc.is_empty();
                let next_test_val = if slot.value > 0.5 { 0.0 } else { 1.0 };
                let learning = auto.midi_learn_slot_id == slot.slot_id;
                let scope_badge = if slot.is_default {
                    tr("common.default").to_string()
                } else if slot.preset_id.is_empty() {
                    tr("midi.global").to_string()
                } else {
                    s.client
                        .find_preset_summary(&slot.preset_id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| tr("common.preset").to_string())
                };

                let mut srow = row()
                    .key(format!("midi/slot/{}", slot.slot_id))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, if learning { theme.accent() } else { theme.modal_border() })
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                row()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        text(slot.label.as_str())
                                            .font(theme.ui_font(11.5, 600.0))
                                            .color(theme.modal_text())
                                            .truncate(),
                                    )
                                    .child(
                                        el().px(4.0)
                                            .py(1.0)
                                            .radius(3.0)
                                            .fill(set_alpha(theme.modal_text(), 0.08))
                                            .child(
                                                text(scope_badge)
                                                    .font(theme.ui_font(8.5, 700.0))
                                                    .color(theme.modal_text_muted())
                                                    .truncate()
                                                    .max_w(120.0),
                                            ),
                                    ),
                            )
                            .child(
                                text(slot.address.as_str())
                                    .font(theme.ui_font(9.5, 400.0))
                                    .color(theme.modal_text_muted())
                                    .truncate(),
                            ),
                    )
                    .child(
                        text(if slot.midi_desc.is_empty() {
                            tr("app.unmapped")
                        } else {
                            slot.midi_desc.as_str()
                        })
                        .font(theme.ui_font(10.5, 600.0))
                        .color(if slot.midi_desc.is_empty() {
                            theme.modal_text_muted()
                        } else {
                            theme.accent()
                        }),
                    );

                if has_midi {
                    let mode_opts = [
                        tr("midi.absolute"),
                        tr("midi.relative"),
                        tr("common.toggle"),
                        tr("midi.pickup"),
                    ];
                    srow = srow
                        .child(dropdown(
                            &format!("midi/mode/{}", slot.slot_id),
                            s,
                            theme,
                            midi_mode_label(cur_mode),
                            Some(82.0),
                            24.0,
                            mode_opts
                                .iter()
                                .enumerate()
                                .map(|(i, l)| DropdownItem::new(*l, cur_mode == i as i32))
                                .collect(),
                            move |s, next_m| {
                                let mut payload = json!({
                                    "slotId": sid_mode,
                                    "label": lbl_mode,
                                    "address": addr_mode,
                                    "midiMap": {
                                        "eventType": ev_type,
                                        "channel": ev_ch,
                                        "controller": ev_cc,
                                        "mode": next_m as i32,
                                    },
                                });

                                if !sel_mode.is_empty() {
                                    payload["nodeSelector"] = json!(sel_mode);
                                }

                                if !pid_mode.is_empty() {
                                    payload["presetId"] = json!(pid_mode);
                                }

                                s.proto.send("setAutomationSlot", payload);
                            },
                        ))
                        .child(
                            skinned_button(
                                &format!("midi/clrm/{}", slot.slot_id),
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                Some("ui-close"),
                                None,
                                Some(22.0),
                                22.0,
                                9.5,
                                false,
                                move |s| {
                                    let mut payload = json!({
                                        "slotId": sid_clr,
                                        "label": lbl_clr,
                                        "address": addr_clr,
                                        "midiMap": serde_json::Value::Null,
                                    });

                                    if !sel_clr.is_empty() {
                                        payload["nodeSelector"] = json!(sel_clr);
                                    }

                                    if !pid_clr.is_empty() {
                                        payload["presetId"] = json!(pid_clr);
                                    }

                                    s.proto.send("setAutomationSlot", payload);
                                },
                            )
                            .help(tr("app.clearMidiBindingKeepSlot")),
                        );
                }

                let is_trigger_slot = {
                    let a = slot.address.as_str();
                    a.starts_with("preset.")
                        || a.starts_with("setlist.")
                        || a.starts_with("looper.")
                        || a.starts_with("scene.")
                        || a == "global.tuner"
                        || a == "global.metronome"
                        || a.ends_with(".bypass")
                        || a.ends_with(".enabled")
                };
                srow = srow
                    .child(skinned_button(
                        &format!("midi/learn/{}", slot.slot_id),
                        theme,
                        &s.assets,
                        if learning {
                            ButtonLook::Primary
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(if learning {
                            tr("midi.listening")
                        } else {
                            tr("common.learn")
                        }),
                        None,
                        24.0,
                        10.0,
                        false,
                        {
                            let mode_keep = slot.midi_mode;
                            move |s| {
                                if s.client.ext.automation.midi_learn_slot_id == sid1 {
                                    s.client.ext.automation.midi_learn_slot_id.clear();
                                    s.proto.cancel_midi_learn();
                                } else {
                                    s.client.ext.automation.midi_learn_slot_id = sid1.clone();
                                    s.proto
                                        .send("armMidiLearn", json!({ "slotId": sid1, "mode": mode_keep }));
                                }
                            }
                        },
                    ))
                    .children(is_trigger_slot.then(|| {
                        skinned_button(
                            &format!("midi/test/{}", slot.slot_id),
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(tr("common.test")),
                            None,
                            24.0,
                            9.5,
                            false,
                            move |s| {
                                s.proto.send(
                                    "setAutomationValue",
                                    json!({
                                        "slotId": sid_test,
                                        "value": next_test_val,
                                        "toggle": true,
                                        "source": "ui"
                                    }),
                                );
                            },
                        )
                    }));

                if !slot.is_default && slot.preset_id.is_empty() {
                    let sid_ed = slot.slot_id.clone();
                    let lbl_ed = slot.label.clone();
                    let addr_ed = slot.address.clone();
                    let is_editing = s.midi_edit_slot_id.as_deref() == Some(slot.slot_id.as_str());
                    srow = srow.child(
                        skinned_button(
                            &format!("midi/ed/{}", slot.slot_id),
                            theme,
                            &s.assets,
                            if is_editing {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Tool
                            },
                            Some("ui-pencil"),
                            None,
                            Some(24.0),
                            24.0,
                            11.0,
                            false,
                            move |s| {
                                if s.midi_edit_slot_id.as_deref() == Some(sid_ed.as_str()) {
                                    s.midi_edit_slot_id = None;
                                } else {
                                    s.midi_edit_slot_id = Some(sid_ed.clone());
                                    s.midi_edit_label = crate::text_field::TextEdit::new(&lbl_ed);
                                    s.midi_edit_address = crate::text_field::TextEdit::new(&addr_ed);
                                }
                            },
                        )
                        .help(tr("app.editTargetAddressLabel")),
                    );
                }

                if !slot.is_default {
                    let lbl_del = slot.label.clone();
                    srow = srow.child(
                        skinned_button(
                            &format!("midi/rm/{}", slot.slot_id),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-trash"),
                            None,
                            Some(24.0),
                            24.0,
                            12.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("app.deleteAutomationSlot"),
                                    tr_args("common.deleteThisCannotBeUndone", &[("riffTitle", &lbl_del)]),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteMidiSlot(sid2.clone()),
                                );
                            },
                        )
                        .help(tr("app.deleteAutomationSlot")),
                    );
                }

                list = list.child(srow);

                if !slot.is_default
                    && slot.preset_id.is_empty()
                    && s.midi_edit_slot_id.as_deref() == Some(slot.slot_id.as_str())
                {
                    let sid_sv = slot.slot_id.clone();
                    let sel_sv = slot.node_selector.clone();
                    let pid_sv = slot.preset_id.clone();
                    let has_m_sv = has_midi;
                    list = list.child(
                        row()
                            .key(format!("midi/ed-row/{}", slot.slot_id))
                            .w_full()
                            .px(10.0)
                            .py(6.0)
                            .gap(6.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.accent())
                            .child(
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .h(24.0)
                                    .px(6.0)
                                    .center_y()
                                    .radius(4.0)
                                    .fill(theme.modal_bg_raised())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text_input(&s.midi_edit_label, theme.ui_font(10.5, 500.0))
                                            .single_line()
                                            .label(tr("app.slotLabel"))
                                            .placeholder(tr("app.label2"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.midi_edit_label),
                                    ),
                            )
                            .child(
                                row()
                                    .grow(1.3)
                                    .min_w(0.0)
                                    .h(24.0)
                                    .px(6.0)
                                    .center_y()
                                    .radius(4.0)
                                    .fill(theme.modal_bg_raised())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text_input(&s.midi_edit_address, theme.ui_font(10.5, 500.0))
                                            .single_line()
                                            .label(tr("app.targetAddress"))
                                            .placeholder(tr("midi.addressPlaceholder"), theme.modal_text_muted())
                                            .color(theme.modal_text())
                                            .grow(1.0)
                                            .min_w(0.0)
                                            .on_edit(|s: &mut AppState| &mut s.midi_edit_address),
                                    ),
                            )
                            .child(skinned_button(
                                "midi/ed-save",
                                theme,
                                &s.assets,
                                ButtonLook::Primary,
                                None,
                                Some(tr("common.apply")),
                                None,
                                24.0,
                                10.0,
                                s.midi_edit_address.text.trim().is_empty(),
                                move |s| {
                                    let lbl = s.midi_edit_label.text.trim().to_string();
                                    let addr = s.midi_edit_address.text.trim().to_string();

                                    if !addr.is_empty() {
                                        let mut payload = json!({
                                            "slotId": sid_sv,
                                            "label": if lbl.is_empty() { addr.clone() } else { lbl },
                                            "address": addr,
                                        });

                                        if has_m_sv {
                                            payload["midiMap"] = json!({
                                                "eventType": ev_type,
                                                "channel": ev_ch,
                                                "controller": ev_cc,
                                                "mode": cur_mode,
                                            });
                                        }

                                        if !sel_sv.is_empty() {
                                            payload["nodeSelector"] = json!(sel_sv);
                                        }

                                        if !pid_sv.is_empty() {
                                            payload["presetId"] = json!(pid_sv);
                                        }

                                        s.proto.send("setAutomationSlot", payload);
                                        s.midi_edit_slot_id = None;
                                    }
                                },
                            ))
                            .child(skinned_button(
                                "midi/ed-cancel",
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                Some("ui-close"),
                                None,
                                Some(24.0),
                                24.0,
                                10.0,
                                false,
                                |s| {
                                    s.midi_edit_slot_id = None;
                                },
                            )),
                    );
                }
            }
        }
    }

    midi_mappings_footer::build_midi_mappings_footer(s, theme, auto, sysex_disp, send_pc, pc_ch, &bank_sel_mode, list)
}

use super::midi::*;
use super::midi_slots::*;
use super::*;
use crate::app_config;
use crate::model_ext::{AutomationSlot, AutomationState};
use crate::text_field::TextEdit;

pub(super) fn build_midi_mappings_tab(s: &AppState, theme: &Theme, auto: &AutomationState) -> El {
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

    let list = if auto.slots.is_empty() {
        col().w_full().child(
            el().w_full().py(28.0).center().child(
                text(tr("midi.loadingAutomation"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text_muted()),
            ),
        )
    } else {
        slot_list(s, theme, auto)
    };

    midi_mappings_footer::build_midi_mappings_footer(s, theme, auto, sysex_disp, send_pc, pc_ch, &bank_sel_mode, list)
}

fn slot_list(s: &AppState, theme: &Theme, auto: &AutomationState) -> El {
    let heading = |title: String| {
        text(title.to_uppercase())
            .font(theme.ui_font(11.0, 700.0).tracking(0.5))
            .color(theme.modal_text_muted())
            .pt(8.0)
            .pb(2.0)
    };
    let mut list = col()
        .w_full()
        .gap(4.0)
        .child(heading(tr("midi.defaultSlots").to_string()));

    for slot in auto.slots.iter().filter(|sl| sl.is_default) {
        list = list.child(slot_row(s, theme, auto, slot));
    }

    let (count, max) = (custom_slot_count(&auto.slots), max_custom_slots(auto));
    list = list.child(heading(tr_args(
        "midi.customSlots",
        &[("count", &count), ("maxCustomSlots", &max)],
    )));

    for slot in auto.slots.iter().filter(|sl| !sl.is_default && sl.preset_id.is_empty()) {
        list = list.child(slot_row(s, theme, auto, slot));

        if s.midi_edit_slot_id.as_deref() == Some(slot.slot_id.as_str()) {
            list = list.child(target_editor(s, theme, slot));
        }
    }

    if count < max {
        list = list.child(row().py(4.0).child(skinned_button(
            "midi/add-custom",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("midi.addCustomSlot")),
            None,
            30.0,
            11.5,
            false,
            |s| {
                let slot_id = next_automation_slot_id(&s.client.ext.automation.slots, "custom");
                s.proto.send(
                    "setAutomationSlot",
                    json!({ "slotId": slot_id, "label": tr("midi.newSlot"), "address": "" }),
                );
            },
        )));
    }

    if auto.slots.iter().any(|sl| !sl.preset_id.is_empty()) {
        list = list.child(heading(tr("midi.presetMappings").to_string()));

        for slot in auto.slots.iter().filter(|sl| !sl.preset_id.is_empty()) {
            list = list.child(slot_row(s, theme, auto, slot));
        }
    }

    list
}

/// What a slot drives: its address, after the preset and before the node of a per-preset one.
fn address_text(s: &AppState, slot: &AutomationSlot) -> String {
    if slot.preset_id.is_empty() {
        return slot.address.clone();
    }

    let preset = s
        .client
        .find_preset_summary(&slot.preset_id)
        .map_or(slot.preset_id.as_str(), |p| p.name.as_str());
    let mut out = format!("{preset} · {}", slot.address);

    if let Some(node_id) = slot.node_selector.strip_prefix("id:").filter(|id| !id.is_empty()) {
        let node = s
            .client
            .active_preset
            .as_ref()
            .filter(|_| slot.preset_id == s.client.active_preset_id)
            .and_then(|p| p.graph.find_node(node_id));

        let name = match node {
            Some(n) => s.client.node_display_name(n),
            None => tr_args("midi.node", &[("nodeId", &node_id)]),
        };

        out.push_str(&format!(" · {name}"));
    }

    out
}

fn slot_row(s: &AppState, theme: &Theme, auto: &AutomationState, slot: &AutomationSlot) -> El {
    let entry = auto.registry.iter().find(|r| r.address == slot.address);
    let is_trigger = entry.is_some_and(|r| r.is_trigger);
    let learning = auto.midi_learn_slot_id == slot.slot_id;
    let address = format!("{} {}", address_text(s, slot), range_text(entry));
    let name = text(slot.label.as_str())
        .font(theme.ui_font(12.0, 600.0))
        .color(theme.modal_text())
        .truncate();
    let address = text(address.trim())
        .font(theme.ui_font(11.0, 400.0))
        .color(theme.modal_text_secondary())
        .truncate();
    let midi = midi_cell(s, theme, slot);
    let key = key_cell(s, theme, slot);
    let buttons = slot_buttons(s, theme, auto, slot, is_trigger);
    let base = |r: El| {
        r.key(format!("midi/slot/{}", slot.slot_id))
            .w_full()
            .px(10.0)
            .py(6.0)
            .radius(6.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, if learning { theme.accent() } else { theme.modal_border() })
    };

    if s.viewport[0] > 760.0 {
        return base(row())
            .gap(8.0)
            .center_y()
            .child(row().w(128.0).min_w(128.0).child(name.min_w(0.0)))
            .child(row().w(0.0).grow(1.0).min_w(0.0).child(address.min_w(0.0)))
            .child(midi.w(206.0).min_w(206.0))
            .child(key.w(112.0).min_w(112.0))
            .child(buttons.min_w(109.0).justify_end());
    }

    base(col())
        .gap(5.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(col().w(0.0).grow(1.0).min_w(0.0).gap(1.0).child(name).child(address)),
        )
        .child(row().w_full().gap(10.0).center_y().child(midi).child(key))
        .child(buttons.flex_wrap())
}

fn midi_cell(s: &AppState, theme: &Theme, slot: &AutomationSlot) -> El {
    let mapped = !slot.midi_desc.is_empty();
    let mut cell = row().gap(4.0).center_y().child(
        text(if mapped { midi_map_text(slot) } else { "—".to_string() })
            .font(theme.ui_font(11.0, if mapped { 600.0 } else { 400.0 }))
            .color(if mapped {
                theme.accent()
            } else {
                theme.modal_text_muted()
            })
            .truncate(),
    );

    if !mapped {
        return cell;
    }

    // The engine's modes, in the order the WebView offers them.
    let modes = [
        (0, tr("midi.absolute")),
        (2, tr("common.toggle")),
        (1, tr("midi.relative")),
        (3, tr("midi.pickup")),
    ];
    let current = modes
        .iter()
        .find(|(m, _)| *m == slot.midi_mode)
        .map_or(modes[0].1, |(_, l)| l);
    let (id_mode, id_clear) = (slot.slot_id.clone(), slot.slot_id.clone());
    let map = slot.midi_map.clone();
    cell = cell
        .child(
            dropdown(
                &format!("midi/mode/{}", slot.slot_id),
                s,
                theme,
                current,
                Some(100.0),
                24.0,
                modes
                    .iter()
                    .map(|(m, l)| DropdownItem::new(*l, *m == slot.midi_mode))
                    .collect(),
                move |s, i| {
                    let mut map = map.clone();

                    if let (Some(obj), Some((mode, _))) = (map.as_object_mut(), modes.get(i)) {
                        obj.insert("mode".into(), json!(mode));
                        s.proto
                            .send("setAutomationSlot", json!({ "slotId": id_mode, "midiMap": map }));
                    }
                },
            )
            .help(tr("midi.howTheMidiControlDrives")),
        )
        .child(clear_button(
            s,
            theme,
            format!("midi/clrm/{}", slot.slot_id),
            tr("midi.clearMidiMapping"),
            json!({ "slotId": id_clear, "midiMap": null }),
        ));
    cell
}

fn key_cell(s: &AppState, theme: &Theme, slot: &AutomationSlot) -> El {
    let mapped = !slot.key_desc.is_empty();
    let cell = row().gap(4.0).center_y().child(
        text(if mapped { slot.key_desc.as_str() } else { "—" })
            .font(theme.ui_font(11.0, if mapped { 600.0 } else { 400.0 }))
            .color(if mapped {
                theme.accent()
            } else {
                theme.modal_text_muted()
            })
            .truncate(),
    );

    if !mapped {
        return cell;
    }

    cell.child(clear_button(
        s,
        theme,
        format!("midi/clrk/{}", slot.slot_id),
        tr("midi.clearKeyboardMapping"),
        json!({ "slotId": slot.slot_id, "keyMap": null }),
    ))
}

fn clear_button(s: &AppState, theme: &Theme, key: String, tip: &'static str, payload: serde_json::Value) -> El {
    skinned_button(
        &key,
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(22.0),
        22.0,
        9.5,
        false,
        move |s| s.proto.send("setAutomationSlot", payload.clone()),
    )
    .help(tip)
}

fn slot_buttons(s: &AppState, theme: &Theme, auto: &AutomationState, slot: &AutomationSlot, is_trigger: bool) -> El {
    let learning = auto.midi_learn_slot_id == slot.slot_id;
    let id = slot.slot_id.clone();
    let mode_keep = (!slot.midi_desc.is_empty()).then_some(slot.midi_mode);
    let mut buttons = row().gap(4.0).center_y().child(skinned_button(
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
        move |s| {
            if s.client.ext.automation.midi_learn_slot_id == id {
                s.client.ext.automation.midi_learn_slot_id.clear();
                s.proto.cancel_midi_learn();
            } else {
                s.client.ext.automation.midi_learn_slot_id = id.clone();
                // Learning again changes the control, not how the mapping acts.
                let mut p = json!({ "slotId": id });

                if let Some(mode) = mode_keep {
                    p["mode"] = json!(mode);
                }

                s.proto.send("armMidiLearn", p);
            }
        },
    ));

    if shows_test(slot, is_trigger) {
        let id = slot.slot_id.clone();
        buttons = buttons.child(
            skinned_button(
                &format!("midi/test/{}", slot.slot_id),
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.test")),
                None,
                24.0,
                10.0,
                false,
                move |s| {
                    let Some(slot) = s.client.ext.automation.slots.iter().find(|sl| sl.slot_id == id) else {
                        return;
                    };
                    let (value, toggle) = test_press(slot, is_trigger);
                    let mut p = json!({ "slotId": id, "value": value, "source": "ui" });

                    if toggle {
                        p["toggle"] = json!(true);
                    }

                    s.proto.send("setAutomationValue", p);
                },
            )
            .help(tr("midi.fireThisMappingNow")),
        );
    }

    if !slot.is_default && slot.preset_id.is_empty() {
        let editing = s.midi_edit_slot_id.as_deref() == Some(slot.slot_id.as_str());
        let (id, label, address) = (slot.slot_id.clone(), slot.label.clone(), slot.address.clone());
        buttons = buttons.child(
            skinned_button(
                &format!("midi/ed/{}", slot.slot_id),
                theme,
                &s.assets,
                if editing { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(if editing {
                    tr("common.close")
                } else {
                    tr("common.target")
                }),
                None,
                24.0,
                10.0,
                false,
                move |s| {
                    if s.midi_edit_slot_id.as_deref() == Some(id.as_str()) {
                        s.midi_edit_slot_id = None;
                        return;
                    }

                    // A new slot has no target yet; the picker then starts on the first.
                    let address = if address.is_empty() {
                        target_options(&s.client)
                            .into_iter()
                            .next()
                            .map(|o| o.address)
                            .unwrap_or_default()
                    } else {
                        address.clone()
                    };
                    let label = if label.is_empty() {
                        derive_label(&s.client, &address)
                    } else {
                        label.clone()
                    };
                    s.midi_edit_label = TextEdit::new(&label);
                    s.midi_edit_address = TextEdit::new(&address);
                    s.midi_edit_slot_id = Some(id.clone());
                },
            )
            .help(tr("midi.editTargetParameter")),
        );
    }

    if !slot.is_default {
        let id = slot.slot_id.clone();
        buttons = buttons.child(
            skinned_button(
                &format!("midi/rm/{}", slot.slot_id),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(24.0),
                24.0,
                10.0,
                false,
                move |s| s.proto.send("removeAutomationSlot", json!({ "slotId": id })),
            )
            .help(tr("common.remove")),
        );
    }

    buttons
}

/// A custom slot's name and what it drives, under its row.
fn target_editor(s: &AppState, theme: &Theme, slot: &AutomationSlot) -> El {
    let chosen = s.midi_edit_address.text.as_str();
    let options = with_current_target(
        target_options(&s.client),
        &slot.address,
        &derive_label(&s.client, &slot.address),
    );
    let chosen_label = options
        .iter()
        .find(|o| o.address == chosen)
        .map_or(tr("midi.targetParameter"), |o| o.label.as_str())
        .to_string();
    // The picker's rows: a heading has no address.
    let mut items: Vec<DropdownItem> = Vec::with_capacity(options.len() + 16);
    let mut addresses: Vec<Option<String>> = Vec::with_capacity(options.len() + 16);
    let mut group = "";

    for o in &options {
        if o.group != group {
            group = &o.group;
            items.push(DropdownItem::header(group));
            addresses.push(None);
        }

        items.push(DropdownItem::new(&o.label, o.address == chosen));
        addresses.push(Some(o.address.clone()));
    }

    let id = slot.slot_id.clone();
    let caption = |t: &'static str| text(t).font(theme.ui_font(10.0, 600.0)).color(theme.modal_text_muted());
    let narrow = s.viewport[0] <= 760.0;
    let label_field = col().gap(3.0).child(caption(tr("common.label"))).child(
        row()
            .w_full()
            .h(28.0)
            .px(8.0)
            .center_y()
            .radius(6.0)
            .fill(theme.input())
            .border(1.0, theme.modal_border())
            .child(
                text_input(&s.midi_edit_label, theme.ui_font(11.5, 500.0))
                    .single_line()
                    .label(tr("common.label"))
                    .color(theme.modal_text())
                    .grow(1.0)
                    .min_w(0.0)
                    .on_edit(|s: &mut AppState| &mut s.midi_edit_label),
            ),
    );
    let target_field = col()
        .gap(3.0)
        .child(caption(tr("midi.targetParameter")))
        .child(dropdown(
            "midi/ed-target",
            s,
            theme,
            &chosen_label,
            Some(if narrow {
                (s.viewport[0] - 84.0).max(180.0)
            } else {
                300.0
            }),
            28.0,
            items,
            move |s, i| {
                if let Some(Some(address)) = addresses.get(i) {
                    s.midi_edit_address = TextEdit::new(address);
                }
            },
        ));
    let actions = row()
        .gap(6.0)
        .child(skinned_button(
            "midi/ed-save",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.apply")),
            None,
            28.0,
            11.0,
            chosen.is_empty(),
            move |s| {
                let address = s.midi_edit_address.text.clone();
                let typed = s.midi_edit_label.text.trim();
                let label = if typed.is_empty() {
                    derive_label(&s.client, &address)
                } else {
                    typed.to_string()
                };
                s.proto.send(
                    "setAutomationSlot",
                    json!({ "slotId": id, "label": label, "address": address }),
                );
                s.midi_edit_slot_id = None;
            },
        ))
        .child(skinned_button(
            "midi/ed-cancel",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.cancel")),
            None,
            28.0,
            11.0,
            false,
            |s| s.midi_edit_slot_id = None,
        ));
    let body = if narrow {
        col()
            .gap(8.0)
            .child(label_field.w_full())
            .child(target_field)
            .child(actions)
    } else {
        row()
            .gap(10.0)
            .items_end()
            .child(label_field.w(0.0).grow(1.0).min_w(0.0))
            .child(target_field)
            .child(actions)
    };
    body.key(format!("midi/ed-row/{}", slot.slot_id))
        .w_full()
        .px(12.0)
        .py(8.0)
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.accent())
}

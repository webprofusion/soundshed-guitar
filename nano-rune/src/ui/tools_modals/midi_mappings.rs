//! The player's own mappings on the Mappings tab. Everything else that can be mapped is behind "Add mapping".
use super::midi_add_mapping::*;
use super::midi_slots::*;
use super::*;
use crate::model_ext::{AutomationSlot, AutomationState};
use crate::text_field::TextEdit;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

pub(super) fn build_midi_mappings_tab(s: &AppState, theme: &Theme, auto: &AutomationState) -> El {
    if s.midi_add_target_open {
        return add_mapping_choice(s, theme);
    }

    let list = col()
        .w_full()
        .gap(6.0)
        .child(help_line(theme, tr("midi.rightClickAControlAnd")))
        .child(slot_list(s, theme, auto))
        .child(add_mapping_button(s, theme))
        .child(midi_output::build_midi_output(s, theme));
    col()
        .key("midi/map-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pr(SCROLL_BAR_W)
        .scroll_with_bar(theme)
        .child(list)
}

pub(super) fn help_line(theme: &Theme, line: &str) -> El {
    text(line)
        .font(theme.ui_font(11.5, 400.0))
        .color(theme.modal_text_muted())
        .w_full()
        .wrap()
        .pb(4.0)
}

pub(super) fn no_mappings(theme: &Theme) -> El {
    el().w_full().py(20.0).center().child(
        text(tr("midi.noMappingsYet"))
            .font(theme.ui_font(12.0, 500.0))
            .color(theme.modal_text_muted()),
    )
}

/// The slots the tab lists: default ones, custom ones, then the presets' own. A default slot with no
/// control is offered by Add mapping; a custom one stays without one, since the DAW can automate it.
fn listed(auto: &AutomationState) -> Vec<&AutomationSlot> {
    let mut slots: Vec<&AutomationSlot> = auto
        .slots
        .iter()
        .filter(|sl| !sl.is_default || !sl.midi_desc.is_empty() || sl.slot_id == auto.midi_learn_slot_id)
        .collect();
    slots.sort_by_key(|sl| (!sl.is_default, !sl.preset_id.is_empty()));
    slots
}

fn slot_list(s: &AppState, theme: &Theme, auto: &AutomationState) -> El {
    let slots = listed(auto);

    if slots.is_empty() {
        return if auto.slots.is_empty() {
            el().w_full().py(20.0).center().child(
                text(tr("midi.loadingAutomation"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text_muted()),
            )
        } else {
            no_mappings(theme)
        };
    }

    let mut list = col().w_full().gap(4.0);

    for slot in slots {
        list = list.child(slot_row(s, theme, auto, slot));

        if s.midi_edit_slot_id.as_deref() == Some(slot.slot_id.as_str()) {
            list = list.child(target_editor(s, theme, slot));
        }
    }

    list
}

/// What a mapping is for, in words: its target's name when it was given another, or the preset it is for.
fn scope_text(s: &AppState, slot: &AutomationSlot) -> String {
    if slot.preset_id.is_empty() {
        if slot.is_default || slot.address.is_empty() {
            return String::new();
        }

        let target = derive_label(&s.client, &slot.address);
        return if target == slot.label { String::new() } else { target };
    }

    let preset = s
        .client
        .find_preset_summary(&slot.preset_id)
        .map_or(slot.preset_id.as_str(), |p| p.name.as_str());
    let mut out = tr_args("midi.onlyIn", &[("preset", &preset)]);
    let node = slot
        .node_selector
        .strip_prefix("id:")
        .filter(|_| slot.preset_id == s.client.active_preset_id)
        .and_then(|id| s.client.active_preset.as_ref()?.graph.find_node(id))
        .map(|n| s.client.node_display_name(n));

    if let Some(node) = node.filter(|name| !slot.label.contains(name.as_str())) {
        out.push_str(&format!(" · {node}"));
    }

    out
}

/// Takes a MIDI mapping away. A default slot, and a custom one a key also drives, keeps its place and
/// loses its control; any other slot was only there for this mapping, and goes.
fn remove_mapping(s: &mut AppState, slot_id: &str) {
    if s.client.ext.automation.midi_learn_slot_id == slot_id {
        stop_learning(s);
    }

    let keeps_place = s
        .client
        .ext
        .automation
        .slots
        .iter()
        .find(|sl| sl.slot_id == slot_id)
        .is_some_and(keeps_its_place);

    if keeps_place {
        s.proto
            .send("setAutomationSlot", json!({ "slotId": slot_id, "midiMap": null }));
    } else {
        s.proto.send("removeAutomationSlot", json!({ "slotId": slot_id }));
    }
}

fn keeps_its_place(slot: &AutomationSlot) -> bool {
    slot.is_default || (!slot.midi_desc.is_empty() && !slot.key_desc.is_empty())
}

fn slot_row(s: &AppState, theme: &Theme, auto: &AutomationState, slot: &AutomationSlot) -> El {
    let entry = auto.registry.iter().find(|r| r.address == slot.address);
    let is_trigger = entry.is_some_and(|r| r.is_trigger);
    let learning = auto.midi_learn_slot_id == slot.slot_id;
    let scope = scope_text(s, slot);
    let name = col()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(
            text(slot.label.as_str())
                .font(theme.ui_font(12.0, 600.0))
                .color(theme.modal_text())
                .truncate(),
        )
        .children((!scope.is_empty()).then(|| {
            text(scope.as_str())
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_secondary())
                .truncate()
        }));
    let midi = midi_cell(s, theme, slot, learning);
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
            .child(name)
            .child(midi.w(206.0).min_w(206.0))
            .child(buttons.min_w(190.0).justify_end());
    }

    base(col()).gap(5.0).child(row().w_full().child(name)).child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .flex_wrap()
            .child(midi)
            .child(buttons),
    )
}

fn midi_cell(s: &AppState, theme: &Theme, slot: &AutomationSlot, learning: bool) -> El {
    let mapped = !slot.midi_desc.is_empty();
    let shown = if mapped {
        midi_map_text(slot)
    } else if learning {
        tr("midi.moveAControl").to_string()
    } else {
        tr("midi.noControlYet").to_string()
    };
    let cell = row().gap(4.0).center_y().child(
        text(shown)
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
    let id_mode = slot.slot_id.clone();
    let map = slot.midi_map.clone();
    cell.child(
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
}

fn slot_buttons(s: &AppState, theme: &Theme, auto: &AutomationState, slot: &AutomationSlot, is_trigger: bool) -> El {
    let learning = auto.midi_learn_slot_id == slot.slot_id;
    let id = slot.slot_id.clone();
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
                stop_learning(s);
            } else {
                learn_midi(s, id.clone());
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
                Some(if editing { tr("common.close") } else { tr("common.edit") }),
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

    let id = slot.slot_id.clone();
    buttons.child(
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
            move |s| remove_mapping(s, &id),
        )
        .label(tr_args("midi.removeMappingFor", &[("label", &slot.label)]))
        .help(tr("midi.removeMapping")),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(id: &str, preset: &str, midi: &str, key: &str) -> AutomationSlot {
        AutomationSlot {
            slot_id: id.into(),
            preset_id: preset.into(),
            is_default: id.starts_with("default"),
            midi_desc: midi.into(),
            key_desc: key.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_list_holds_what_is_mapped_and_what_is_being_learnt() {
        let mut auto = AutomationState {
            slots: vec![
                slot("preset.1", "a", "CC 1", ""),
                slot("custom.1", "", "", ""),
                slot("default.1", "", "", "x"),
                slot("default.2", "", "CC 2", ""),
            ],
            ..Default::default()
        };
        let ids = |auto: &AutomationState| -> Vec<String> { listed(auto).iter().map(|s| s.slot_id.clone()).collect() };
        assert_eq!(ids(&auto), ["default.2", "custom.1", "preset.1"]);
        auto.midi_learn_slot_id = "default.1".into();
        assert_eq!(ids(&auto), ["default.1", "default.2", "custom.1", "preset.1"]);
    }

    #[test]
    fn a_slot_goes_with_its_mapping_unless_something_else_needs_it() {
        assert!(keeps_its_place(&slot("default.1", "", "CC 1", "")));
        assert!(keeps_its_place(&slot("custom.1", "", "CC 1", "x")));
        assert!(!keeps_its_place(&slot("custom.1", "", "CC 1", "")));
        assert!(!keeps_its_place(&slot("custom.1", "", "", "x")));
        assert!(!keeps_its_place(&slot("preset.1", "a", "CC 1", "")));
    }
}

//! "Add mapping" on the Mappings and Keyboard tabs: everything that can be controlled, and pressing
//! one of them waits for the MIDI control or the key to give it.
use super::midi_slots::*;
use super::midi_target_list::{open_target_list, target_list};
use super::*;
use crate::app_state::MidiModalTab;
use crate::model_ext::{AutomationSlot, AutomationState};

/// "+ Add mapping", under a list of mappings.
pub(super) fn add_mapping_button(s: &AppState, theme: &Theme) -> El {
    row().py(4.0).child(skinned_button(
        "midi/add-mapping",
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(tr("midi.addMapping")),
        None,
        30.0,
        11.5,
        false,
        |s| {
            s.midi_add_target_open = true;
            open_target_list(s);
            s.midi_edit_slot_id = None;
            stop_learning(s);

            if s.client.ext.automation.registry.is_empty() {
                s.proto.get_automation();
            }
        },
    ))
}

/// Everything that can be controlled, by the name its mapping will have in the list: a default slot's
/// can differ from its target's.
fn offered(s: &AppState) -> Vec<TargetOption> {
    let slots = &s.client.ext.automation.slots;
    let mut options = target_options(&s.client);

    for o in &mut options {
        if let Some(slot) = global_slot(slots, &o.address).filter(|slot| !slot.label.is_empty()) {
            o.label.clone_from(&slot.label);
        }
    }

    options
}

/// The choice, in place of the tab's list while it is open.
pub(super) fn add_mapping_choice(s: &AppState, theme: &Theme) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(tr("midi.whatShouldItControl"))
                        .font(theme.ui_font(12.5, 600.0))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(skinned_button(
                    "midi/add-cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| s.midi_add_target_open = false,
                )),
        )
        .child(target_list(s, theme, offered(s), "", add_mapping))
}

/// The slot that controls `address` and whether it is there already; none when there is no room for one.
fn slot_for(auto: &AutomationState, address: &str) -> Option<(String, bool)> {
    if let Some(slot) = global_slot(&auto.slots, address) {
        return Some((slot.slot_id.clone(), true));
    }

    (custom_slot_count(&auto.slots) < max_custom_slots(auto))
        .then(|| (next_automation_slot_id(&auto.slots, "custom"), false))
}

/// Learns a control or a key for `address`, on a slot made for it when it has none. The engine takes
/// messages in order, so a slot made here is there when the learning starts.
fn add_mapping(s: &mut AppState, address: &str, label: &str) {
    s.midi_add_target_open = false;
    let Some((slot_id, exists)) = slot_for(&s.client.ext.automation, address) else {
        let max = max_custom_slots(&s.client.ext.automation);
        s.client.set_toast(tr_args(
            "midi.midiLearnUnavailableAllCustom",
            &[("maxCustomSlots", &max)],
        ));
        return;
    };

    if !exists {
        s.proto.send(
            "setAutomationSlot",
            json!({ "slotId": slot_id, "label": label, "address": address }),
        );
    }

    if s.midi_modal_tab == MidiModalTab::Keyboard {
        s.client.ext.automation.key_learn_slot_id = slot_id.clone();
        s.proto.arm_key_learn(&slot_id);
    } else {
        learn_midi(s, slot_id);
    }
}

/// Waits for the MIDI control to give a slot.
pub(super) fn learn_midi(s: &mut AppState, slot_id: String) {
    let auto = &mut s.client.ext.automation;
    // Learning again changes the control, not how the mapping acts.
    let mode = auto
        .slots
        .iter()
        .find(|slot| slot.slot_id == slot_id && !slot.midi_desc.is_empty())
        .map(|slot| slot.midi_mode);
    auto.midi_learn_slot_id = slot_id.clone();
    let mut p = json!({ "slotId": slot_id });

    if let Some(mode) = mode {
        p["mode"] = json!(mode);
    }

    s.proto.send("armMidiLearn", p);
}

/// Waits for nothing any more.
pub(super) fn stop_learning(s: &mut AppState) {
    let auto = &mut s.client.ext.automation;

    if !auto.midi_learn_slot_id.is_empty() {
        auto.midi_learn_slot_id.clear();
        s.proto.cancel_midi_learn();
    }

    if !auto.key_learn_slot_id.is_empty() {
        auto.key_learn_slot_id.clear();
        s.proto.arm_key_learn("");
    }
}

fn next_automation_slot_id(slots: &[AutomationSlot], prefix: &str) -> String {
    (1usize..)
        .map(|n| format!("{prefix}.{n}"))
        .find(|id| !slots.iter().any(|slot| slot.slot_id == *id))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model_ext::AutomationRegistryItem;

    fn slot(id: &str, label: &str, address: &str) -> AutomationSlot {
        AutomationSlot {
            slot_id: id.into(),
            label: label.into(),
            address: address.into(),
            is_default: id.starts_with("default"),
            ..Default::default()
        }
    }

    fn ready() -> AppState {
        let mut s = AppState::for_ui_tests();
        let auto = &mut s.client.ext.automation;
        auto.registry = vec![AutomationRegistryItem {
            address: "setlist.preset1".into(),
            label: "Setlist Preset 1".into(),
            is_trigger: true,
            ..Default::default()
        }];
        auto.slots = vec![slot("default.1", "Pad 1", "setlist.preset1")];
        s
    }

    #[test]
    fn a_target_has_the_name_of_its_mapping() {
        let s = ready();
        let pad = offered(&s).into_iter().find(|o| o.address == "setlist.preset1");
        assert_eq!(pad.unwrap().label, "Pad 1");
    }

    #[test]
    fn a_target_with_a_slot_learns_on_it_and_another_gets_one() {
        let mut s = ready();
        s.midi_add_target_open = true;
        add_mapping(&mut s, "setlist.preset1", "Pad 1");
        assert_eq!(s.client.ext.automation.midi_learn_slot_id, "default.1");
        assert!(!s.midi_add_target_open);

        s.midi_modal_tab = MidiModalTab::Keyboard;
        add_mapping(&mut s, "node.amp.gain", "Amp: Gain");
        assert_eq!(s.client.ext.automation.key_learn_slot_id, "custom.1");
    }

    #[test]
    fn nothing_is_learnt_when_all_custom_slots_are_in_use() {
        let mut s = ready();
        s.client.ext.automation.max_custom_slots = 1;
        s.client
            .ext
            .automation
            .slots
            .push(slot("custom.1", "Amp: Bass", "node.amp.bass"));
        add_mapping(&mut s, "node.amp.gain", "Amp: Gain");
        assert_eq!(s.client.ext.automation.midi_learn_slot_id, "");
        assert!(slot_for(&s.client.ext.automation, "setlist.preset1").is_some());
    }
}

//! The right-click MIDI Learn menu of a control (`midiLearnMenu.ts`, `buildMidiLearnMenuItems`).
use super::midi_slots::*;
use super::*;
use crate::model_ext::{AutomationSlot, AutomationState};
use crate::ui::scroll_bar::ScrollBar;

#[derive(Clone, Copy, Debug, PartialEq)]
enum LearnAction {
    /// Learns into the control's global slot, in this mode (its own when none is given).
    Learn(Option<i32>),
    LearnPreset(Option<i32>),
    Cancel,
    Clear,
    ClearPreset,
}

struct LearnItem {
    key: &'static str,
    action: LearnAction,
    label: &'static str,
    hint: String,
    disabled: bool,
}

const LATCH_HINT: &str = "127 on, 0 off";

fn learn_items(auto: &AutomationState, preset_id: &str, address: &str, node_selector: &str) -> Vec<LearnItem> {
    let slots = &auto.slots;
    let slot = global_slot(slots, address);
    let own = preset_slot(slots, preset_id, address, node_selector);
    let armed = auto.midi_learn_slot_id.as_str();
    let mapped = |sl: Option<&AutomationSlot>| sl.filter(|sl| !sl.midi_desc.is_empty()).map(midi_map_text);
    let mode = |sl: Option<&AutomationSlot>| sl.filter(|sl| !sl.midi_desc.is_empty()).map(|sl| sl.midi_mode);
    let per_preset = !preset_id.is_empty() && allows_preset_mapping(address);
    let mut items: Vec<LearnItem> = Vec::new();
    let mut push = |key, action, label, hint: String, disabled| {
        items.push(LearnItem {
            key,
            action,
            label,
            hint,
            disabled,
        });
    };

    if !armed.is_empty() && [slot, own].iter().flatten().any(|sl| sl.slot_id == armed) {
        push(
            "mlm/cancel",
            LearnAction::Cancel,
            tr("midi.cancelMidiLearn"),
            tr("midi.listening").to_string(),
            false,
        );
    } else {
        let max = max_custom_slots(auto);
        let full = slot.is_none() && custom_slot_count(slots) >= max;
        let hint = |free: &str| {
            if full {
                tr_args("midi.allCustomSlotsInUse", &[("maxCustomSlots", &max)])
            } else {
                free.to_string()
            }
        };

        let stomp = is_stomp_address(address);

        if stomp || is_tuner_address(address) {
            push(
                "mlm/learn-toggle",
                LearnAction::Learn(Some(2)),
                tr(if per_preset {
                    "midi.midiLearnToggleAllPresets"
                } else {
                    "midi.midiLearnToggle"
                }),
                hint(tr("midi.eachPressSwitchesIt")),
                full,
            );
            push(
                "mlm/learn",
                LearnAction::Learn(Some(0)),
                tr(if per_preset {
                    "midi.midiLearnLatchAllPresets"
                } else {
                    "midi.midiLearnLatch"
                }),
                hint(LATCH_HINT),
                full,
            );
        } else {
            push(
                "mlm/learn",
                LearnAction::Learn(mode(slot)),
                tr(if per_preset {
                    "midi.midiLearnAllPresets"
                } else {
                    "common.midiLearn"
                }),
                hint(""),
                full,
            );
        }

        if per_preset {
            let max = max_preset_slots(auto);
            let full = own.is_none() && preset_slot_count(slots, preset_id) >= max;
            let hint = |free: &str| {
                if full {
                    tr_args("midi.allPresetSlotsInUse", &[("maxPresetSlots", &max)])
                } else {
                    free.to_string()
                }
            };

            if stomp || is_bypass_address(address) {
                let mut learns = [
                    (
                        "mlm/learn-preset",
                        LearnAction::LearnPreset(Some(0)),
                        tr("midi.midiLearnLatchForThis"),
                        hint(LATCH_HINT),
                    ),
                    (
                        "mlm/learn-preset-toggle",
                        LearnAction::LearnPreset(Some(2)),
                        tr("midi.midiLearnToggleForThis"),
                        hint(tr("midi.eachPressSwitchesIt")),
                    ),
                ];

                // As for every preset: a stomp's toggle first.
                if stomp {
                    learns.reverse();
                }

                for (key, action, label, hint) in learns {
                    push(key, action, label, hint, full);
                }
            } else {
                push(
                    "mlm/learn-preset",
                    LearnAction::LearnPreset(mode(own)),
                    tr("midi.midiLearnForThisPreset"),
                    hint(""),
                    full,
                );
            }
        }
    }

    // The preset's own mapping first: it is the one that plays.
    if let Some(map) = mapped(own) {
        push(
            "mlm/clear",
            LearnAction::ClearPreset,
            tr("midi.clearMapping"),
            tr_args("midi.thisPreset", &[("midiMap", &map)]),
            false,
        );
    } else if let Some(map) = mapped(slot) {
        push("mlm/clear", LearnAction::Clear, tr("midi.clearMapping"), map, false);
    }

    items
}

fn run_action(s: &mut AppState, action: LearnAction, address: &str, node_selector: &str, label: &str) {
    let node_id = node_selector.strip_prefix("id:").filter(|id| !id.is_empty());

    // The engine finds or makes the slot, and says when it cannot.
    match action {
        LearnAction::Learn(mode) => s.proto.arm_control_midi_learn(address, "global", None, label, mode),
        LearnAction::LearnPreset(mode) => s.proto.arm_control_midi_learn(address, "preset", node_id, label, mode),
        LearnAction::Cancel => {
            s.proto.cancel_midi_learn();
            s.client.ext.automation.midi_learn_slot_id.clear();
        }
        LearnAction::Clear => {
            s.proto.clear_control_midi_learn(address, "global", None);
            s.client
                .set_toast(tr_args("midi.clearedMidiMappingFor", &[("label", &label)]));
        }
        LearnAction::ClearPreset => {
            let pid = s.client.active_preset_id.clone();
            let slot = preset_slot(&s.client.ext.automation.slots, &pid, address, node_selector).cloned();
            let name = s
                .client
                .find_preset_summary(&pid)
                .map_or(pid.clone(), |p| p.name.clone());

            if let Some(slot) = slot {
                // A slot removed while it listens would leave the learn with nowhere to land.
                if s.client.ext.automation.midi_learn_slot_id == slot.slot_id {
                    s.proto.cancel_midi_learn();
                    s.client.ext.automation.midi_learn_slot_id.clear();
                }

                s.proto.send("removeAutomationSlot", json!({ "slotId": slot.slot_id }));
                s.client.set_toast(tr_args(
                    "midi.clearedMidiMappingForIn",
                    &[("label", &slot.label), ("presetId", &name)],
                ));
            }
        }
    }
}

pub fn build_midi_learn_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some((target_spec, label, x, y)) = s.midi_learn_menu.clone() else {
        return el();
    };

    let (address, node_selector) = match target_spec.split_once('|') {
        Some((a, sel)) => (a.to_string(), sel.to_string()),
        None => (target_spec, String::new()),
    };

    let items = learn_items(
        &s.client.ext.automation,
        &s.client.active_preset_id,
        &address,
        &node_selector,
    );
    let menu_item = |key: &str, title: &str, hint: &str, disabled: bool, on_click: Box<dyn Fn(&mut AppState)>| {
        let body = col()
            .key(key)
            .role("menuitem")
            .w_full()
            .px(10.0)
            .py(6.0)
            .gap(1.0)
            .radius(5.0)
            .child(text(title).font(theme.ui_font(11.5, 500.0)).color(theme.modal_text()))
            .children((!hint.is_empty()).then(|| {
                text(hint)
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.modal_text_muted())
            }));

        if disabled {
            body.disabled(true).opacity(0.45)
        } else {
            body.focusable(true)
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.midi_learn_menu = None;
                    on_click(s);
                })
        }
    };
    let mut card = col()
        .key("midi-learn-menu/card")
        .w(s.fit_w(248.0))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(8.0, 24.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(label.as_str())
                .font(theme.ui_font(10.0, 700.0))
                .color(theme.modal_text_muted())
                .px(10.0)
                .py(4.0)
                .truncate(),
        );

    // Room for a title, the items and their hints, so the menu opens inside the window.
    let height = 76.0
        + items
            .iter()
            .map(|it| if it.hint.is_empty() { 30.0 } else { 44.0 })
            .sum::<f32>();

    for it in items {
        let (action, address, sel, label) = (it.action, address.clone(), node_selector.clone(), label.clone());
        card = card.child(menu_item(
            it.key,
            it.label,
            &it.hint,
            it.disabled,
            Box::new(move |s| run_action(s, action, &address, &sel, &label)),
        ));
    }

    card = card.child(menu_item(
        "mlm/open",
        tr("app.openMidiMappings"),
        "",
        false,
        Box::new(|s| {
            s.midi_modal_open = true;
            s.midi_modal_tab = crate::app_state::MidiModalTab::Mappings;
        }),
    ));

    let mx = x.clamp(8.0, (s.viewport[0] - 256.0).max(8.0));
    let my = y.clamp(8.0, (s.viewport[1] - height - 8.0).max(8.0));

    el().key("midi-learn-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.midi_learn_menu = None)
        .child(card.absolute(mx, my))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(id: &str, address: &str, preset: &str, mapped: bool) -> AutomationSlot {
        AutomationSlot {
            slot_id: id.into(),
            address: address.into(),
            preset_id: preset.into(),
            midi_desc: if mapped { "x".into() } else { String::new() },
            midi_mode: 2,
            ..Default::default()
        }
    }

    fn actions(auto: &AutomationState, address: &str) -> Vec<(LearnAction, bool)> {
        learn_items(auto, "p", address, "id:n")
            .iter()
            .map(|i| (i.action, i.disabled))
            .collect()
    }

    #[test]
    fn learning_says_for_which_presets_when_both_are_offered() {
        let first = |address: &str| learn_items(&AutomationState::default(), "p", address, "id:n")[0].label;
        assert_eq!(first("node.amp.gain"), tr("midi.midiLearnAllPresets"));
        assert_eq!(first("setlist.preset1"), tr("common.midiLearn"));
    }

    #[test]
    fn only_what_shapes_a_preset_maps_per_preset() {
        let auto = AutomationState::default();
        assert_eq!(
            actions(&auto, "node.amp.gain"),
            [
                (LearnAction::Learn(None), false),
                (LearnAction::LearnPreset(None), false)
            ]
        );
        assert_eq!(actions(&auto, "setlist.preset1"), [(LearnAction::Learn(None), false)]);
        // A switch comes as a latch and as a toggle.
        assert_eq!(
            actions(&auto, "global.tuner"),
            [
                (LearnAction::Learn(Some(2)), false),
                (LearnAction::Learn(Some(0)), false)
            ]
        );
        assert_eq!(actions(&auto, "node.amp.enabled").len(), 3);
        assert_eq!(
            actions(&auto, "stomp.delay"),
            [
                (LearnAction::Learn(Some(2)), false),
                (LearnAction::Learn(Some(0)), false),
                (LearnAction::LearnPreset(Some(2)), false),
                (LearnAction::LearnPreset(Some(0)), false)
            ]
        );
    }

    #[test]
    fn learn_is_off_when_no_slot_is_left() {
        let auto = AutomationState {
            slots: vec![
                slot("custom.1", "node.a.b", "", false),
                slot("preset.1", "node.a.b", "p", true),
            ],
            max_custom_slots: 1,
            max_preset_slots: 1,
            ..Default::default()
        };
        assert_eq!(
            actions(&auto, "node.amp.gain"),
            [(LearnAction::Learn(None), true), (LearnAction::LearnPreset(None), true)]
        );
        // A control that has its slots learns into them again, in the mode they had.
        assert_eq!(
            actions(&auto, "node.a.b"),
            [
                (LearnAction::Learn(None), false),
                (LearnAction::LearnPreset(Some(2)), false),
                (LearnAction::ClearPreset, false)
            ]
        );
    }

    #[test]
    fn a_listening_control_offers_only_to_stop() {
        let auto = AutomationState {
            slots: vec![slot("custom.1", "node.a.b", "", true)],
            midi_learn_slot_id: "custom.1".into(),
            ..Default::default()
        };
        assert_eq!(
            actions(&auto, "node.a.b"),
            [(LearnAction::Cancel, false), (LearnAction::Clear, false)]
        );
    }
}

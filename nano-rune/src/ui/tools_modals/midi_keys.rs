//! The Keyboard tab: the keys that control something.
use super::midi_add_mapping::*;
use super::midi_mappings::{help_line, no_mappings};
use super::*;
use crate::model_ext::{AutomationSlot, AutomationState};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};

/// Keys work everywhere, so a preset's own mappings take none.
fn listed(auto: &AutomationState) -> Vec<&AutomationSlot> {
    auto.slots
        .iter()
        .filter(|sl| sl.preset_id.is_empty() && (!sl.key_desc.is_empty() || sl.slot_id == auto.key_learn_slot_id))
        .collect()
}

pub(super) fn build_keyboard_tab(s: &AppState, theme: &Theme, auto: &AutomationState) -> El {
    if s.midi_add_target_open {
        return add_mapping_choice(s, theme);
    }

    let slots = listed(auto);
    // Space can no longer be mapped, but an older build could have stored one.
    let stale_space = auto.slots.iter().any(|sl| sl.key_map_keys.iter().any(|k| k == " "));
    let mut list = col()
        .w_full()
        .gap(4.0)
        .child(help_line(theme, tr("midi.mappedKeysWorkAnywhereIn")))
        .children(stale_space.then(|| help_line(theme, tr("midi.aSlotIsMappedTo"))));

    if slots.is_empty() {
        list = list.child(no_mappings(theme));
    }

    for slot in slots {
        list = list.child(key_row(s, theme, auto, slot));
    }

    col()
        .key("midi/key-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pr(SCROLL_BAR_W)
        .scroll_with_bar(theme)
        .child(list.child(add_mapping_button(s, theme)))
}

fn key_row(s: &AppState, theme: &Theme, auto: &AutomationState, slot: &AutomationSlot) -> El {
    let learning = auto.key_learn_slot_id == slot.slot_id;
    let (id, clear) = (slot.slot_id.clone(), slot.slot_id.clone());
    row()
        .key(format!("midi/key-slot/{}", slot.slot_id))
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, if learning { theme.accent() } else { theme.modal_border() })
        .child(
            text(slot.label.as_str())
                .font(theme.ui_font(12.0, 600.0))
                .color(theme.modal_text())
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(slot.key_desc.as_str())
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.accent()),
        )
        .child(skinned_button(
            &format!("midi/klearn/{}", slot.slot_id),
            theme,
            &s.assets,
            if learning {
                ButtonLook::Primary
            } else {
                ButtonLook::Edged
            },
            None,
            Some(if learning {
                tr("midi.pressAKey")
            } else {
                tr("common.learn")
            }),
            None,
            24.0,
            11.0,
            false,
            move |s| {
                if s.client.ext.automation.key_learn_slot_id == id {
                    stop_learning(s);
                } else {
                    s.client.ext.automation.key_learn_slot_id = id.clone();
                    s.proto.arm_key_learn(&id);
                }
            },
        ))
        .children((!slot.key_desc.is_empty()).then(|| {
            skinned_button(
                &format!("midi/kclr/{}", slot.slot_id),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(24.0),
                24.0,
                10.0,
                false,
                move |s| {
                    s.proto
                        .send("setAutomationSlot", json!({ "slotId": clear, "keyMap": null }));
                },
            )
            .label(tr_args("midi.removeMappingFor", &[("label", &slot.label)]))
            .help(tr("midi.removeMapping"))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_a_key_controls_is_listed() {
        let slot = |id: &str, preset: &str, key: &str| AutomationSlot {
            slot_id: id.into(),
            preset_id: preset.into(),
            key_desc: key.into(),
            ..Default::default()
        };
        let mut auto = AutomationState {
            slots: vec![
                slot("default.1", "", ""),
                slot("default.2", "", "x"),
                slot("custom.1", "", ""),
                slot("preset.1", "a", ""),
            ],
            ..Default::default()
        };
        let ids = |auto: &AutomationState| -> Vec<String> { listed(auto).iter().map(|s| s.slot_id.clone()).collect() };
        assert_eq!(ids(&auto), ["default.2"]);
        auto.key_learn_slot_id = "custom.1".into();
        assert_eq!(ids(&auto), ["default.2", "custom.1"]);
    }
}

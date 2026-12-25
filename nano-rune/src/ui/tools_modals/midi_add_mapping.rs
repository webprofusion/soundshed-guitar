//! "Add mapping" on the Mappings and Keyboard tabs: everything that can be controlled, and pressing
//! one of them waits for the MIDI control or the key to give it.
use super::midi_slots::*;
use super::*;
use crate::app_state::MidiModalTab;
use crate::model_ext::{AutomationSlot, AutomationState};
use crate::text_field::TextEdit;
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use rune::tok::TextStyle;

const ROW_H: f32 = 32.0;
const TOUCH_ROW_H: f32 = 44.0;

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
            s.midi_add_target_search = TextEdit::new("");
            s.midi_edit_slot_id = None;
            stop_learning(s);

            if s.client.ext.automation.registry.is_empty() {
                s.proto.get_automation();
            }
        },
    ))
}

/// A line of the choice: a heading, or what a press maps.
#[derive(Clone)]
enum Line {
    Group(String),
    Target { address: String, label: String },
}

fn lines(s: &AppState) -> Vec<Line> {
    let wanted = s.midi_add_target_search.text.trim().to_lowercase();
    let slots = &s.client.ext.automation.slots;
    let mut out = Vec::new();
    let mut group = String::new();

    for o in target_options(&s.client) {
        // The name the mapping will have in the list, which for a default slot can differ from its target's.
        let label = global_slot(slots, &o.address)
            .map(|slot| slot.label.clone())
            .filter(|label| !label.is_empty())
            .unwrap_or(o.label);

        if !wanted
            .split_whitespace()
            .all(|word| label.to_lowercase().contains(word) || o.group.to_lowercase().contains(word))
        {
            continue;
        }

        if group != o.group {
            group = o.group;
            out.push(Line::Group(group.clone()));
        }

        out.push(Line::Target {
            address: o.address,
            label,
        });
    }

    out
}

/// The choice, in place of the tab's list while it is open.
pub(super) fn add_mapping_choice(s: &AppState, theme: &Theme) -> El {
    let lines = lines(s);
    let height = if s.client.ext.touch_controls() {
        TOUCH_ROW_H
    } else {
        ROW_H
    };
    let search = row()
        .grow(1.0)
        .min_w(0.0)
        .h(30.0)
        .px(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(
            text_input(&s.midi_add_target_search, theme.ui_font(12.0, 400.0))
                .key("midi/add-search")
                .single_line()
                .label(tr("midi.whatShouldItControl"))
                .placeholder(tr("common.search"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.midi_add_target_search),
        );
    let list = if lines.is_empty() {
        el().w_full().py(24.0).center().child(
            text(tr("app.noMatchingAutomationTargets"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text_muted()),
        )
    } else {
        let (heading, name): (TextStyle, TextStyle) =
            (theme.ui_font(11.0, 700.0).tracking(0.5), theme.ui_font(12.5, 500.0));
        let theme = theme.clone();
        let keys: Vec<String> = lines
            .iter()
            .map(|line| match line {
                Line::Group(group) => format!("midi/group/{group}"),
                Line::Target { address, .. } => format!("midi/target/{address}"),
            })
            .collect();
        col().w_full().growth(rune::GrowthSpec::default()).virtual_rows(
            lines.len(),
            height,
            move |_: &AppState, i| keys.get(i).cloned().unwrap_or_default().into(),
            move |_: &AppState, i| match lines.get(i) {
                Some(Line::Group(group)) => row().w_full().h(height).px(8.0).items_end().pb(5.0).child(
                    text(group.to_uppercase())
                        .font(heading)
                        .color(theme.modal_text_muted())
                        .truncate(),
                ),
                Some(Line::Target { address, label }) => {
                    let (at, called) = (address.clone(), label.clone());
                    row()
                        .key(format!("midi/target/{address}"))
                        .role("button")
                        .focusable(true)
                        .w_full()
                        .h(height)
                        .px(10.0)
                        .center_y()
                        .radius(6.0)
                        .hover_fill(theme.accent_tint())
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| add_mapping(s, &at, &called))
                        .child(
                            text(label.as_str())
                                .font(name)
                                .color(theme.modal_text())
                                .min_w(0.0)
                                .truncate(),
                        )
                }
                None => el(),
            },
        )
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .child(
            text(tr("midi.whatShouldItControl"))
                .font(theme.ui_font(12.5, 600.0))
                .color(theme.modal_text()),
        )
        .child(row().w_full().gap(8.0).center_y().child(search).child(skinned_button(
            "midi/add-cancel",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.cancel")),
            None,
            30.0,
            11.5,
            false,
            |s| s.midi_add_target_open = false,
        )))
        .child(
            col()
                .key("midi/add-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .pr(SCROLL_BAR_W)
                .scroll_with_bar(theme)
                .child(list),
        )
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

    fn found(s: &AppState) -> Vec<String> {
        lines(s)
            .into_iter()
            .filter_map(|line| match line {
                Line::Target { label, .. } => Some(label),
                Line::Group(_) => None,
            })
            .collect()
    }

    #[test]
    fn a_target_is_found_by_the_name_its_mapping_has() {
        let mut s = ready();
        s.midi_add_target_search = TextEdit::new("pad 1");
        assert_eq!(found(&s), ["Pad 1"]);
        s.midi_add_target_search = TextEdit::new("setlist.preset1");
        assert!(found(&s).is_empty(), "internal names are not shown, so not searched");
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

//! The setlist pads: play one, put a preset on one, swap two, clear one (`setlistPads/actions.ts`).

use super::*;
use crate::chain_layout::chain_order;
use crate::model::{
    GUID_MIXER, GUID_NAM_PEDAL, GraphNode, INPUT_NODE_ID, OUTPUT_NODE_ID, PresetSummary, is_splitter_type,
};
use crate::model_ext::SetlistBank;
use crate::ui_shared::STOMP_GROUPS;

/// A pad that switches one effect in the chain.
#[derive(Clone, Debug, PartialEq)]
pub struct StompPad {
    pub node_id: String,
    /// The kind of effect, which gives its colour and icon: "delay".
    pub kind: &'static str,
    pub on: bool,
}

/// A stomp for each of `nodes` (id, category and whether it plays) that is of a kind with stomps,
/// in their order (`setlistPads/liveRows.ts`).
pub fn stomp_pads(nodes: &[(String, String, bool)]) -> Vec<StompPad> {
    let stomp = |(id, category, on): &(String, String, bool)| {
        let of_kind = |categories: &[&str]| categories.iter().any(|c| c.eq_ignore_ascii_case(category.trim()));
        let group = STOMP_GROUPS.iter().find(|group| of_kind(group.categories))?;
        Some(StompPad {
            node_id: id.clone(),
            kind: group.id,
            on: *on,
        })
    };
    nodes.iter().filter_map(stomp).collect()
}

impl AppState {
    fn active_setlist(&self) -> Option<&SetlistBank> {
        self.client.ext.setlists.current_bank()
    }

    /// The stomps of the chain playing.
    pub fn active_stomps(&self) -> Vec<StompPad> {
        let Some(preset) = &self.client.active_preset else {
            return Vec::new();
        };
        let switchable = |n: &&GraphNode| {
            n.id != INPUT_NODE_ID
                && n.id != OUTPUT_NODE_ID
                && !is_splitter_type(&n.node_type)
                && !n.node_type.eq_ignore_ascii_case(GUID_MIXER)
        };
        // A Neural FX effect holds a pedal's capture, though its type is filed with the amps.
        let category = |n: &GraphNode| match n.node_type.eq_ignore_ascii_case(GUID_NAM_PEDAL) {
            true => "fx".to_string(),
            false => self.client.node_category(n).to_string(),
        };
        let nodes: Vec<_> = chain_order(&preset.graph)
            .iter()
            .filter_map(|id| preset.graph.nodes.iter().find(|n| n.id == *id))
            .filter(switchable)
            .map(|n| (n.id.clone(), category(n), n.enabled))
            .collect();
        stomp_pads(&nodes)
    }

    pub(super) fn preset_name_of(&self, id: &str) -> String {
        self.client
            .find_preset_summary(id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    fn pad_preset(&self, pad: usize) -> Option<String> {
        let id = self.active_setlist()?.slots.get(pad)?.trim();
        (!id.is_empty()).then(|| id.to_string())
    }

    fn say(&mut self, title: &str, message: &str) {
        self.client.set_toast(format!("{title}: {message}"));
    }

    /// What the notification on screen offers to undo.
    pub fn toast_undo(&self) -> Option<&ConfirmAction> {
        let (message, action) = self.undo_toast.as_ref()?;
        (self.client.toast.as_ref() == Some(message)).then_some(action)
    }

    /// The preset a press puts on an empty pad: the one playing, when it is one a pad can load
    /// again. A preset never saved and a preview are not in the library.
    pub fn preset_for_empty_pad(&self) -> Option<&PresetSummary> {
        if self.client.active_preset_created {
            return None;
        }

        self.client.find_preset_summary(&self.client.active_preset_id)
    }

    /// Plays the pad's preset; an empty pad takes the preset playing.
    pub fn play_setlist_pad(&mut self, pad: usize) {
        if self.pad_preset(pad).is_some() {
            self.request_preset_action(PendingPresetAction::SelectSetlistCursor(pad));
        } else {
            self.fill_empty_pad(pad);
        }
    }

    /// Puts the preset playing on an empty pad. The message offers to take it off again.
    fn fill_empty_pad(&mut self, pad: usize) {
        let Some(bank) = self.active_setlist().map(|b| b.id.clone()) else {
            return;
        };

        let Some((id, name)) = self.preset_for_empty_pad().map(|p| (p.id.clone(), p.name.clone())) else {
            self.client.set_toast(tr("setlist.saveAPresetThenPress"));
            return;
        };

        self.put_preset_on_pad(&bank, pad, &id, &name);
        let on = tr_args("setlist.pad", &[("draftPadIndex", &(pad + 1)), ("label", &name)]);
        self.client.set_toast(on.as_str());
        self.undo_toast = Some((on, ConfirmAction::UndoFillPad(bank, pad, id)));
    }

    /// Empties the pad again, unless it has been given something else since.
    pub(super) fn undo_fill_pad(&mut self, bank_id: &str, pad: usize, preset_id: &str) {
        let banks = &self.client.ext.setlists.banks;
        let on_pad = banks.iter().find(|b| b.id == bank_id).and_then(|b| b.slots.get(pad));

        if on_pad.is_some_and(|id| id == preset_id) {
            self.clear_pad(bank_id, pad);
        }
    }

    /// A short press on a pad's save button: it plays the pad and says that holding assigns.
    pub fn tap_pad_save(&mut self, pad: usize) {
        if self.pad_preset(pad).is_some() {
            self.play_setlist_pad(pad);
        }

        self.say(tr("setlist.holdToAssign"), tr("setlist.pressAndHoldTheSave"));
    }

    /// Puts the active preset on the pad, asking first when it would replace another.
    pub fn assign_active_preset_to_pad(&mut self, pad: usize) {
        let preset_id = self.client.active_preset_id.clone();

        if preset_id.is_empty() {
            self.say(tr("presets.noPresetSelected"), tr("setlist.chooseAPresetInThe"));
            return;
        }

        self.assign_preset_to_pad(pad, &preset_id);
    }

    /// Puts a preset on the pad, asking first when it would replace another.
    pub fn assign_preset_to_pad(&mut self, pad: usize, preset_id: &str) {
        let preset_id = preset_id.to_string();

        let Some(bank_id) = self.active_setlist().map(|b| b.id.clone()) else {
            return;
        };
        let name = self.preset_name_of(&preset_id);

        match self.pad_preset(pad) {
            Some(old) if old == preset_id => {
                let uses = tr_args("setlist.padAlreadyUses", &[("index", &(pad + 1)), ("presetId", &name)]);
                self.say(tr("setlist.pathUnchanged"), &uses);
            }
            Some(old) => {
                let old = self.preset_name_of(&old);
                self.ask_confirm(
                    tr("setlist.replaceSetlistPath"),
                    tr_args(
                        "setlist.replacePadFromTo",
                        &[("index", &(pad + 1)), ("existingPresetId", &old), ("presetId", &name)],
                    ),
                    tr("common.replace2"),
                    ConfirmAction::OverwriteSetlistPad(bank_id, pad, preset_id, name),
                );
            }
            None => self.put_preset_on_pad(&bank_id, pad, &preset_id, &name),
        }
    }

    /// Sends the pad's new preset and shows it at once; the engine's `setlists` reply confirms it.
    pub(super) fn put_preset_on_pad(&mut self, bank_id: &str, pad: usize, preset_id: &str, name: &str) {
        self.proto.set_setlist_slot(bank_id, pad, preset_id);

        if let Some(bank) = self.client.ext.setlists.banks.iter_mut().find(|b| b.id == bank_id) {
            if bank.slots.len() <= pad {
                bank.slots.resize(pad + 1, String::new());
            }

            bank.slots[pad] = preset_id.to_string();
        }

        let on = tr_args("setlist.pad", &[("draftPadIndex", &(pad + 1)), ("label", &name)]);
        self.say(tr("setlist.pathSaved"), &on);
    }

    /// The Setlist page's pad `from` dropped on pad `to`: the two trade presets, and the mark on the
    /// current pad goes with its preset. The engine's `setlists` reply confirms it.
    pub fn swap_setlist_pads(&mut self, bank_id: &str, from: usize, to: usize) {
        let sl = &mut self.client.ext.setlists;

        let Some(bank) = sl.banks.iter_mut().find(|b| b.id == bank_id) else {
            return;
        };

        if from == to || from >= bank.slots.len() {
            return;
        }

        if bank.slots.len() <= to {
            bank.slots.resize(to + 1, String::new());
        }

        bank.slots.swap(from, to);

        if sl.active_setlist_id == bank_id {
            match usize::try_from(sl.cursor_index) {
                Ok(at) if at == from => sl.cursor_index = to as _,
                Ok(at) if at == to => sl.cursor_index = from as _,
                _ => {}
            }
        }

        self.proto.swap_setlist_slots(bank_id, from, to);
    }

    /// A preset dropped beside the pads: onto the first empty one, past those shown when all are taken.
    pub fn add_preset_to_bank(&mut self, preset_id: &str) {
        let sl = &self.client.ext.setlists;
        let shown = sl.pads_shown();
        let slots = self.active_setlist().map(|b| b.slots.as_slice()).unwrap_or_default();
        let pad = slots.iter().position(|p| p.trim().is_empty()).unwrap_or(slots.len());

        self.assign_preset_to_pad(pad, preset_id);

        if pad >= shown && self.pad_preset(pad).is_some() {
            let added = tr_args("setlist.addedAsPathShowMore", &[("index", &(pad + 1))]);
            self.say(tr("setlist.allPadsInUse"), &added);
        }
    }

    /// Empties a pad at once; the engine's `setlists` reply confirms it.
    pub fn clear_pad(&mut self, bank_id: &str, pad: usize) {
        self.proto.set_setlist_slot(bank_id, pad, "");

        let bank = self.client.ext.setlists.banks.iter_mut().find(|b| b.id == bank_id);

        if let Some(slot) = bank.and_then(|b| b.slots.get_mut(pad)) {
            slot.clear();
        }

        let emptied = tr_args("setlist.padIsNowEmpty", &[("index", &(pad + 1))]);
        self.say(tr("setlist.assignmentCleared"), &emptied);
    }

    /// Delete on the Setlist page: asks to clear the pad that plays. False when it holds nothing.
    pub fn ask_clear_current_pad(&mut self) -> bool {
        if self.client.ext.setlists.effects_mode {
            return false;
        }

        let pad = self.client.ext.setlists.cursor_index.max(0) as usize;

        let (Some(bank), Some(preset)) = (self.active_setlist().map(|b| b.id.clone()), self.pad_preset(pad)) else {
            return false;
        };
        let name = self.preset_name_of(&preset);
        self.ask_confirm(
            tr("setlist.clearPadAssignment"),
            tr_args(
                "setlist.clearPadAssignmentFor",
                &[("index", &(pad + 1)), ("presetId", &name)],
            ),
            tr("common.clear"),
            ConfirmAction::ClearSetlistPad(bank, pad),
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_bank() -> AppState {
        let mut s = AppState::for_tests();
        s.client.ext.setlists.banks = vec![SetlistBank {
            id: "b1".into(),
            slots: vec!["p1".into(), String::new()],
            ..Default::default()
        }];
        s.client.ext.setlists.active_setlist_id = "b1".into();
        s.client.ext.setlists.cursor_index = 0;
        s.client.active_preset_id = "p2".into();
        s.client.active_preset_created = false;
        s.client.preset_list = vec![PresetSummary {
            id: "p2".into(),
            name: "Lead".into(),
            ..Default::default()
        }];
        s
    }

    #[test]
    fn a_press_puts_the_preset_playing_on_an_empty_pad_and_undo_takes_it_off() {
        let slot = |s: &AppState| s.client.ext.setlists.banks[0].slots[1].clone();
        let mut s = with_bank();
        s.play_setlist_pad(1);
        assert_eq!(slot(&s), "p2");
        let undo = s.toast_undo().cloned().expect("offers Undo");
        s.execute_confirm_action(undo.clone());
        assert_eq!(slot(&s), "");
        assert!(s.toast_undo().is_none(), "another message is up now");

        // Given another preset meanwhile, the pad keeps it.
        s.client.ext.setlists.banks[0].slots[1] = "p3".into();
        s.execute_confirm_action(undo);
        assert_eq!(slot(&s), "p3");
    }

    #[test]
    fn an_empty_pad_does_not_take_a_preset_it_could_not_load_again() {
        let mut s = with_bank();
        s.client.active_preset_created = true;
        s.play_setlist_pad(1);
        assert_eq!(s.client.ext.setlists.banks[0].slots[1], "");

        s.client.active_preset_created = false;
        s.client.active_preset_id = "preview-9".into();
        s.play_setlist_pad(1);
        assert_eq!(s.client.ext.setlists.banks[0].slots[1], "");
        assert_eq!(s.client.toast.as_deref(), Some(tr("setlist.saveAPresetThenPress")));
        assert!(s.toast_undo().is_none());
    }

    #[test]
    fn an_empty_pad_takes_the_preset_and_a_full_one_asks() {
        let mut s = with_bank();
        s.assign_active_preset_to_pad(1);
        assert_eq!(s.client.ext.setlists.banks[0].slots[1], "p2");
        assert!(s.confirm_modal.is_none());

        s.assign_active_preset_to_pad(0);
        assert_eq!(s.client.ext.setlists.banks[0].slots[0], "p1");
        let action = s.confirm_modal.take().map(|c| c.action);
        assert!(matches!(action, Some(ConfirmAction::OverwriteSetlistPad(_, 0, id, _)) if id == "p2"));
    }

    #[test]
    fn delete_asks_to_clear_the_pad_that_plays() {
        let mut s = with_bank();
        assert!(s.ask_clear_current_pad());
        let action = s.confirm_modal.take().map(|c| c.action);
        assert!(matches!(action, Some(ConfirmAction::ClearSetlistPad(bank, 0)) if bank == "b1"));

        s.client.ext.setlists.cursor_index = 1;
        assert!(!s.ask_clear_current_pad());
    }

    #[test]
    fn dragged_pads_trade_presets_and_the_mark_goes_with_its_preset() {
        let mut s = with_bank();
        s.client.ext.setlists.banks[0].slots = ["p1", "p2", "p3", "p4"].map(String::from).to_vec();
        s.client.ext.setlists.cursor_index = 3;
        s.swap_setlist_pads("b1", 3, 1);
        assert_eq!(s.client.ext.setlists.banks[0].slots, ["p1", "p4", "p3", "p2"]);
        assert_eq!(s.client.ext.setlists.cursor_index, 1);

        // Onto an empty pad past the setlist's end.
        s.swap_setlist_pads("b1", 0, 5);
        assert_eq!(s.client.ext.setlists.banks[0].slots, ["", "p4", "p3", "p2", "", "p1"]);
        assert_eq!(s.client.ext.setlists.cursor_index, 1);
    }

    #[test]
    fn a_tap_on_save_assigns_nothing() {
        let mut s = with_bank();
        s.tap_pad_save(1);
        assert_eq!(s.client.ext.setlists.banks[0].slots[1], "");
        assert!(s.client.toast.is_some());
    }

    #[test]
    fn a_preset_dropped_beside_the_pads_takes_the_first_empty_one() {
        let mut s = with_bank();
        s.add_preset_to_bank("p3");
        assert_eq!(s.client.ext.setlists.banks[0].slots, ["p1", "p3"]);

        s.add_preset_to_bank("p4");
        assert_eq!(s.client.ext.setlists.banks[0].slots, ["p1", "p3", "p4"]);

        s.clear_pad("b1", 0);
        assert_eq!(s.client.ext.setlists.banks[0].slots, ["", "p3", "p4"]);
    }
}

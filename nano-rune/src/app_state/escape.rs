//! What Escape does.

use super::*;

impl AppState {
    /// Undoes the innermost thing that is open or under way, and nothing under it. `typing` when a
    /// text field has the keyboard. False when there was nothing.
    pub fn escape(&mut self, typing: bool) -> bool {
        let automation = &mut self.client.ext.automation;

        if !automation.key_learn_slot_id.is_empty() {
            automation.key_learn_slot_id.clear();
            self.proto.arm_key_learn("");
            return true;
        }

        if !automation.midi_learn_slot_id.is_empty() {
            automation.midi_learn_slot_id.clear();
            self.proto.cancel_midi_learn();
            return true;
        }

        if self.dropdown.take().is_some() {
            return true;
        }

        if self.layout_designer.open
            && (self.is_wide() || self.dialog_page() == Some(DialogPage::LayoutDesigner))
            && !self.command_palette_open
            && self.confirm_modal.is_none()
            && !self.panel_overlay_open()
            && self.editing_knob.is_none()
        {
            return crate::ui::designers::layout_designer_escape(self, typing);
        }

        // A value or name being typed goes back, and what it is in stays open.
        if self.editing_knob.take().is_some()
            || self.effect_rename_node_id.take().is_some()
            || self.scene_rename_id.take().is_some()
        {
            return true;
        }

        if self.setlist_bank_editor_open() {
            self.setlist_editing_bank = None;
            return true;
        }

        if self.close_top_layer() {
            return true;
        }

        if self.page == Page::Jam && self.jam_section == JamSection::PracticeTool {
            if self.pt_editing_loop_idx.take().is_some() {
                return true;
            }

            if self.client.ext.practice.active_loop_idx.is_some() {
                self.let_go_of_practice_loop();
                return true;
            }
        }

        if self.page == Page::Tones
            && self.tones_tab == TonesTab::Tone3000
            && self.client.ext.t3k_selected_tone.take().is_some()
        {
            return true;
        }

        if self.on_effect_sub_view() {
            self.page = Page::Chain;
            return true;
        }

        if self.page == Page::Tuner {
            self.close_tuner();
            return true;
        }

        if self.page == Page::Settings {
            self.page = self.page_before_settings;
            return true;
        }

        false
    }
}

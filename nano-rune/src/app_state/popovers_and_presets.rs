use super::*;

impl AppState {
    pub fn toggle_settings(&mut self) {
        self.close_all_popovers();

        if self.page == Page::Settings {
            self.page = self.page_before_settings;
        } else {
            self.page_before_settings = self.page_to_come_back_to();
            self.page = Page::Settings;
            self.open_first_settings_tab();
        }
    }

    /// Settings opens on Audio & MIDI in the standalone app, until another tab has been chosen.
    fn open_first_settings_tab(&mut self) {
        if self.settings_tab_chosen() || !self.client.ext.environment.audio_device_settings {
            return;
        }

        self.settings_tab = SettingsTab::AudioMidi;
        self.proto.audio_device_action("getState", serde_json::json!({}));
        self.proto
            .audio_device_action("watchLevels", serde_json::json!({ "enabled": true }));
    }

    /// Closes what is open, but not the Controls sheet: for the flyouts opened from its controls.
    pub fn close_popovers_over_controls(&mut self) {
        let sheet = self.controls_sheet_open;
        self.close_all_popovers();
        self.controls_sheet_open = sheet;
    }

    /// Closes what is open over the page. The dialogs a small window shows as pages stay: the
    /// navigation and their own buttons close them, asking about changes.
    pub fn close_all_popovers(&mut self) {
        let pages = !self.is_wide();
        let was_midi = self.midi_modal_open && !pages;
        let was_tuner = self.tuner_modal_open;
        let was_out_status = self.output_status_flyout_open;
        let was_riff_modal = self.jam_riff_capture_open;
        let was_il_modal = self.input_levelling_modal_open;
        self.preset_chooser_open = false;
        self.preset_chooser_menu = None;
        self.client.loading_preset_id.clear();
        self.new_preset_menu_open = false;
        self.preset_extra_menu_open = false;
        self.save_preset_modal_open = false;
        self.multi_rig_save_modal_open = false;
        self.stay_put();
        self.save_preset_folder_open = false;
        self.looper_projects_open = false;
        self.looper_options_open = false;
        self.looper_export_open = false;
        self.layout_picker_open = false;
        self.editing_knob = None;
        self.confirm_modal = None;
        self.command_palette_open = false;
        self.audio_dropdown_open = None;
        self.dropdown = None;
        self.lib_ui.popover = None;
        self.sg_setup_open = false;
        self.sg_custom_prog_open = false;
        self.namz_import_open = false;
        self.layout_designer.image_pick = None;
        self.tuner_ref_edit = TextEdit::new("");
        self.metronome_bpm_field = TextEdit::new("");
        self.theme_flyout_open = false;
        self.controls_sheet_open = false;
        self.options_sheet_open = false;
        self.input_levelling_flyout_open = false;
        self.input_levelling_modal_open = false;

        if was_il_modal {
            self.after_input_levelling_modal_closed();
        }

        self.input_mode_flyout_open = false;
        self.gate_settings_flyout_open = false;
        self.transpose_flyout_open = false;
        self.output_status_flyout_open = false;

        if was_out_status {
            self.after_output_status_closed();
        }

        self.bpm_popover_open = false;
        self.demo_clip_menu_open = false;
        self.record_menu_open = false;
        self.metronome_modal_open = false;

        if was_midi {
            self.after_midi_modal_closed();
        }

        if was_tuner {
            self.close_tuner();
        }

        self.jam_riff_capture_open = false;

        if was_riff_modal {
            self.after_riff_capture_closed();
        }

        self.effect_presets_menu_open = false;
        self.effect_picker = None;
        self.context_menu = None;
        self.enum_menu = None;
        self.midi_learn_menu = None;
        self.update_modal_open = false;
        self.ts_auth_modal_open = false;
        self.sharing.terms_open = false;
        self.sharing.admin = None;
        self.practice_eq_modal_open = false;
        self.pt_mix_open = false;

        self.midi_add_target_open = false;

        if pages {
            return;
        }

        self.preset_details_id = None;
        self.global_eq_open = false;
        self.midi_modal_open = false;
        self.resource_picker = None;
        self.resource_picker_for_cab_match = false;
        self.ts_publish_modal_open = false;
        self.ts_pack_modal_open = false;

        // The layout designer asks before it closes, and stays over what its preview opens. What it
        // was opened from stays under it.
        if !crate::ui::designers::layout_designer_in_use(&self.layout_designer) {
            self.blend_editor.open = false;
            self.composite_editor.open = false;
            self.layout_designer.open = false;
        }

        self.wasm_designer.open = false;
        self.client.ext.community_pack_detail = None;
        self.client.ext.community_item_detail = None;
        self.client.ext.community_item_detail_data = crate::model_ext::CommunityItemDetailData::default();
    }

    pub(super) fn after_input_levelling_modal_closed(&mut self) {
        self.proto.stop_input_levelling_training();
    }

    pub(super) fn after_output_status_closed(&mut self) {
        self.proto.stop_loudness_watch(1);
    }

    pub(super) fn after_midi_modal_closed(&mut self) {
        self.proto
            .send("setMidiLogEnabled", serde_json::json!({ "enabled": false }));
        self.proto.cancel_midi_learn();
        self.proto.arm_key_learn("");
        self.client.ext.automation.midi_learn_slot_id.clear();
        self.client.ext.automation.key_learn_slot_id.clear();
    }

    pub(super) fn after_riff_capture_closed(&mut self) {
        if self.client.ext.riffs.capture.active || self.client.ext.riffs.capture.armed {
            self.proto.stop_riff_capture();
            self.proto.send("setMetronome", serde_json::json!({ "enabled": false }));
        }

        if !self.client.ext.riffs.playing_take_id.is_empty() || self.client.demo_playing {
            self.proto.stop_demo_audio();
            self.client.ext.riffs.playing_take_id.clear();
        }
    }

    /// Closes the topmost open popover, menu or modal, as Escape does: the last that `ui::shell`
    /// draws, so a menu opened from a modal closes and leaves the modal. False when none is open.
    pub fn close_top_layer(&mut self) -> bool {
        // In a small window the large dialogs are pages under all of the rest.
        let wide = self.is_wide();

        macro_rules! close {
            ($open:expr, $shut:expr) => {
                if $open {
                    $shut;
                    return true;
                }
            };
        }
        close!(self.audio_dropdown_open.is_some(), self.audio_dropdown_open = None);
        close!(self.dropdown.is_some(), self.dropdown = None);
        close!(self.sg_setup_open, self.sg_setup_open = false);
        close!(self.sg_custom_prog_open, self.close_form(OpenForm::Progression));
        close!(self.namz_import_open, self.namz_import_open = false);
        close!(self.confirm_modal.is_some(), self.cancel_confirm());

        if crate::ui::library::view::close_top(self) {
            return true;
        }

        close!(self.midi_add_target_open, self.midi_add_target_open = false);
        close!(self.save_preset_folder_open, self.save_preset_folder_open = false);
        close!(
            self.layout_designer.image_pick.is_some(),
            self.layout_designer.image_pick = None
        );
        close!(self.looper_projects_open, self.looper_projects_open = false);
        close!(self.looper_options_open, self.looper_options_open = false);
        close!(self.looper_export_open, self.looper_export_open = false);
        close!(self.command_palette_open, self.command_palette_open = false);
        close!(
            self.client.ext.other_input_hint.suggested_mode.is_some(),
            self.dismiss_other_input_hint()
        );
        close!(
            wide && self.wasm_designer.open,
            self.close_dialog(DialogPage::CustomEffect)
        );
        // What the layout designer's preview opened is over it and what it came from, and closes first.
        let over_designer = self.layout_designer.open && self.panel_overlay_open();
        close!(
            wide && self.layout_designer.open && !over_designer,
            self.close_dialog(DialogPage::LayoutDesigner)
        );
        close!(
            wide && self.composite_editor.open && !over_designer,
            self.close_dialog(DialogPage::Composite)
        );
        close!(
            // The model browser it opened is over it, and closes first.
            wide && self.blend_editor.open && self.resource_picker.is_none() && !over_designer,
            self.close_dialog(DialogPage::Blend)
        );
        // Over the EQ dialogs, whose shapes it picks.
        close!(self.enum_menu.is_some(), self.enum_menu = None);
        close!(self.practice_eq_modal_open, self.practice_eq_modal_open = false);
        close!(self.pt_mix_open, self.pt_mix_open = false);
        close!(
            wide && self.client.ext.community_item_detail.is_some(),
            self.close_dialog(DialogPage::CommunityDetails)
        );
        close!(
            wide && self.client.ext.community_pack_detail.is_some(),
            self.close_dialog(DialogPage::PackDetail)
        );
        close!(self.sharing.admin.is_some(), self.close_form(OpenForm::SharingAdmin));
        close!(self.sharing.terms_open, self.sharing.terms_open = false);
        close!(wide && self.ts_pack_modal_open, self.close_dialog(DialogPage::Pack));
        close!(
            wide && self.ts_publish_modal_open,
            self.close_dialog(DialogPage::Publish)
        );
        close!(self.ts_auth_modal_open, self.close_form(OpenForm::Account));
        close!(self.update_modal_open, self.update_modal_open = false);
        close!(self.layout_picker_open, self.layout_picker_open = false);
        close!(self.midi_learn_menu.is_some(), self.midi_learn_menu = None);
        close!(self.context_menu.is_some(), self.context_menu = None);
        close!(self.effect_presets_menu_open, self.effect_presets_menu_open = false);
        close!(
            wide && self.resource_picker.is_some(),
            self.close_dialog(DialogPage::ResourcePicker)
        );
        close!(self.effect_picker.is_some(), self.effect_picker = None);
        close!(self.jam_riff_capture_open, self.request_close_riff());
        close!(self.midi_edit_slot_id.is_some(), self.midi_edit_slot_id = None);
        close!(wide && self.midi_modal_open, self.close_dialog(DialogPage::Midi));
        close!(self.metronome_modal_open, {
            self.metronome_modal_open = false;
            self.metronome_bpm_field = TextEdit::new("");
        });
        close!(self.tuner_modal_open, self.close_tuner());
        close!(wide && self.global_eq_open, self.close_dialog(DialogPage::GlobalEq));
        close!(self.options_sheet_open, self.options_sheet_open = false);
        close!(self.theme_flyout_open, self.theme_flyout_open = false);
        close!(self.demo_clip_menu_open, self.demo_clip_menu_open = false);
        close!(self.record_menu_open, self.record_menu_open = false);
        close!(self.bpm_popover_open, self.bpm_popover_open = false);
        close!(self.output_status_flyout_open, {
            self.output_status_flyout_open = false;
            self.after_output_status_closed();
        });
        close!(self.gate_settings_flyout_open, self.gate_settings_flyout_open = false);
        close!(self.transpose_flyout_open, self.transpose_flyout_open = false);
        close!(self.input_levelling_modal_open, self.close_form(OpenForm::InputProfile));
        close!(
            self.input_levelling_flyout_open,
            self.input_levelling_flyout_open = false
        );
        close!(self.input_mode_flyout_open, self.input_mode_flyout_open = false);
        // After the flyouts it opens over itself.
        close!(self.controls_sheet_open, self.controls_sheet_open = false);
        close!(
            wide && self.preset_details_id.is_some(),
            self.close_dialog(DialogPage::PresetDetails)
        );
        close!(self.multi_rig_save_modal_open, self.close_form(OpenForm::MultiRig));
        close!(self.save_preset_modal_open, self.close_form(OpenForm::SavePreset));
        close!(self.preset_extra_menu_open, self.preset_extra_menu_open = false);
        close!(self.new_preset_menu_open, self.new_preset_menu_open = false);
        close!(self.preset_chooser_menu.is_some(), self.preset_chooser_menu = None);
        close!(self.preset_chooser_open, {
            self.preset_chooser_open = false;
            self.client.loading_preset_id.clear();
        });
        self.dialog_page().map(|page| self.close_dialog(page)).is_some()
    }

    pub fn open_preset_details(&mut self, preset_id: &str) {
        self.forget_dialog_page(DialogPage::PresetDetails);
        self.preset_details_id = Some(preset_id.to_string());
        self.preset_details_scene_idx = 0;

        if let Some(active) = self.client.active_preset.as_ref().filter(|p| p.id == preset_id) {
            if let Some(idx) = active.scenes.iter().position(|sc| sc.id == self.client.active_scene_id) {
                self.preset_details_scene_idx = idx;
            }

            self.client.ext.inspected_preset = Some(active.clone());
        } else {
            self.client.ext.inspected_preset = None;
            self.client.ext.inspected_preset_errors.remove(preset_id);
            self.proto.get_preset_by_id(preset_id);
        }
    }

    pub fn open_community_item_detail(&mut self, item: crate::model_ext::CommunityItem) {
        let iid = item.id.clone();
        self.community_detail_scene_idx = 0;
        self.preset_details_chain_scroll_x = 0.0;
        self.preset_details_chain_drag_origin = None;
        self.forget_dialog_page(DialogPage::CommunityDetails);
        self.client.ext.community_item_detail = Some(item);
        self.client.ext.community_item_detail_data = crate::model_ext::CommunityItemDetailData {
            item_id: iid.clone(),
            loading: true,
            ..Default::default()
        };
        self.proto
            .tone_sharing_action(serde_json::json!({ "action": "fetchItemDetail", "itemId": iid }));
    }

    pub fn stop_community_preview(&mut self) {
        if self.client.demo_playing {
            self.client.demo_playing = false;
            self.proto.stop_demo_audio();
        }

        let ext = &mut self.client.ext;
        let pending = std::mem::take(&mut ext.previewing_community_item_id);
        let loaded = ext
            .previewing_community_confirmed
            .take()
            .is_some_and(|(id, _)| id == pending);
        ext.previewing_community_title.clear();
        ext.preview_play_demo_pending = None;
        ext.preview_play_demo_now = None;
        let restore = std::mem::take(&mut ext.prior_preset_before_preview);
        // A preview still downloading may load after this: `preview_cancelled` undoes it then.
        ext.preview_cancelled =
            (!pending.is_empty() && !loaded && !restore.is_empty()).then(|| (pending, restore.clone()));

        if !restore.is_empty() {
            self.proto.load_preset(&restore);
        }
    }

    /// Loads community item `item_id` for preview, keeping the preset to go back to when none is
    /// being previewed yet. Prompts to save/discard first if the active preset has unsaved edits.
    pub fn start_community_preview(&mut self, item_id: &str, title: &str) {
        if self.client.ext.prior_preset_before_preview.is_empty() && self.client.any_rig_unsaved() {
            self.request_preset_action(PendingPresetAction::PreviewCommunityItem(
                item_id.to_string(),
                title.to_string(),
            ));
            return;
        }

        self.start_community_preview_unchecked(item_id, title);
    }

    pub(super) fn start_community_preview_unchecked(&mut self, item_id: &str, title: &str) {
        let ext = &mut self.client.ext;

        if ext.prior_preset_before_preview.is_empty() {
            ext.prior_preset_before_preview = self.client.active_preset_id.clone();
        }

        ext.previewing_community_item_id = item_id.to_string();
        ext.previewing_community_title = title.to_string();
        self.proto.send(
            "previewCommunityItem",
            serde_json::json!({ "itemId": item_id, "title": title }),
        );
    }

    pub fn select_node(&mut self, node_id: String) {
        self.selected_node_id = node_id.clone();
        self.effect_tab_advanced = false;
        self.effect_presets_menu_open = false;
        self.enum_menu = None;
        self.context_menu = None;

        if !self.is_split() {
            self.page = Page::Effect;
        }

        self.request_response_if_needed();
    }

    pub fn ensure_valid_selection(&mut self) {
        self.close_lost_fx_picker();

        let valid = self.client.active_preset.as_ref().is_some_and(|p| {
            self.selected_node_id == INPUT_NODE_ID
                || self.selected_node_id == OUTPUT_NODE_ID
                || p.graph.find_node(&self.selected_node_id).is_some()
        });

        if !valid {
            self.selected_node_id = pick_initial_node(&self.client);
            self.effect_tab_advanced = false;
        }
    }

    pub fn request_response_if_needed(&mut self) {
        if self.selected_node_id.is_empty()
            || self.selected_node_id == INPUT_NODE_ID
            || self.selected_node_id == OUTPUT_NODE_ID
        {
            return;
        }

        let sig = self
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&self.selected_node_id))
            .map(|n| {
                // A hash, not text: this runs for every message of levels.
                use std::hash::{DefaultHasher, Hash, Hasher};
                let mut h = DefaultHasher::new();
                (&n.id, &n.node_type).hash(&mut h);

                for (k, v) in &n.params {
                    // To a thousandth: smaller changes don't show in the curve.
                    (k, (*v * 1000.0).round() as i64).hash(&mut h);
                }

                for i in 0..2 {
                    n.resource_at(i).map(|r| (&r.resource_id, &r.file_path)).hash(&mut h);
                }

                h.finish()
            })
            .unwrap_or_default();

        if sig != self.last_response_sig || self.selected_node_id != self.last_response_node_id {
            self.last_response_node_id = self.selected_node_id.clone();
            self.last_response_sig = sig;

            if let Some(node) = self
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&self.selected_node_id))
            {
                self.proto.request_effect_response_for(node);

                if Self::node_needs_spectrum(&node.node_type) {
                    self.proto.watch_spectrum("preset", &node.id);
                    self.last_spectrum_watch_key = format!("preset::{}", node.id);
                } else if !self.last_spectrum_watch_key.is_empty() && !self.global_eq_open {
                    self.proto.stop_spectrum_watch();
                    self.last_spectrum_watch_key.clear();
                }

                if node.node_type.eq_ignore_ascii_case(GUID_IR_CAB) {
                    let ir_a = node.resource_at(0);
                    let ir_b = node.resource_at(1);
                    // An IR from a file has a path and no id.
                    let [a_id, b_id] =
                        [ir_a, ir_b].map(|r| r.map_or(String::new(), |r| format!("{}{}", r.resource_id, r.file_path)));

                    if !a_id.is_empty() || !b_id.is_empty() {
                        let ia_sig = format!("{a_id}|{b_id}");

                        if ia_sig != self.last_ir_align_sig {
                            self.last_ir_align_sig = ia_sig;
                            self.client.ext.ir_alignment = crate::model_ext::IrAlignmentData::default();
                            self.proto.analyze_ir_alignment(ir_a, ir_b);
                        }

                        let off = node.param("slotBOffset", 0.0);
                        self.proto
                            .request_ir_alignment_response(ir_a, ir_b, off, serde_json::json!(node.params));
                    }
                }
            }
        }
    }

    /// Asks for the global Pickup Match's curve while its tab is open, once for each change.
    pub fn request_pickup_response_if_needed(&mut self) {
        if !self.input_levelling_flyout_open
            || self.input_levelling_tab != InputLevellingTab::PickupMatch
            || !self.client.ext.feature_enabled("pickupMatch")
        {
            return;
        }

        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();

        for (k, v) in &self.client.global_chain.pickup_params {
            (k, v.to_bits()).hash(&mut h);
        }

        let sig = h.finish();

        if sig != self.last_pickup_response_sig {
            self.last_pickup_response_sig = sig;
            self.proto
                .request_effect_response_for(&self.client.global_chain.pickup_node());
        }
    }

    pub fn node_needs_spectrum(node_type: &str) -> bool {
        node_type.eq_ignore_ascii_case(GUID_PARAMETRIC_EQ)
            || node_type.eq_ignore_ascii_case(GUID_GRAPHIC_EQ)
            || node_type.eq_ignore_ascii_case(GUID_IR_CAB)
            || node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB)
            || node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PICKUP_MATCH)
            || node_type.eq_ignore_ascii_case(crate::model_ext::GUID_MULTIBAND_COMP)
            || node_type.eq_ignore_ascii_case(crate::model_ext::GUID_MULTIBAND_DIST)
    }

    /// Whether something the effect panel's controls open is open. The layout designer's preview opens
    /// it too, over the designer.
    pub fn panel_overlay_open(&self) -> bool {
        self.resource_picker.is_some()
            || self.effect_presets_menu_open
            || self.context_menu.is_some()
            || self.midi_learn_menu.is_some()
            || self.enum_menu.is_some()
    }

    pub fn is_heavy_modal_open(&self) -> bool {
        self.preset_chooser_open
            || self.save_preset_modal_open
            || self.preset_details_id.is_some()
            || self.multi_rig_save_modal_open
            || (self.effect_picker.is_some() && !self.fx_picker_docked())
            || self.resource_picker.is_some()
            || crate::ui::library::view::dialog_open(self)
            || self.theme_flyout_open
            || self.tuner_modal_open
            || self.global_eq_open
            || self.midi_modal_open
            || self.metronome_modal_open
            || self.layout_picker_open
            || self.confirm_modal.as_ref().is_some_and(|c| c.save.is_some())
            || self.update_modal_open
            || self.ts_auth_modal_open
            || self.ts_publish_modal_open
            || self.ts_pack_modal_open
            || self.sharing.terms_open
            || self.sharing.admin.is_some()
            || self.jam_riff_capture_open
            || self.input_levelling_modal_open
            || self.controls_sheet_open
            || self.options_sheet_open
            || self.blend_editor.open
            || self.composite_editor.open
            || self.layout_designer.open
            || self.wasm_designer.open
            || self.practice_eq_modal_open
            || self.client.ext.community_pack_detail.is_some()
            || self.client.ext.community_item_detail.is_some()
            || self.confirm_modal.is_some()
            || self.command_palette_open
    }

    pub fn dismiss_other_input_hint(&mut self) {
        let h = &mut self.client.ext.other_input_hint;

        if let Some(sugg) = h.suggested_mode.take()
            && !h.source_mode.is_empty()
        {
            h.dismissed_pair = Some(format!("{}->{sugg}", h.source_mode));
        }
    }

    pub fn hide_other_input_hint(&mut self) {
        self.client.ext.other_input_hint.suggested_mode = None;
    }

    /// Gatekeeper for everything that replaces what is playing: asks first when any rig has
    /// unsaved edits, on screen or not.
    pub fn request_preset_action(&mut self, action: PendingPresetAction) {
        self.settle_edits_then(None, ConfirmAction::Preset(action));
    }

    pub fn execute_preset_action(&mut self, action: PendingPresetAction) {
        self.client.let_edits_go();

        match action {
            PendingPresetAction::LoadPreset(id) => {
                if id != self.client.active_preset_id {
                    self.client.loading_preset_id = id.clone();
                }

                self.proto.load_preset(&id);
                self.preset_details_id = None;
            }
            PendingPresetAction::LoadPresetWithScene(id, scene_id) => {
                if id != self.client.active_preset_id {
                    self.client.loading_preset_id = id.clone();
                }

                self.proto.load_preset_with_scene(&id, &scene_id);
                self.preset_details_id = None;
            }
            PendingPresetAction::AuditionPreset(id, scene_id) => {
                if id != self.client.active_preset_id {
                    self.client.loading_preset_id = id.clone();
                }

                if scene_id.is_empty() {
                    self.proto.load_preset(&id);
                } else {
                    self.proto.load_preset_with_scene(&id, &scene_id);
                }

                self.client.demo_playing = true;
                self.proto.play_demo_source(&mut self.client);
            }
            PendingPresetAction::PreviewCommunityItem(item_id, title) => {
                self.start_community_preview_unchecked(&item_id, &title);
            }
            PendingPresetAction::StepPreset(delta) => {
                if let Some(id) = self.stepped_preset(delta as isize) {
                    self.proto.load_preset(&id);
                }
            }
            PendingPresetAction::RandomPreset => {
                let fld = self.preset_chooser_folder.clone();
                self.proto.load_random_preset(&self.client, &fld);
            }
            PendingPresetAction::NewPreset(cfg) => {
                if cfg.is_empty() {
                    self.proto.new_preset();
                } else {
                    self.proto.new_preset_with(&cfg);
                }

                self.new_preset_menu_open = false;
            }
            PendingPresetAction::TrailNav(pos) => {
                if let Some(id) = self.client.preset_trail.get(pos).cloned() {
                    self.client.preset_trail_pos = pos;
                    self.proto.load_preset(&id);
                }
            }
            PendingPresetAction::LoadComposite(id) => {
                self.proto.send("loadCompositePreset", serde_json::json!({ "id": id }));
            }
            PendingPresetAction::EditComposite(id, with_properties) => {
                self.pending_composite_edit_id = with_properties.then(|| id.clone());
                self.proto.open_composite_for_edit(&id);
                self.client
                    .set_toast(crate::i18n::tr("customEffects.openedCompositeEffectForLive"));
                self.page = Page::Chain;
            }
            PendingPresetAction::CloneComposite(id) => {
                self.proto.clone_composite(&id);
                self.page = Page::Chain;
            }
            PendingPresetAction::NewComposite => {
                self.proto
                    .new_composite(crate::i18n::tr("settings.newComposite"), "channel");
                self.page = Page::Chain;
            }
            PendingPresetAction::SelectSetlistCursor(idx) => {
                self.proto.set_setlist_cursor(idx);
            }
            PendingPresetAction::StartArchiveSession(path) => self.start_preset_archive_session(&path),
        }
    }

    /// The footer's Rec: its flyout, or recording at once where there is no Auto Record.
    pub fn press_footer_record(&mut self) {
        if !self.client.ext.auto_record.available {
            self.open_and_arm_riff_capture();
            return;
        }

        let open = !self.record_menu_open;
        self.close_all_popovers();
        self.record_menu_open = open;
    }

    /// What the footer's Rec says it does.
    pub fn footer_record_help(&self) -> String {
        let auto = &self.client.ext.auto_record;

        if auto.on() {
            tr_args(
                "autoRecord.recIsOn",
                &[("time", &crate::model_ext::clock(auto.filled_seconds))],
            )
        } else {
            tr("app.recordRiff").to_string()
        }
    }

    /// Opens New Riff from the footer and arms the recording.
    pub fn open_and_arm_riff_capture(&mut self) {
        if self.jam_riff_capture_open {
            return;
        }

        self.close_all_popovers();
        self.open_new_riff();
        self.arm_riff_capture();
    }
}

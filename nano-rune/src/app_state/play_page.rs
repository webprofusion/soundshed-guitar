//! What the Play page's dialogs and the FX library do: open, save, and ask before edits are lost.

use super::*;
use crate::model_ext::{SIGNAL_PATH_CARDS, SIGNAL_PATH_TILES};

/// The tags the Save Multi-Rig dialog always offers.
pub const MIX_TAGS: [&str; 10] = [
    "clean", "crunch", "metal", "lead", "ambient", "live", "stereo", "dual-amp", "acoustic", "bass",
];

impl AppState {
    /// The FX library is docked under the chain, which stays in view and in use beside it.
    pub fn fx_picker_docked(&self) -> bool {
        self.is_split()
            && matches!(self.page, Page::Chain | Page::Effect)
            && matches!(
                self.effect_picker,
                Some(PickerTarget::AppendEnd | PickerTarget::ReplaceNode(_))
            )
    }

    /// Opens the FX library to add an effect, or on the effect's own category to replace it
    /// (`replaceChooser.ts`). A + in the chain opens on Favourites, else Recent (`addEffectDropdown.ts`).
    pub fn open_fx_picker(&mut self, target: PickerTarget) {
        self.close_all_popovers();

        match &target {
            PickerTarget::AppendEnd => {}
            PickerTarget::InsertOnEdge(_) => {
                self.picker_search = TextEdit::new("");
                let has = |keys: &[String]| !keys.is_empty();

                if has(&self.client.ext.fx_favorites) {
                    self.picker_category = "favorites".to_string();
                } else if has(&self.client.ext.fx_recents) {
                    self.picker_category = "recent".to_string();
                }
            }
            PickerTarget::ReplaceNode(id) => {
                self.picker_search = TextEdit::new("");

                if let Some(category) = self.fx_picker_category_of(id) {
                    self.picker_category = category;
                }
            }
        }

        self.effect_picker = Some(target);
    }

    /// The FX library category the effect in `node_id` is listed under.
    fn fx_picker_category_of(&self, node_id: &str) -> Option<String> {
        let node = self.client.active_preset.as_ref()?.graph.find_node(node_id)?;

        if node.node_type.starts_with("composite:") {
            return Some("composite".to_string());
        }

        if let Some(blend) = node.config.get("blendId").filter(|b| !b.is_empty()) {
            let kind = self.client.ext.blends.iter().find(|b| b.id == *blend);
            let kind = kind.map(|b| b.category.as_str()).unwrap_or_default();
            return Some(self.assets.presentation.blend_category(kind));
        }

        let info = self.client.find_effect_type(&node.node_type)?;
        Some(self.assets.presentation.alias_category(&info.category))
    }

    /// Whether the chain shows tiles rather than cards. The kept choice is for a full-size window;
    /// a compact one has its own, for the session (`applySignalPathHeightFromSettings`).
    pub fn chain_tiles(&self) -> bool {
        if self.is_wide() {
            self.client.ext.ui_settings.chain_tiles()
        } else {
            self.compact_chain_tiles.unwrap_or(false)
        }
    }

    /// Shows the chain as tiles or as cards, and keeps the choice.
    pub fn set_chain_tiles(&mut self, tiles: bool) {
        if !self.is_wide() {
            self.compact_chain_tiles = Some(tiles);
        }

        if self.client.ext.ui_settings.chain_tiles() != tiles {
            let height = if tiles { SIGNAL_PATH_TILES } else { SIGNAL_PATH_CARDS };
            self.proto
                .set_ui_setting(&mut self.client, "signalPathHeight", height.into());
        }
    }

    /// Whether the chain wraps onto more rows, kept apart for full-size and compact windows.
    pub fn chain_wrap(&self) -> bool {
        let ui = &self.client.ext.ui_settings;

        if self.is_wide() {
            ui.signal_path_wrap
        } else {
            ui.signal_path_wrap_compact
        }
    }

    pub fn toggle_chain_wrap(&mut self) {
        let key = if self.is_wide() {
            "signalPathWrap"
        } else {
            "signalPathWrapCompact"
        };
        let wrap = !self.chain_wrap();
        self.proto.set_ui_setting(&mut self.client, key, wrap.into());
    }

    pub fn toggle_chain_collapsed(&mut self) {
        let next = !self.client.ext.ui_settings.signal_path_collapsed;
        self.proto
            .set_ui_setting(&mut self.client, "signalPathCollapsed", next.into());
    }

    pub fn toggle_controls_collapsed(&mut self) {
        let next = !self.client.ext.ui_settings.control_bar_collapsed;
        self.proto
            .set_ui_setting(&mut self.client, "controlBarCollapsed", next.into());
    }

    /// Opens "Save Multi-Rig Mix". A mix that is saved already is edited instead, so its name,
    /// description and tags are kept (`openSaveCompositePresetModal`).
    pub fn open_multi_rig_save(&mut self) {
        self.close_all_popovers();
        let mixer = &self.client.ext.mixer;
        let editing = mixer
            .composite_presets
            .iter()
            .find(|cp| !cp.id.is_empty() && cp.id == mixer.active_composite_preset_id)
            .cloned();
        self.multi_rig_save_id = editing.as_ref().map(|cp| cp.id.clone());
        let editing = editing.unwrap_or_default();
        self.multi_rig_save_name = TextEdit::new(&editing.name);
        self.multi_rig_save_desc = TextEdit::new(&editing.description);
        self.multi_rig_save_tags = TextEdit::new("");
        self.multi_rig_save_selected_tags = editing.tags.into_iter().collect();
        self.multi_rig_save_modal_open = true;
    }

    /// The tags the dialog offers: the usual ones, then every other one a saved mix has.
    pub fn multi_rig_tag_choices(&self) -> Vec<String> {
        let mut out: Vec<String> = MIX_TAGS.iter().map(|t| t.to_string()).collect();
        let saved = self.client.ext.mixer.composite_presets.iter().flat_map(|cp| &cp.tags);

        for tag in saved.chain(&self.multi_rig_save_selected_tags) {
            if !out.contains(tag) {
                out.push(tag.clone());
            }
        }

        out[MIX_TAGS.len()..].sort();
        out
    }

    /// Saves what the dialog holds, over the mix it edits when there is one.
    pub fn save_multi_rig_mix(&mut self) {
        let name = self.multi_rig_save_name.text.trim().to_string();

        if name.is_empty() {
            self.client.set_toast(tr("presets.enterANameForThis"));
            return;
        }

        let desc = self.multi_rig_save_desc.text.trim().to_string();
        let mut tags: Vec<String> = self.multi_rig_save_selected_tags.iter().cloned().collect();

        for t in self.multi_rig_save_tags.text.split(',').map(str::trim) {
            if !t.is_empty() && !tags.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                tags.push(t.to_string());
            }
        }

        tags.sort();

        match self.multi_rig_save_id.take() {
            Some(id) => self.proto.update_composite_preset(&id, &name, &desc, &tags),
            None => self.proto.save_composite_preset_with_tags(&name, &desc, &tags),
        }

        self.client
            .set_toast(tr_args("app.savedMultiRigMix", &[("name", &name)]));
        self.multi_rig_save_modal_open = false;
    }

    /// Runs `action`, which drops the edits of the preset or composite in the chain. When there
    /// are any it asks "Discard unsaved changes?" first (`confirmDiscardIfDirty`).
    pub fn discard_edits_then(&mut self, action: ConfirmAction) {
        let edit = &self.client.ext.composite_edit;

        if self.client.active_preset_dirty || (edit.active && edit.dirty) {
            self.ask_confirm(
                tr("common.unsavedChanges"),
                tr("common.discardUnsavedChanges"),
                tr("common.ok"),
                action,
            );
        } else {
            self.execute_confirm_action(action);
        }
    }

    /// Takes a rig out of the Multi-Rig mix, asking first when it has unsaved edits. Only OK and
    /// Cancel: the "Unsaved changes" dialog's Save would save the rig on screen, which may be
    /// another one.
    pub fn request_rig_removal(&mut self, preset_id: &str) {
        if self.client.rig_unsaved(preset_id) {
            self.ask_confirm(
                tr("common.unsavedChanges"),
                tr("common.discardUnsavedChanges"),
                tr("common.ok"),
                ConfirmAction::RemoveRig(preset_id.to_string()),
            );
        } else {
            self.remove_rig(preset_id);
        }
    }

    pub(super) fn remove_rig(&mut self, preset_id: &str) {
        let mixer = &mut self.client.ext.mixer;
        mixer.active_preset_ids.retain(|id| id != preset_id);
        mixer.slots.remove(preset_id);
        // The mix is no longer the Multi-Rig it was loaded from, so Save makes a new one.
        mixer.active_composite_preset_id.clear();

        // The focus moves on before the rig goes: the engine would otherwise keep the removed rig
        // as the preset being edited, unsaved edits and all.
        if preset_id == self.client.active_preset_id
            && let Some(next) = mixer.active_preset_ids.first()
        {
            self.proto.focus_mixer_preset(next);
        }

        self.proto.remove_active_preset_from_mixer(preset_id);
    }

    /// Closes an FX library that would add at a connector the chain no longer has.
    pub(super) fn close_lost_fx_picker(&mut self) {
        if let Some(PickerTarget::InsertOnEdge(edge)) = &self.effect_picker {
            let edges = self.client.active_preset.as_ref().map(|p| p.graph.edges.as_slice());

            if !edges.unwrap_or_default().contains(edge) {
                self.effect_picker = None;
            }
        }
    }

    pub(super) fn exit_composite_edit(&mut self) {
        self.client.active_preset_dirty = false;
        self.client.ext.composite_edit.dirty = false;
        self.client.ext.composite_edit.active = false;
        self.proto.cancel_composite_edit();
    }
}

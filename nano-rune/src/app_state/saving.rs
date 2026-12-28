//! What Save does for the preset in the chain, wherever it is pressed (`presets/toolbar.ts`).

use super::*;

impl AppState {
    /// Whether the preset in the chain cannot be saved over: a factory preset, or a community tone
    /// being previewed. Save keeps a copy of these.
    pub fn preset_read_only(&self) -> bool {
        let ext = &self.client.ext;

        if !ext.previewing_community_title.is_empty() {
            return true;
        }

        !ext.preset_archive_session.active
            && !ext.feature_enabled("factoryPresetArchives")
            && self
                .client
                .find_preset_summary(&self.client.active_preset_id)
                .is_some_and(|p| p.source == "factory")
    }

    /// Whether there is anything to save.
    pub fn can_save_preset(&self) -> bool {
        self.client.active_preset.is_some()
            && (self.client.active_preset_dirty
                || self.client.active_preset_created
                || self.client.ext.composite_edit.active
                || self.has_hosted_plugin())
    }

    /// Settings changed in a hosted plugin's own window don't count as unsaved, since plugins
    /// change them on their own too, so Save stays on for a preset with one.
    fn has_hosted_plugin(&self) -> bool {
        let hosted = |graph: &crate::model::SignalGraph| {
            graph
                .nodes
                .iter()
                .any(|n| n.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PLUGIN_HOST))
        };
        self.client
            .active_preset
            .as_ref()
            .is_some_and(|p| hosted(&p.graph) || p.scenes.iter().any(|scene| hosted(&scene.graph)))
    }

    /// Whether Save shows as wanted.
    pub fn save_wanted(&self) -> bool {
        let composite = &self.client.ext.composite_edit;
        self.client.active_preset.is_some()
            && (self.client.active_preset_dirty || (composite.active && composite.dirty))
    }

    /// Save's tooltip.
    pub fn save_hint(&self) -> &'static str {
        if !self.can_save_preset() {
            tr("presets.noChangesToSave")
        } else if self.client.active_preset_created {
            tr("presets.savePresetDetailsFirst")
        } else if self.preset_read_only() && !self.client.ext.composite_edit.active {
            tr("presets.saveThisPresetAsA")
        } else {
            tr("presets.saveChangesToThisPreset")
        }
    }

    /// Save. The player's own preset is saved over at once. A new one is asked for its details,
    /// and one that cannot be saved over opens the save dialog to keep a copy.
    pub fn save_active_preset(&mut self) {
        if !self.can_save_preset() {
            return;
        }

        let composite = &self.client.ext.composite_edit;

        if composite.active {
            let id = composite.composite_id.clone();
            let name = composite.name.trim().to_string();

            if id.is_empty() || name.is_empty() {
                crate::ui::designers::open_composite_editor_for_active(self, &id);
                return;
            }

            let editor = &self.composite_editor;
            self.proto.save_active_as_composite(
                false,
                &id,
                &name,
                &editor.category,
                editor.desc.text.trim(),
                &[],
                &editor.params,
                &editor.resources,
            );
        } else if self.client.active_preset_created {
            crate::ui::control_bar::open_save_modal(self, false);
        } else if self.preset_read_only() {
            crate::ui::control_bar::open_save_modal(self, true);
        } else {
            self.proto.save_preset(&self.client);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PresetSummary;

    fn with_preset(source: &str) -> AppState {
        let mut s = AppState::for_ui_tests();
        let id = s.client.active_preset.as_ref().unwrap().id.clone();
        s.client.active_preset_id = id.clone();
        s.client.active_preset_dirty = true;
        s.client.active_preset_created = false;
        s.client.preset_list = vec![PresetSummary {
            id,
            source: source.into(),
            ..Default::default()
        }];
        s
    }

    #[test]
    fn save_on_a_factory_preset_opens_the_dialog_for_a_copy() {
        let mut s = with_preset("factory");
        assert!(s.can_save_preset() && s.save_wanted());
        assert_eq!(s.save_hint(), tr("presets.saveThisPresetAsA"));
        s.save_active_preset();
        assert!(s.save_preset_modal_open && s.save_preset_as_mode);
    }

    #[test]
    fn save_on_the_players_own_preset_asks_nothing() {
        let mut s = with_preset("user");
        assert_eq!(s.save_hint(), tr("presets.saveChangesToThisPreset"));
        s.save_active_preset();
        assert!(!s.save_preset_modal_open);

        s.client.active_preset_created = true;
        s.save_active_preset();
        assert!(
            s.save_preset_modal_open && !s.save_preset_as_mode,
            "a new one is asked for its details"
        );
    }

    #[test]
    fn save_is_off_only_while_nothing_has_changed() {
        let mut s = with_preset("factory");
        s.client.active_preset_dirty = false;
        assert!(!s.can_save_preset());
        assert_eq!(s.save_hint(), tr("presets.noChangesToSave"));
        s.save_active_preset();
        assert!(!s.save_preset_modal_open, "nor does Ctrl+S open the dialog");

        s.client.active_preset_created = true;
        assert!(s.can_save_preset(), "a new preset can be saved as it is");
    }

    #[test]
    fn save_stays_on_for_a_preset_with_a_hosted_plugin() {
        let mut s = with_preset("user");
        s.client.active_preset_dirty = false;
        assert!(!s.can_save_preset());
        s.client.active_preset.as_mut().unwrap().graph.nodes[0].node_type = crate::model_ext::GUID_PLUGIN_HOST.into();
        assert!(s.can_save_preset() && !s.save_wanted());
        assert_eq!(s.save_hint(), tr("presets.saveChangesToThisPreset"));
    }

    #[test]
    fn a_previewed_community_tone_is_kept_as_a_copy() {
        let mut s = with_preset("user");
        s.client.ext.previewing_community_title = "Lead".into();
        s.save_active_preset();
        assert!(s.save_preset_modal_open && s.save_preset_as_mode);
    }
}

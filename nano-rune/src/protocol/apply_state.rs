use super::*;

/// Another preset is playing now. One that New made and nobody saved goes from the list with that:
/// the engine never stored it, so stepping back onto its row could only fail. A save clears
/// `active_preset_created` first, so a preset that was kept stays.
pub(super) fn leave_unsaved_new_preset(state: &mut ClientState, next_id: &str) {
    if state.active_preset_created && state.active_preset_id != next_id {
        let left = std::mem::take(&mut state.active_preset_id);
        state.preset_list.retain(|p| p.id != left);
        state.active_preset_created = false;
    }
}

impl ProtocolClient {
    pub(super) fn apply_state(&mut self, m: &Value, state: &mut ClientState) {
        if let Some(view) = m.get("uiViewState") {
            state.pending_ui_view_state = Some(view.clone());
        }

        if let Some(preset_val) = m.get("preset").filter(|v| v.is_object()) {
            let mut preset = parse_preset(preset_val);

            if let Some(id) = m.get("activePresetId").and_then(|v| v.as_str()) {
                leave_unsaved_new_preset(state, id);
                state.active_preset_id = id.to_string();

                if preset.id.is_empty() {
                    preset.id = id.to_string();
                }
            } else {
                leave_unsaved_new_preset(state, &preset.id);
                state.active_preset_id = preset.id.clone();
            }

            if !state.loading_preset_id.is_empty() && state.loading_preset_id == state.active_preset_id {
                state.loading_preset_id.clear();
            }

            if let Some(scene_id) = m.get("activeSceneId").and_then(|v| v.as_str()) {
                state.active_scene_id = scene_id.to_string();
            } else if !preset.active_scene_id.is_empty() {
                state.active_scene_id = preset.active_scene_id.clone();
            } else if let Some(first) = preset.scenes.first() {
                state.active_scene_id = first.id.clone();
            }

            if !state.active_scene_id.is_empty()
                && let Some(scene) = preset.scenes.iter().find(|s| s.id == state.active_scene_id)
                && !scene.graph.nodes.is_empty()
            {
                preset.graph = scene.graph.clone();
            }

            // Record in preset trail
            if !state.active_preset_id.is_empty() {
                let current_at_pos = state.preset_trail.get(state.preset_trail_pos).cloned();

                if current_at_pos.as_deref() != Some(state.active_preset_id.as_str()) {
                    if state.preset_trail_pos + 1 < state.preset_trail.len() {
                        state.preset_trail.truncate(state.preset_trail_pos + 1);
                    }

                    state.preset_trail.push(state.active_preset_id.clone());
                    state.preset_trail_pos = state.preset_trail.len() - 1;
                }
            }

            state.active_preset = Some(preset);
        }

        if let Some(dirty) = m.get("activePresetDirty").and_then(|v| v.as_bool()) {
            state.active_preset_dirty = dirty;
            state.let_go_edits.clear();
        }

        sync_composite_edit_from_active_preset(state);

        if let Some(muted) = m.get("outputMuted").and_then(|v| v.as_bool()) {
            state.output_muted = muted;
        }

        if let Some(gc) = m.get("globalSignalChain").filter(|v| v.is_object()) {
            parse_global_chain(gc, &mut state.global_chain);
        }

        if let Some(settings) = m.get("appSettings").and_then(|v| v.as_object()) {
            state.have_state = true;

            if let Some(theme) = settings.get("theme").and_then(|v| v.as_str()) {
                state.theme = normalize_theme(theme);
            }

            if let Some(density) = settings.get(app_config::UI_DENSITY).and_then(|v| v.as_str()) {
                state.density = match density {
                    "full" => DensityMode::Full,
                    "compact" => DensityMode::Compact,
                    _ => DensityMode::Auto,
                };
            }
        }

        if let Some(cat) = m
            .get("effectCatalog")
            .or_else(|| m.get("availableEffects"))
            .and_then(|v| v.as_array())
        {
            let parsed: Vec<EffectTypeInfo> = cat.iter().filter_map(parse_effect_type).collect();

            if !parsed.is_empty() {
                replace_catalog_preserving_presets(state, parsed);
            }
        }

        if let Some(res_obj) = m
            .get("resourceLibrary")
            .or_else(|| m.get("resources"))
            .and_then(|v| v.as_object())
        {
            for (rtype, arr_val) in res_obj {
                if let Some(arr) = arr_val.as_array() {
                    let list: Vec<LibraryResource> =
                        arr.iter().filter_map(|v| parse_library_resource(rtype, v)).collect();
                    state.resources.insert(rtype.clone(), list);
                }
            }
        }

        if let Some(missing) = m.get("missingNodeResources").and_then(|v| v.as_array()) {
            state.missing_node_resources = missing
                .iter()
                .filter_map(|v| {
                    v.as_str()
                        .map(|s| s.to_string())
                        .or_else(|| v.get("nodeId").and_then(|x| x.as_str()).map(|s| s.to_string()))
                })
                .collect();
        }

        if let Some(clips) = m.get("demoClips").and_then(|v| v.as_array()) {
            let parsed: Vec<DemoClip> = clips
                .iter()
                .filter_map(|c| {
                    let id = c.get("id")?.as_str()?.to_string();
                    let name = c
                        .get("title")
                        .or_else(|| c.get("name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or(&id)
                        .to_string();
                    Some(DemoClip { id, name })
                })
                .collect();

            if !parsed.is_empty() {
                state.demo_clips = parsed;
                let keep_riff = state.active_demo_clip_id.starts_with("riff:");

                if !keep_riff && !state.demo_clips.iter().any(|c| c.id == state.active_demo_clip_id) {
                    state.active_demo_clip_id = state.demo_clips[0].id.clone();
                }
            }
        }

        protocol_ext::apply_extended_state(m, state);
    }

    pub(super) fn apply_preset_loaded(&mut self, m: &Value, state: &mut ClientState) {
        state.let_go_edits.clear();

        if let Some(preset_val) = m.get("preset").filter(|v| v.is_object()) {
            let mut preset = parse_preset(preset_val);
            let prev_id = state.active_preset_id.clone();

            if !preset.id.is_empty() {
                leave_unsaved_new_preset(state, &preset.id);
                state.active_preset_id = preset.id.clone();
            }

            if !state.loading_preset_id.is_empty() && state.loading_preset_id == state.active_preset_id {
                state.loading_preset_id.clear();
            }

            if !state.active_preset_id.is_empty() && state.active_preset_id != prev_id {
                let current_at_pos = state.preset_trail.get(state.preset_trail_pos).cloned();

                if current_at_pos.as_deref() != Some(state.active_preset_id.as_str()) {
                    if !state.preset_trail.is_empty() && state.preset_trail_pos + 1 < state.preset_trail.len() {
                        state.preset_trail.truncate(state.preset_trail_pos + 1);
                    }

                    state.preset_trail.push(state.active_preset_id.clone());
                    state.preset_trail_pos = state.preset_trail.len() - 1;
                }

                state.ext.dsp_perf.clip_counts.clear();
                state.ext.t3k_preview_active = false;
                state.ext.t3k_preview_node_id.clear();
                state.ext.t3k_preview_name.clear();
                state.ext.dsp_perf.input_raw_peak_10s = -120.0;
            }

            // Any non-preview preset load ends an active community preview banner/restore state.
            let is_preview_preset = state.active_preset_id.starts_with("preview-")
                || m.get("isPreview").and_then(|v| v.as_bool()).unwrap_or(false);

            if !is_preview_preset {
                state.ext.previewing_community_item_id.clear();
                state.ext.previewing_community_title.clear();
                state.ext.previewing_community_confirmed = None;
                state.ext.prior_preset_before_preview.clear();
                state.ext.preview_play_demo_pending = None;
                state.ext.preview_play_demo_now = None;
            }

            if let Some(sc) = m.get("sceneId").and_then(|v| v.as_str()) {
                state.active_scene_id = sc.to_string();
            } else if !preset.active_scene_id.is_empty() {
                state.active_scene_id = preset.active_scene_id.clone();
            } else if let Some(first) = preset.scenes.first() {
                state.active_scene_id = first.id.clone();
            }

            state
                .chain_history
                .reset_for(format!("{}::{}", state.active_preset_id, state.active_scene_id));
            state.active_preset_created = m.get("created").and_then(|v| v.as_bool()).unwrap_or(false);

            if !state.active_scene_id.is_empty()
                && let Some(scene) = preset.scenes.iter().find(|s| s.id == state.active_scene_id)
                && !scene.graph.nodes.is_empty()
            {
                preset.graph = scene.graph.clone();
            }

            state.active_preset = Some(preset);
        }

        if let Some(dirty) = m.get("activePresetDirty").and_then(|v| v.as_bool()) {
            state.active_preset_dirty = dirty;
        }

        sync_composite_edit_from_active_preset(state);
    }

    // ── High-level commands (mirroring UiCommands.cpp) ──────────────────────────
}

#[cfg(test)]
mod tests {
    use crate::app_state::AppState;
    use crate::model::PresetSummary;
    use serde_json::{Value, json};

    /// "a" and "b" are stored, and New has just made "new", listed first as the chooser does.
    fn on_a_new_preset() -> AppState {
        let mut s = AppState::for_tests();
        s.preset_chooser_folder.clear();
        s.client.preset_list = ["new", "a", "b"]
            .map(|id| PresetSummary {
                id: id.into(),
                name: id.into(),
                source: "user".into(),
                ..Default::default()
            })
            .into();
        s.client.active_preset_id = "new".into();
        s.client.active_preset_created = true;
        s
    }

    fn receive(s: &mut AppState, m: Value) {
        s.proto.apply_message(&m, &mut s.client);
    }

    fn preset(id: &str) -> Value {
        json!({ "id": id, "name": id, "graph": { "nodes": [], "edges": [] } })
    }

    fn listed(s: &AppState) -> Vec<&str> {
        s.client.preset_list.iter().map(|p| p.id.as_str()).collect()
    }

    #[test]
    fn a_new_preset_left_unsaved_is_not_stepped_onto() {
        let loaded = json!({ "type": "presetLoaded", "preset": preset("b") });
        let state = json!({ "type": "state", "activePresetId": "b", "preset": preset("b") });

        for message in [loaded, state] {
            let mut s = on_a_new_preset();
            receive(&mut s, message);
            assert_eq!(listed(&s), ["a", "b"]);
            assert!(!s.client.active_preset_created);
            assert_eq!(s.stepped_preset(1).as_deref(), Some("a"));
            assert_eq!(s.stepped_preset(-1).as_deref(), Some("a"));
        }
    }

    #[test]
    fn a_new_preset_stays_listed_while_it_plays_and_once_saved() {
        let mut s = on_a_new_preset();
        receive(
            &mut s,
            json!({ "type": "state", "activePresetId": "new", "preset": preset("new") }),
        );
        assert_eq!(listed(&s), ["new", "a", "b"]);
        assert!(s.client.active_preset_created);

        receive(&mut s, json!({ "type": "presetSaved", "preset": preset("new") }));
        receive(&mut s, json!({ "type": "presetLoaded", "preset": preset("b") }));
        assert_eq!(listed(&s), ["new", "a", "b"]);
    }

    #[test]
    fn a_new_preset_saved_as_another_leaves_only_the_saved_one() {
        let mut s = on_a_new_preset();
        receive(&mut s, json!({ "type": "presetSaved", "preset": preset("kept") }));
        assert_eq!(listed(&s), ["a", "b", "kept"]);
    }
}

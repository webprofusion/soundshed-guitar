use super::*;

impl ProtocolClient {
    pub fn load_preset(&self, preset_id: &str) {
        if !preset_id.is_empty() {
            self.send("loadPreset", json!({ "presetId": preset_id }));
        }
    }

    pub fn load_preset_with_scene(&self, preset_id: &str, scene_id: &str) {
        if preset_id.is_empty() {
            return;
        }

        if scene_id.is_empty() {
            self.send("loadPreset", json!({ "presetId": preset_id }));
        } else {
            self.send("loadPreset", json!({ "presetId": preset_id, "sceneId": scene_id }));
        }
    }

    pub fn next_preset_id(state: &ClientState, delta: isize) -> Option<String> {
        // Steps through the presets in the same alphabetical name order shown in the chooser
        // (respecting the active source filter and factory-packs switch).
        let mut list: Vec<&PresetSummary> = state
            .preset_list
            .iter()
            .filter(|p| state.preset_passes_source(p))
            .collect();

        if list.is_empty() {
            list = state.preset_list.iter().collect();
        }

        if list.is_empty() {
            return None;
        }

        list.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)));

        let len = list.len() as isize;

        let next = match list.iter().position(|p| p.id == state.active_preset_id) {
            Some(i) => (i as isize + delta).rem_euclid(len),
            None => {
                if delta < 0 {
                    len - 1
                } else {
                    0
                }
            }
        } as usize;
        Some(list[next].id.clone())
    }

    pub fn step_preset(&self, state: &ClientState, delta: isize) {
        if let Some(id) = Self::next_preset_id(state, delta) {
            self.load_preset(&id);
        }
    }

    pub fn set_preset_favorite(&self, state: &mut ClientState, preset_id: &str, fav: bool) {
        if preset_id.is_empty() {
            return;
        }

        if fav {
            state.favorite_preset_ids.insert(preset_id.to_string());
        } else {
            state.favorite_preset_ids.remove(preset_id);
        }

        self.send("setPresetFavorite", json!({ "presetId": preset_id, "favorite": fav }));
    }

    pub fn select_scene(&self, state: &mut ClientState, scene_id: &str) {
        if scene_id.is_empty() || scene_id == state.active_scene_id {
            return;
        }

        state.active_scene_id = scene_id.to_string();
        state
            .chain_history
            .reset_for(format!("{}::{}", state.active_preset_id, state.active_scene_id));

        if let Some(p) = &mut state.active_preset
            && let Some(sc) = p.scenes.iter().find(|s| s.id == scene_id)
            && !sc.graph.nodes.is_empty()
        {
            p.graph = sc.graph.clone();
        }

        self.send("selectScene", json!({ "sceneId": scene_id }));
    }

    pub fn add_scene(&self, state: &ClientState) {
        self.send("addScene", json!({ "fromSceneId": state.active_scene_id }));
    }

    pub fn remove_scene(&self, scene_id: &str) {
        self.send("removeScene", json!({ "sceneId": scene_id }));
    }

    pub fn set_node_bypassed(&self, state: &mut ClientState, node_id: &str, bypassed: bool) {
        if let Some(p) = &mut state.active_preset {
            state.chain_history.push_undo(p.graph.clone());

            if let Some(n) = p.graph.find_node_mut(node_id) {
                n.enabled = !bypassed;
            }

            state.active_preset_dirty = true;
        }

        self.send(
            "updateSignalPathNodeBypass",
            json!({ "nodeId": node_id, "bypassed": bypassed }),
        );
    }

    pub fn set_node_param(&self, state: &mut ClientState, node_id: &str, key: &str, value: f64) {
        if let Some(p) = &mut state.active_preset {
            let changes = p
                .graph
                .find_node_mut(node_id)
                .is_some_and(|n| n.params.get(key).is_none_or(|v| (*v - value).abs() > f64::EPSILON));

            if changes {
                state.chain_history.push_param_undo(&p.graph, node_id);
            }

            if let Some(n) = p.graph.find_node_mut(node_id) {
                n.params.insert(key.to_string(), value);
            }

            state.active_preset_dirty = true;
        }

        self.send(
            "updateSignalPathNodeParam",
            json!({ "nodeId": node_id, "paramKey": key, "value": value }),
        );
    }

    pub fn add_node_end(&self, state: &mut ClientState, effect_type: &str) {
        self.add_node_end_with(state, effect_type, &Value::Null);
    }

    /// Merges node options (config, label, category, params, resources) into a chain message,
    /// as the WebView's SignalPathNodeOptions do.
    pub(super) fn with_node_options(mut msg: Value, options: &Value) -> Value {
        if let (Some(m), Some(o)) = (msg.as_object_mut(), options.as_object()) {
            for (k, v) in o {
                if !v.is_null() {
                    m.insert(k.clone(), v.clone());
                }
            }
        }

        msg
    }

    pub fn add_node_end_with(&self, state: &mut ClientState, effect_type: &str, options: &Value) {
        let after = state
            .active_preset
            .as_ref()
            .and_then(|p| {
                p.graph
                    .edges
                    .iter()
                    .find(|e| e.to == OUTPUT_NODE_ID)
                    .map(|e| e.from.clone())
            })
            .unwrap_or_else(|| INPUT_NODE_ID.to_string());

        if let Some(p) = &state.active_preset {
            state.chain_history.push_undo(p.graph.clone());
            state.active_preset_dirty = true;
        }

        self.send(
            "addSignalPathNode",
            Self::with_node_options(json!({ "effectType": effect_type, "insertAfter": after }), options),
        );
    }

    pub fn add_node_on_edge(&self, state: &mut ClientState, effect_type: &str, edge: &GraphEdge) {
        self.add_node_on_edge_with(state, effect_type, edge, &Value::Null);
    }

    pub fn add_node_on_edge_with(&self, state: &mut ClientState, effect_type: &str, edge: &GraphEdge, options: &Value) {
        if let Some(p) = &state.active_preset {
            state.chain_history.push_undo(p.graph.clone());
            state.active_preset_dirty = true;
        }

        self.send(
            "addSignalPathNode",
            Self::with_node_options(
                json!({
                    "effectType": effect_type,
                    "edge": { "from": edge.from, "to": edge.to, "fromPort": edge.from_port, "toPort": edge.to_port }
                }),
                options,
            ),
        );
    }

    pub fn replace_node(&self, state: &mut ClientState, node_id: &str, new_effect_type: &str) {
        self.replace_node_with(state, node_id, new_effect_type, &Value::Null);
    }

    pub fn replace_node_with(&self, state: &mut ClientState, node_id: &str, new_effect_type: &str, options: &Value) {
        // A splitter or mixer holds the parallel paths together, so it is never swapped for an
        // effect (the WebView's isProtectedSignalPathNode); collapse the split instead.
        let protected = state
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(node_id))
            .is_some_and(|n| crate::model::is_splitter_type(&n.node_type) || crate::model::is_mixer_type(&n.node_type));

        if protected {
            state.set_toast(tr("app.aSplitterOrMixerCant"));
            return;
        }

        if let Some(p) = &state.active_preset {
            state.chain_history.push_undo(p.graph.clone());
            state.active_preset_dirty = true;
        }

        self.send(
            "replaceSignalPathNode",
            Self::with_node_options(json!({ "nodeId": node_id, "newEffectType": new_effect_type }), options),
        );
    }

    pub fn remove_node(&self, state: &mut ClientState, node_id: &str) {
        if let Some(p) = &state.active_preset {
            state.chain_history.push_undo(p.graph.clone());
            state.active_preset_dirty = true;
        }

        self.send("deleteSignalPathNode", json!({ "nodeId": node_id }));
    }

    pub fn reorder_node(&self, state: &mut ClientState, node_id: &str, target_node_id: &str) {
        if node_id == target_node_id {
            return;
        }

        if let Some(p) = &state.active_preset {
            state.chain_history.push_undo(p.graph.clone());
            state.active_preset_dirty = true;
        }

        self.send(
            "reorderSignalPathNode",
            json!({ "nodeId": node_id, "targetNodeId": target_node_id }),
        );
    }

    pub fn set_split_branch_count(&self, splitter_id: &str, count: i32) {
        self.send(
            "setSplitBranchCount",
            json!({ "splitterId": splitter_id, "count": count }),
        );
    }

    pub fn set_node_resource(
        &self,
        state: &mut ClientState,
        node_id: &str,
        resource_type: &str,
        resource_id: &str,
        resource_index: i32,
    ) {
        self.set_node_resource_with_path(state, node_id, resource_type, resource_id, "", resource_index);
    }

    pub fn set_node_resource_with_path(
        &self,
        state: &mut ClientState,
        node_id: &str,
        resource_type: &str,
        resource_id: &str,
        file_path: &str,
        resource_index: i32,
    ) {
        if let Some(p) = &mut state.active_preset {
            if let Some(n) = p.graph.find_node_mut(node_id) {
                let r = ResourceRef {
                    resource_type: resource_type.to_string(),
                    resource_id: resource_id.to_string(),
                    file_path: file_path.to_string(),
                    embedded_id: String::new(),
                };

                if resource_index <= 0 {
                    n.resource = if resource_id.is_empty() && file_path.is_empty() {
                        None
                    } else {
                        Some(r.clone())
                    };
                }

                let idx = resource_index.max(0) as usize;

                if n.resources.len() <= idx {
                    n.resources.resize_with(idx + 1, ResourceRef::default);
                }

                n.resources[idx] = r;
            }

            state.active_preset_dirty = true;
        }

        let mut payload = json!({
            "nodeId": node_id,
            "resourceType": resource_type,
            "resourceId": resource_id,
            "filePath": file_path
        });

        if resource_index >= 0 {
            payload["resourceIndex"] = json!(resource_index);
        }

        // A composite's exposed slot is named by its exposed resource id, so the engine can apply
        // the parameter the slot is linked to (PluginControllerSignalPath exposedResourceId).
        let node_type = state
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(node_id))
            .map(|n| n.node_type.clone())
            .unwrap_or_default();

        if node_type.starts_with("composite:") {
            let slot_index = resource_index.max(0) as usize;

            if let Some(er) = state.find_effect_type(&node_type).and_then(|info| {
                info.exposed_resources.get(slot_index).or_else(|| {
                    info.exposed_resources
                        .iter()
                        .find(|er| er.resource_index == slot_index as i32)
                })
            }) && !er.resource_id.is_empty()
            {
                payload["exposedResourceId"] = json!(er.resource_id);
            }
        }

        self.send("updateNodeResource", payload);
    }

    pub fn set_theme(&self, state: &mut ClientState, theme_id: &str) {
        state.theme = normalize_theme(theme_id);
        self.send("setTheme", json!({ "theme": state.theme }));
        self.send_window_chrome_for_theme(&state.theme);
    }

    /// Sends native Win11 DWM caption/text/border tint matching WebView `windowChrome.ts`.
    pub fn send_window_chrome_for_theme(&self, theme_id: &str) {
        let th = crate::theme::Theme::by_name(theme_id);
        let to_hex = |argb: u32| format!("#{:06x}", argb & 0x00FF_FFFF);
        self.send(
            "setWindowChrome",
            json!({
                "caption": to_hex(th.info.tokens.bg_primary),
                "text": to_hex(th.info.tokens.text_primary),
                "border": to_hex(th.info.tokens.border_light),
            }),
        );
    }

    pub fn set_output_muted(&self, state: &mut ClientState, muted: bool) {
        state.output_muted = muted;
        self.send("setOutputMuted", json!({ "muted": muted }));
    }

    pub fn set_global_chain_param(&self, path: &str, value: Value) {
        self.send("setGlobalChainParam", json!({ "path": path, "value": value }));
    }
}

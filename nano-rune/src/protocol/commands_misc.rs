use super::*;

impl ProtocolClient {
    pub fn request_effect_response_for(&self, node: &GraphNode) {
        let is_eq = node.node_type.eq_ignore_ascii_case(GUID_PARAMETRIC_EQ);
        self.send(
            "getEffectResponse",
            json!({
                "requestId": format!("resp:{}", node.id),
                "nodeId": node.id,
                "effectType": node.node_type,
                "params": node.params,
                "points": 160,
                "bands": is_eq
            }),
        );
    }

    pub fn request_effect_response_in(&self, state: &ClientState, node_id: &str) {
        if let Some(node) = state.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id)) {
            self.request_effect_response_for(node);
        }
    }

    pub fn apply_effect_preset(&self, node_id: &str, effect_type: &str, preset_id: &str) {
        self.send(
            "applyEffectPreset",
            json!({
                "nodeId": node_id,
                "effectType": effect_type,
                "presetId": preset_id
            }),
        );
    }

    pub fn reorder_node_to_edge(&self, state: &mut ClientState, node_id: &str, edge: &GraphEdge) {
        if edge.from == node_id || edge.to == node_id {
            return;
        }

        if let Some(p) = &state.active_preset {
            state.chain_history.push_undo(p.graph.clone());
            state.active_preset_dirty = true;
        }

        self.send(
            "reorderSignalPathNode",
            json!({
                "nodeId": node_id,
                "edge": {
                    "from": edge.from,
                    "to": edge.to,
                    "fromPort": edge.from_port,
                    "toPort": edge.to_port
                }
            }),
        );
    }

    /// Fast diff-based sync for Undo/Redo/A-B: when topology and resources are unchanged, replays
    /// targeted param/bypass/config messages with ZERO audio dropout or NAM reload; otherwise falls
    /// back to full graph sync preserving all scenes' resources and metadata.
    pub fn sync_graph_diff_or_full(&self, state: &ClientState, prev: &SignalGraph) {
        let Some(p) = &state.active_preset else { return };
        let next = &p.graph;
        let same_topology =
            prev.nodes.len() == next.nodes.len()
                && prev.edges.len() == next.edges.len()
                && prev.edges.iter().zip(next.edges.iter()).all(|(a, b)| {
                    a.from == b.from && a.to == b.to && a.from_port == b.from_port && a.to_port == b.to_port
                })
                && prev.nodes.iter().zip(next.nodes.iter()).all(|(a, b)| {
                    a.id == b.id
                        && a.node_type == b.node_type
                        && a.channel_mode == b.channel_mode
                        && a.resource.as_ref().map(|r| (&r.resource_id, &r.file_path))
                            == b.resource.as_ref().map(|r| (&r.resource_id, &r.file_path))
                        && a.resources.len() == b.resources.len()
                        && a.resources
                            .iter()
                            .zip(b.resources.iter())
                            .all(|(ra, rb)| ra.resource_id == rb.resource_id && ra.file_path == rb.file_path)
                });

        if same_topology {
            for (pn, nn) in prev.nodes.iter().zip(next.nodes.iter()) {
                if pn.enabled != nn.enabled {
                    self.send(
                        "updateSignalPathNodeBypass",
                        json!({ "nodeId": nn.id, "bypassed": !nn.enabled }),
                    );
                }

                if pn.title != nn.title {
                    self.send("renameSignalPathNode", json!({ "nodeId": nn.id, "title": nn.title }));
                }

                for (k, v) in &nn.params {
                    if pn.params.get(k).is_none_or(|pv| (*pv - *v).abs() > 1e-9) {
                        self.send(
                            "updateSignalPathNodeParam",
                            json!({ "nodeId": nn.id, "paramKey": k, "value": v }),
                        );
                    }
                }

                for (k, v) in &nn.config {
                    if pn.config.get(k) != Some(v) {
                        self.send(
                            "updateSignalPathNodeConfig",
                            json!({ "nodeId": nn.id, "key": k, "value": v }),
                        );
                    }
                }
            }

            return;
        }

        self.sync_graph_to_engine(state);
    }

    pub fn sync_graph_to_engine(&self, state: &ClientState) {
        let Some(p) = &state.active_preset else { return };
        fn serialize_node(n: &GraphNode, raw: Option<&Value>) -> Value {
            let mut obj = json!({
                "id": n.id,
                "type": n.node_type,
                "title": n.title,
                "label": n.label,
                "enabled": n.enabled,
                "bypassed": !n.enabled,
                "channelMode": n.channel_mode,
                "params": n.params,
                "config": n.config,
            });

            if let Some(r) = &n.resource {
                obj["resource"] = json!({
                    "resourceType": r.resource_type,
                    "resourceId": r.resource_id,
                    "filePath": r.file_path,
                    "embeddedId": r.embedded_id,
                });
            }

            if !n.resources.is_empty() {
                obj["resources"] = Value::Array(
                    n.resources
                        .iter()
                        .map(|r| {
                            json!({
                                "resourceType": r.resource_type,
                                "resourceId": r.resource_id,
                                "filePath": r.file_path,
                                "embeddedId": r.embedded_id,
                            })
                        })
                        .collect(),
                );
            }

            // Start from the engine's own copy of the node (same id and type) so fields the UI
            // does not model are kept, then lay the modelled ones over it.
            match raw.filter(|r| r.get("type").and_then(|t| t.as_str()) == Some(n.node_type.as_str())) {
                Some(Value::Object(base)) => {
                    let mut merged = base.clone();

                    if let Value::Object(o) = obj {
                        for (k, v) in o {
                            merged.insert(k, v);
                        }
                    }

                    if n.resource.is_none() {
                        merged.remove("resource");
                    }

                    if n.resources.is_empty() {
                        merged.remove("resources");
                    }

                    Value::Object(merged)
                }
                _ => obj,
            }
        }
        fn raw_nodes(raw_graph: Option<&Value>) -> std::collections::HashMap<String, Value> {
            raw_graph
                .and_then(|g| g.get("nodes"))
                .and_then(|n| n.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|n| Some((n.get("id")?.as_str()?.to_string(), n.clone())))
                        .collect()
                })
                .unwrap_or_default()
        }
        fn serialize_graph(g: &SignalGraph, raw_graph: Option<&Value>) -> Value {
            let raw = raw_nodes(raw_graph);
            let nodes: Vec<Value> = g.nodes.iter().map(|n| serialize_node(n, raw.get(&n.id))).collect();
            let edges: Vec<Value> = g
                .edges
                .iter()
                .map(|e| {
                    json!({
                        "from": e.from,
                        "to": e.to,
                        "fromPort": e.from_port,
                        "toPort": e.to_port,
                    })
                })
                .collect();
            json!({ "nodes": nodes, "edges": edges })
        }
        let raw = p.raw.as_ref().filter(|r| r.is_object());
        let raw_graph = raw.and_then(|r| r.get("graph").or_else(|| r.get("signalGraph")));
        let raw_scene = |id: &str| -> Option<&Value> {
            raw.and_then(|r| r.get("scenes"))
                .and_then(|a| a.as_array())
                .and_then(|a| a.iter().find(|sv| sv.get("id").and_then(|x| x.as_str()) == Some(id)))
        };
        let active_raw_graph = raw_scene(&state.active_scene_id)
            .and_then(|sv| sv.get("graph"))
            .or(raw_graph);
        let graph_json = serialize_graph(&p.graph, active_raw_graph);
        let scenes_json: Vec<Value> = p
            .scenes
            .iter()
            .map(|sc| {
                let base = raw_scene(&sc.id);

                let mut obj = match base {
                    Some(Value::Object(o)) => Value::Object(o.clone()),
                    _ => json!({}),
                };

                obj["id"] = json!(sc.id);
                obj["title"] = json!(sc.title);

                if sc.id == state.active_scene_id {
                    obj["graph"] = graph_json.clone();
                } else if base.and_then(|b| b.get("graph")).is_none() {
                    obj["graph"] = serialize_graph(&sc.graph, None);
                }

                obj
            })
            .collect();

        let mut preset_obj = match raw {
            Some(Value::Object(o)) => Value::Object(o.clone()),
            _ => json!({}),
        };

        for (k, v) in [
            ("id", json!(p.id)),
            ("name", json!(p.name)),
            ("category", json!(p.category)),
            ("description", json!(p.description)),
            ("tags", json!(p.tags)),
            ("graph", graph_json),
            ("scenes", json!(scenes_json)),
            ("activeSceneId", json!(state.active_scene_id)),
        ] {
            preset_obj[k] = v;
        }

        if let Some(o) = preset_obj.as_object_mut() {
            o.remove("signalGraph");
        }

        if let Some(peak) = p.designed_peak_input_dbfs {
            preset_obj["designedPeakInputDbfs"] = json!(peak);
        }

        self.send(
            "loadPreset",
            json!({
                "preset": preset_obj,
                "sceneId": state.active_scene_id,
            }),
        );
    }

    pub fn play_demo_source(&self, state: &mut ClientState) {
        let sel = state.active_demo_clip_id.clone();

        if let Some(take_id) = sel.strip_prefix("riff:") {
            self.send("previewRiffTake", json!({ "takeId": take_id, "enableGuidance": false }));
        } else {
            let clip_id = if sel.is_empty() {
                state
                    .demo_clips
                    .first()
                    .map(|c| c.id.clone())
                    .unwrap_or_else(|| "di-riff-01".to_string())
            } else {
                sel
            };
            state.active_demo_clip_id = clip_id.clone();
            self.send(
                "previewDemoAudio",
                json!({ "clipId": clip_id, "repeat": state.demo_repeat }),
            );
        }
    }

    pub fn toggle_demo_play(&self, state: &mut ClientState) {
        if state.demo_playing {
            state.demo_playing = false;
            self.send("stopDemoAudio", json!({}));
        } else {
            state.demo_playing = true;
            self.play_demo_source(state);
        }
    }

    pub fn render_demo_audio(&self, state: &ClientState) {
        let preset_name = state
            .active_preset
            .as_ref()
            .map(|p| p.name.as_str())
            .unwrap_or(tr("common.preset"));
        let sel = if state.active_demo_clip_id.is_empty() {
            state
                .demo_clips
                .first()
                .map(|c| c.id.clone())
                .unwrap_or_else(|| "di-riff-01".to_string())
        } else {
            state.active_demo_clip_id.clone()
        };
        let mut payload = if let Some(take_id) = sel.strip_prefix("riff:") {
            json!({
                "takeId": take_id,
                "title": preset_name,
                "suggestedName": format!("{preset_name}-demo.wav"),
            })
        } else {
            json!({
                "clipId": sel,
                "title": preset_name,
                "suggestedName": format!("{preset_name}-demo.wav"),
            })
        };

        if state.demo_render_sample_rate > 0 {
            payload["renderSampleRate"] = json!(state.demo_render_sample_rate);
        }

        self.send("renderDemoAudio", payload);
    }

    pub fn toggle_metronome(&self, state: &mut ClientState) {
        state.ext.metronome.enabled = !state.ext.metronome.enabled;
        self.send_metronome(&state.ext.metronome);
    }

    pub fn set_metronome_bpm(&self, state: &mut ClientState, bpm: f64) {
        let clamped = bpm.round().clamp(30.0, 300.0);
        state.ext.metronome.bpm = clamped;
        self.send_metronome(&state.ext.metronome);
    }

    pub fn save_preset(&self, state: &ClientState) {
        if let Some(p) = &state.active_preset {
            self.send(
                "savePreset",
                json!({
                    "saveMode": "overwrite",
                    "presetId": state.active_preset_id,
                    "name": p.name,
                    "category": p.category,
                    "description": p.description,
                    "includeGlobalSignalChain": false
                }),
            );
        }
    }

    pub fn new_preset(&self) {
        self.send("newPreset", json!({}));
    }

    pub fn load_random_preset(&self, state: &ClientState, folder_filter: &str) {
        fn find_folder<'a>(
            folders: &'a [crate::model_ext::PresetFolder],
            id: &str,
        ) -> Option<&'a crate::model_ext::PresetFolder> {
            for f in folders {
                if f.id == id {
                    return Some(f);
                }

                if let Some(c) = find_folder(&f.children, id) {
                    return Some(c);
                }
            }

            None
        }
        let folder_ids: Option<std::collections::HashSet<String>> = if folder_filter == "__recents__" {
            Some(state.ext.preset_recents.iter().cloned().collect())
        } else if folder_filter == "__favorites__" {
            Some(state.favorite_preset_ids.iter().cloned().collect())
        } else if !folder_filter.is_empty() {
            find_folder(&state.ext.preset_folders, folder_filter).map(|f| {
                let mut set = std::collections::HashSet::new();
                f.collect_all_preset_ids(&mut set);
                set
            })
        } else {
            None
        };
        let mut pool: Vec<&PresetSummary> = state
            .preset_list
            .iter()
            .filter(|p| state.preset_passes_source(p))
            .filter(|p| folder_ids.as_ref().is_none_or(|s| s.contains(&p.id)))
            .filter(|p| p.id != state.active_preset_id)
            .collect();

        if pool.is_empty() {
            pool = state
                .preset_list
                .iter()
                .filter(|p| state.preset_passes_source(p) && p.id != state.active_preset_id)
                .collect();
        }

        if pool.is_empty() {
            pool = state.preset_list.iter().collect();
        }

        if pool.is_empty() {
            return;
        }

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(7);
        let idx = seed % pool.len();
        self.load_preset(&pool[idx].id);
    }
}

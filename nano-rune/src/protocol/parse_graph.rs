use super::*;

pub(super) fn normalize_theme(t: &str) -> String {
    match t {
        "default" | "gritty" | "" => "dark".to_string(),
        other => other.to_string(),
    }
}

pub(super) fn parse_level_tuple(arr: &[Value], offset: usize, with_channels: bool) -> LevelReading {
    if arr.len() < offset + 4 {
        return LevelReading::default();
    }

    LevelReading {
        peak_db: arr[offset].as_f64().unwrap_or(-120.0),
        rms_db: arr[offset + 1].as_f64().unwrap_or(-120.0),
        clip_count: arr[offset + 2].as_i64().unwrap_or(0) as i32,
        clipped: arr[offset + 3].as_i64().unwrap_or(0) == 1,
        channel_count: if with_channels {
            arr.get(offset + 4).and_then(|v| v.as_i64()).unwrap_or(0) as i32
        } else {
            2
        },
        ..LevelReading::default()
    }
}

pub(super) fn parse_resource_ref(v: &Value) -> Option<ResourceRef> {
    let obj = v.as_object()?;
    let r = ResourceRef {
        resource_type: obj
            .get("resourceType")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        resource_id: obj.get("resourceId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        file_path: obj.get("filePath").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        embedded_id: obj.get("embeddedId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        source: obj.get("source").cloned().unwrap_or_default(),
    };

    if r.is_empty() { None } else { Some(r) }
}

pub(super) fn parse_graph(v: &Value) -> SignalGraph {
    let mut g = SignalGraph::default();

    if let Some(nodes) = v.get("nodes").and_then(|x| x.as_array()) {
        for nv in nodes {
            let Some(obj) = nv.as_object() else { continue };
            let id = obj.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();

            if id.is_empty() {
                continue;
            }

            let raw_type = obj.get("type").and_then(|x| x.as_str()).unwrap_or("");
            let node_type = canonical_effect_type(raw_type).to_string();
            let title = obj.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let category = obj.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let label = obj.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let enabled = obj
                .get("enabled")
                .and_then(|x| x.as_bool())
                .unwrap_or_else(|| !obj.get("bypassed").and_then(|x| x.as_bool()).unwrap_or(false));
            let channel_mode = obj
                .get("channelMode")
                .and_then(|x| x.as_str())
                .unwrap_or("stereo")
                .to_string();
            let mut params = std::collections::BTreeMap::new();

            if let Some(pobj) = obj.get("params").and_then(|x| x.as_object()) {
                for (k, pv) in pobj {
                    if let Some(f) = pv.as_f64() {
                        params.insert(k.clone(), f);
                    } else if let Some(b) = pv.as_bool() {
                        params.insert(k.clone(), if b { 1.0 } else { 0.0 });
                    }
                }
            }

            let mut config = std::collections::BTreeMap::new();

            if let Some(cobj) = obj.get("config").and_then(|x| x.as_object()) {
                for (k, cv) in cobj {
                    if let Some(s) = cv.as_str() {
                        config.insert(k.clone(), s.to_string());
                    }
                }
            }

            let resource = obj.get("resource").and_then(parse_resource_ref);
            let resources = obj
                .get("resources")
                .and_then(|x| x.as_array())
                .map(|arr| {
                    arr.iter()
                        .map(|rv| parse_resource_ref(rv).unwrap_or_default())
                        .collect()
                })
                .unwrap_or_default();
            g.nodes.push(GraphNode {
                id,
                node_type,
                category,
                title,
                label,
                enabled,
                channel_mode,
                params,
                config,
                resource,
                resources,
            });
        }
    }

    if let Some(edges) = v.get("edges").and_then(|x| x.as_array()) {
        for ev in edges {
            let Some(obj) = ev.as_object() else { continue };
            let from = obj.get("from").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let to = obj.get("to").and_then(|x| x.as_str()).unwrap_or("").to_string();

            if from.is_empty() || to.is_empty() {
                continue;
            }

            g.edges.push(GraphEdge {
                from,
                to,
                from_port: obj.get("fromPort").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                to_port: obj.get("toPort").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
            });
        }
    }

    g
}

/// Synchronises `state.ext.composite_edit` from the engine's `activePreset.composite` payload.
/// The engine enters composite edit mode by loading a synthetic preset carrying a `"composite"`
/// object (`PluginController::HandleOpenCompositeForEditRequest` / `HandleNewCompositeRequest`)
/// rather than sending a separate `compositeEditState` message.
pub(crate) fn sync_composite_edit_from_active_preset(state: &mut ClientState) {
    let comp_obj = state
        .active_preset
        .as_ref()
        .and_then(|p| p.raw.as_ref())
        .and_then(|r| r.get("composite"))
        .and_then(|c| c.as_object());

    if comp_obj.is_some() {
        if let Some(p) = &state.active_preset {
            state.ext.composite_edit.active = true;
            state.ext.composite_edit.composite_id = p.id.clone();
            state.ext.composite_edit.name = p.name.clone();
            state.ext.composite_edit.dirty = state.active_preset_dirty;
        }
    } else if state.ext.composite_edit.active {
        state.ext.composite_edit = crate::model_ext::CompositeEditState::default();
    }
}

pub(crate) fn parse_preset(v: &Value) -> Preset {
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let category = v.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let description = v.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let tags = v
        .get("tags")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let graph = v
        .get("graph")
        .or_else(|| v.get("signalGraph"))
        .map(parse_graph)
        .unwrap_or_default();
    let active_scene_id = v
        .get("activeSceneId")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let mut scenes = Vec::new();

    if let Some(arr) = v.get("scenes").and_then(|x| x.as_array()) {
        for sv in arr {
            let sid = sv.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let stitle = sv
                .get("title")
                .or_else(|| sv.get("name"))
                .and_then(|x| x.as_str())
                .unwrap_or(tr("app.scene"))
                .to_string();
            let sgraph = sv.get("graph").map(parse_graph).unwrap_or_default();

            if !sid.is_empty() {
                scenes.push(PresetScene {
                    id: sid,
                    title: stitle,
                    graph: sgraph,
                });
            }
        }
    }

    let designed_peak_input_dbfs = v.get("designedPeakInputDbfs").and_then(|x| x.as_f64());
    Preset {
        id,
        name,
        category,
        description,
        tags,
        designed_peak_input_dbfs,
        graph,
        scenes,
        active_scene_id,
        raw: Some(v.clone()),
    }
}

fn names(list: Option<&Value>) -> Vec<String> {
    let list = list.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    list.iter().filter_map(Value::as_str).map(str::to_string).collect()
}

pub(super) fn parse_preset_summary(v: &Value) -> Option<PresetSummary> {
    let obj = v.as_object()?;
    let id = obj.get("id")?.as_str()?.to_string();
    // Only an origin the Tone Sharing API wrote names a community item (presetLinks.ts).
    let origin = obj
        .get("toneSharingOrigin")
        .and_then(|o| o.as_object())
        .filter(|o| o.get("source").and_then(|x| x.as_str()) == Some("toneSharingApi"));
    let origin_str = |key: &str| {
        origin
            .and_then(|o| o.get(key))
            .and_then(|x| x.as_str())
            .map(|x| x.trim().to_string())
            .unwrap_or_default()
    };
    let tone_sharing_item_id = origin_str("itemId");
    let tone_sharing_pack_id = origin_str("importedFromPackId");
    Some(PresetSummary {
        tone_sharing_item_id,
        tone_sharing_pack_id,
        name: obj.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string(),
        id,
        category: obj.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        source: obj.get("source").and_then(|x| x.as_str()).unwrap_or("user").to_string(),
        description: obj
            .get("description")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        tags: names(obj.get("tags")),
        contents: names(obj.get("contents")),
    })
}

pub(super) fn apply_preset_saved_message(state: &mut ClientState, m: &Value) {
    if let Some(preset_val) = m.get("preset").filter(|v| v.is_object()) {
        let preset = parse_preset(preset_val);
        let saved_id = preset.id.clone();

        if !saved_id.is_empty() {
            super::apply_state::leave_unsaved_new_preset(state, &saved_id);
            state.active_preset_id = saved_id.clone();

            let summary = PresetSummary {
                id: saved_id.clone(),
                name: preset.name.clone(),
                category: preset.category.clone(),
                source: "user".to_string(),
                description: preset.description.clone(),
                tags: preset.tags.clone(),
                contents: names(m.get("contents")),
                ..Default::default()
            };

            if let Some(existing) = state.preset_list.iter_mut().find(|p| p.id == saved_id) {
                *existing = summary;
            } else {
                state.preset_list.push(summary);
            }
        }

        if let Some(sid) = m.get("sceneId").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            state.active_scene_id = sid.to_string();
        } else if !preset.active_scene_id.is_empty() {
            state.active_scene_id = preset.active_scene_id.clone();
        }

        state.active_preset = Some(preset);
    }

    state.active_preset_dirty = false;
    state.active_preset_created = false;
    state.preset_saved_seq = state.preset_saved_seq.wrapping_add(1);
    sync_composite_edit_from_active_preset(state);
    let saved_name = state
        .active_preset
        .as_ref()
        .map(|p| p.name.trim())
        .filter(|n| !n.is_empty());

    if let Some(name) = saved_name {
        state.set_toast(format!("{}: {name}", tr("common.presetSaved")));
    } else {
        state.set_toast(tr("common.presetSaved"));
    }
}

pub(super) fn apply_effect_presets_to_catalog(state: &mut ClientState, m: &Value) {
    // Rebuild user/factory-pack presets per effect type without wiping built-in
    // registry factory presets (`source == "factory"` from `effectCatalog`).
    let has_custom = m.get("byEffectType").is_some();
    let has_factory_pack = m.get("factoryByEffectType").is_some();
    let has_registry = m.get("presets").is_some();

    for eff in &mut state.catalog {
        if has_custom {
            eff.presets.retain(|p| p.source != "custom" && p.source != "user");
        }

        if has_factory_pack {
            eff.presets.retain(|p| p.source != "factoryPack");
        }

        if has_registry {
            eff.presets.retain(|p| p.source != "factory");
        }
    }

    for (key, default_src) in [
        ("presets", "factory"),
        ("byEffectType", "custom"),
        ("factoryByEffectType", "factoryPack"),
    ] {
        if let Some(obj) = m.get(key).and_then(|v| v.as_object()) {
            for (eff_type, arr_val) in obj {
                let canon = canonical_effect_type(eff_type);

                if let Some(arr) = arr_val.as_array()
                    && let Some(eff) = state.catalog.iter_mut().find(|e| {
                        e.effect_type.eq_ignore_ascii_case(canon) || e.effect_type.eq_ignore_ascii_case(eff_type)
                    })
                {
                    for epv in arr {
                        if let Some(ep) = parse_effect_preset(epv, default_src) {
                            if let Some(existing) = eff.presets.iter_mut().find(|x| x.id == ep.id) {
                                *existing = ep;
                            } else {
                                eff.presets.push(ep);
                            }
                        }
                    }
                }
            }
        }
    }
}

impl ClientState {
    /// The input or output node described as an effect, with the presets saved for it. Neither is in
    /// the engine's catalogue.
    pub fn boundary_effect_info(&self, node_type: &str) -> EffectTypeInfo {
        let saved = self
            .cached_effect_presets
            .as_ref()
            .and_then(|m| m.get("byEffectType"))
            .and_then(|by_type| by_type.get(node_type))
            .and_then(Value::as_array);
        EffectTypeInfo {
            effect_type: node_type.to_string(),
            name: tr(if node_type == "output" {
                "common.output"
            } else {
                "common.input"
            })
            .to_string(),
            category: "utility".to_string(),
            parameters: vec![boundary_gain_param()],
            presets: saved
                .into_iter()
                .flatten()
                .filter_map(|entry| parse_effect_preset(entry, "custom"))
                .collect(),
            ..Default::default()
        }
    }
}

pub(super) fn replace_catalog_preserving_presets(state: &mut ClientState, mut parsed: Vec<EffectTypeInfo>) {
    for eff in &mut parsed {
        if let Some(prev) = state
            .catalog
            .iter()
            .find(|old| old.effect_type.eq_ignore_ascii_case(&eff.effect_type))
        {
            for ep in &prev.presets {
                if ep.source != "factory" && !eff.presets.iter().any(|x| x.id == ep.id) {
                    eff.presets.push(ep.clone());
                }
            }
        }
    }

    state.catalog = parsed;

    if let Some(cached) = state.cached_effect_presets.clone() {
        apply_effect_presets_to_catalog(state, &cached);
    }
}

pub(super) fn parse_effect_preset(v: &Value, default_source: &str) -> Option<EffectPresetInfo> {
    let obj = v.as_object()?;
    let id = obj.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let name = obj.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string();
    let source = obj
        .get("source")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(default_source)
        .to_string();
    let mut parameters = std::collections::BTreeMap::new();

    if let Some(pobj) = obj
        .get("parameters")
        .or_else(|| obj.get("params"))
        .and_then(|x| x.as_object())
    {
        for (k, pv) in pobj {
            if let Some(f) = pv.as_f64() {
                parameters.insert(k.clone(), f);
            }
        }
    }

    let parameter_order = obj
        .get("parameterOrder")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|k| k.as_str())
                .filter(|k| parameters.contains_key(*k))
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    Some(EffectPresetInfo {
        id,
        name,
        source,
        parameters,
        parameter_order,
    })
}

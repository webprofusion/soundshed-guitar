use super::*;

impl ProtocolClient {
    pub fn open_url(&self, url: &str) {
        if let Some(b) = &self.bridge {
            b.open_url(url);
        }
    }

    pub fn set_youtube_player(&self, url: &str, x: f32, y: f32, w: f32, h: f32, visible: bool) {
        if let Some(b) = &self.bridge {
            b.set_youtube_player(url, x, y, w, h, visible);
        }
    }

    pub fn http_get(&self, request_id: &str, url: &str, headers_json: &str, as_binary: bool) {
        if let Some(b) = &self.bridge {
            b.http_request(request_id, "GET", url, headers_json, &[], as_binary);
        }
    }

    pub fn http_request(
        &self,
        request_id: &str,
        method: &str,
        url: &str,
        headers_json: &str,
        body: &[u8],
        as_binary: bool,
    ) {
        if let Some(b) = &self.bridge {
            b.http_request(request_id, method, url, headers_json, body, as_binary);
        }
    }

    // ── Signal Chain Extended ────────────────────────────────────────────
    pub fn rename_node(&self, state: &mut ClientState, node_id: &str, title: &str) {
        if let Some(p) = &mut state.active_preset
            && let Some(n) = p.graph.find_node_mut(node_id)
        {
            n.title = title.to_string();
        }

        self.send("renameSignalPathNode", json!({ "nodeId": node_id, "title": title }));
    }

    pub fn set_node_channel_mode(&self, state: &mut ClientState, node_id: &str, mode: &str) {
        if let Some(p) = &mut state.active_preset
            && let Some(n) = p.graph.find_node_mut(node_id)
        {
            n.channel_mode = mode.to_string();
        }

        self.send(
            "setSignalPathNodeChannelMode",
            json!({ "nodeId": node_id, "channelMode": mode }),
        );
    }

    pub fn set_node_config(&self, state: &mut ClientState, node_id: &str, key: &str, value: &str) {
        if let Some(p) = &mut state.active_preset
            && let Some(n) = p.graph.find_node_mut(node_id)
        {
            n.config.insert(key.to_string(), value.to_string());
        }

        self.send(
            "updateSignalPathNodeConfig",
            json!({ "nodeId": node_id, "key": key, "value": value, "persist": true }),
        );
    }

    pub fn split_edge(&self, edge: &GraphEdge) {
        self.send(
            "splitSignalPathEdge",
            json!({ "edge": { "from": edge.from, "to": edge.to, "fromPort": edge.from_port, "toPort": edge.to_port } }),
        );
    }

    pub fn collapse_split(&self, splitter_id: &str, mixer_id: &str) {
        self.send(
            "collapseSignalPathSplit",
            json!({ "splitterId": splitter_id, "mixerId": mixer_id }),
        );
    }

    pub fn rename_scene(&self, scene_id: &str, title: &str) {
        self.send("renameScene", json!({ "sceneId": scene_id, "title": title }));
    }

    pub fn save_effect_preset(&self, state: &ClientState, effect_type: &str, name: &str, node_id: &str) {
        let node = state.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id));
        let parameters = node.map(|n| json!(n.params)).unwrap_or_else(|| json!({}));
        self.send(
            "saveEffectPreset",
            json!({ "effectType": effect_type, "name": name, "nodeId": node_id, "parameters": parameters }),
        );
    }

    pub fn delete_effect_preset(&self, effect_type: &str, preset_id: &str) {
        self.send(
            "deleteEffectPreset",
            json!({ "effectType": effect_type, "presetId": preset_id }),
        );
    }

    pub fn watch_spectrum(&self, scope: &str, node_id: &str) {
        if node_id.is_empty() {
            self.send("setSpectrumWatch", json!({}));
        } else {
            self.send("setSpectrumWatch", json!({ "scope": scope, "nodeId": node_id }));
        }
    }

    pub fn watch_loudness(&self, scope: &str, node_id: &str) {
        if scope == "output" {
            self.send("setLoudnessWatch", json!({ "slot": 1, "scope": "output" }));
        } else if !node_id.is_empty() {
            self.send("setLoudnessWatch", json!({ "scope": scope, "nodeId": node_id }));
        }
    }

    pub fn gate_learn(&self, action: &str, scope: &str, node_id: &str) {
        self.send(
            "gateLearn",
            json!({ "action": action, "scope": scope, "nodeId": node_id }),
        );
    }

    pub fn analyze_ir_alignment(&self, ir_a: Option<&ResourceRef>, ir_b: Option<&ResourceRef>) {
        let mut payload = json!({ "requestId": "ir-align" });

        if let Some(a) = ir_a.filter(|r| !r.resource_id.is_empty() || !r.file_path.is_empty()) {
            payload["irA"] = json!({ "resourceType": "ir", "resourceId": a.resource_id, "filePath": a.file_path });
        }

        if let Some(b) = ir_b.filter(|r| !r.resource_id.is_empty() || !r.file_path.is_empty()) {
            payload["irB"] = json!({ "resourceType": "ir", "resourceId": b.resource_id, "filePath": b.file_path });
        }

        self.send("analyzeIrAlignment", payload);
    }

    pub fn request_ir_alignment_response(
        &self,
        ir_a: Option<&ResourceRef>,
        ir_b: Option<&ResourceRef>,
        offset_ms: f64,
        params: Value,
    ) {
        let mut payload =
            json!({ "requestId": "ir-align-resp", "offsetMs": offset_ms, "params": params, "points": 160 });

        if let Some(a) = ir_a.filter(|r| !r.resource_id.is_empty() || !r.file_path.is_empty()) {
            payload["irA"] = json!({ "resourceType": "ir", "resourceId": a.resource_id, "filePath": a.file_path });
        }

        if let Some(b) = ir_b.filter(|r| !r.resource_id.is_empty() || !r.file_path.is_empty()) {
            payload["irB"] = json!({ "resourceType": "ir", "resourceId": b.resource_id, "filePath": b.file_path });
        }

        self.send("getIrAlignmentResponse", payload);
    }

    pub fn open_hosted_plugin_editor(&self, node_id: &str) {
        self.send(
            "updateSignalPathNodeConfig",
            json!({ "nodeId": node_id, "key": "showPluginEditor", "value": "1", "persist": false }),
        );
    }

    pub fn move_scene(&self, scene_id: &str, to_index: usize) {
        self.send("moveScene", json!({ "sceneId": scene_id, "toIndex": to_index }));
    }

    pub fn rename_preset_folder(&self, folder_id: &str, name: &str) {
        self.send("renamePresetFolder", json!({ "folderId": folder_id, "name": name }));
    }

    pub fn move_preset_to_folder(&self, preset_id: &str, folder_id: &str) {
        self.send(
            "movePresetToFolder",
            json!({ "presetId": preset_id, "folderId": folder_id }),
        );
    }

    pub fn audio_device_action(&self, action: &str, extra: Value) {
        let mut obj = extra;

        if let Some(m) = obj.as_object_mut() {
            m.insert("action".to_string(), json!(action));
        }

        self.send("audioDevice", obj);
    }

    pub fn send_automation_key(&self, key: &str, repeat: bool, ctrl: bool, alt: bool, meta: bool) {
        self.send(
            "automationKey",
            json!({ "key": key, "repeat": repeat, "ctrl": ctrl, "alt": alt, "meta": meta }),
        );
    }

    pub fn patch_ui_settings(&self, patch: Value) {
        self.send("uiSettingsChanged", json!({ "patch": patch }));
    }

    pub fn set_ui_zoom(&self, state: &mut ClientState, zoom: f32) {
        let z = zoom.clamp(crate::ui_shared::ZOOM_MIN, crate::ui_shared::ZOOM_MAX);
        state.zoom = z;
        // Written as the web UI writes it: 1.1, not the nearest f32.
        self.send_ui_setting(state, "zoom", json!((f64::from(z) * 100.0).round() / 100.0));
    }

    /// Shows one of the web UI's `uiSettings` and keeps it.
    pub fn set_ui_setting(&self, state: &mut ClientState, key: &'static str, value: Value) {
        state.ext.ui_settings.set(key, &value);
        self.send_ui_setting(state, key, value);
    }

    fn send_ui_setting(&self, state: &mut ClientState, key: &'static str, value: Value) {
        state.ext.ui_settings_sent.sent(key, value.clone());
        self.patch_ui_settings(json!({ key: value }));
    }

    pub fn toggle_fx_favorite(&self, state: &mut ClientState, item_key: &str) {
        if item_key.is_empty() {
            return;
        }

        if let Some(pos) = state.ext.fx_favorites.iter().position(|k| k == item_key) {
            state.ext.fx_favorites.remove(pos);
        } else {
            state.ext.fx_favorites.push(item_key.to_string());
        }

        self.patch_ui_settings(json!({ "fxFavorites": state.ext.fx_favorites }));
    }

    pub fn record_fx_recent(&self, state: &mut ClientState, item_key: &str) {
        if item_key.is_empty() {
            return;
        }

        state.ext.fx_recents.retain(|k| k != item_key);
        state.ext.fx_recents.insert(0, item_key.to_string());
        state.ext.fx_recents.truncate(12);
        self.patch_ui_settings(json!({ "fxRecents": state.ext.fx_recents }));
    }

    /// Asks for a page of the index (`queryLocalIndex`); a reply to an earlier question is dropped.
    pub fn query_local_index(&self, state: &mut ClientState, mut payload: Value) {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let req_id = format!("lidx-{id}");
        state.ext.local_index.active_request_id = req_id.clone();
        state.ext.local_index.loading = true;
        payload["requestId"] = json!(req_id);
        self.send("queryLocalIndex", payload);
    }

    pub fn clear_ui_background_image(&self, state: &mut ClientState) {
        state.ext.visualizer_bg_image.clear();
        self.set_app_setting(state, app_config::UI_VISUALIZER_BACKGROUND_IMAGE, Value::Null);
        self.send("clearUiBackgroundImage", json!({}));
    }

    pub fn reload_preset_resources(&self) {
        self.send("reloadPresetResources", json!({}));
    }

    pub fn rename_input_levelling_profile(&self, id: &str, name: &str) {
        self.send("renameInputLevellingProfile", json!({ "id": id, "name": name }));
    }

    pub fn rename_looper_project(&self, id: &str, title: &str) {
        self.send("renameLooperProject", json!({ "projectId": id, "title": title }));
    }

    /// Saves the mix over the saved one with this `id`. The engine replaces the description and
    /// tags with what it is sent, so both must be passed.
    pub fn update_composite_preset(&self, id: &str, name: &str, description: &str, tags: &[String]) {
        self.send(
            "saveCompositePreset",
            json!({ "id": id, "name": name, "description": description, "tags": tags }),
        );
    }

    pub fn save_composite_preset_with_tags(&self, name: &str, description: &str, tags: &[String]) {
        self.send(
            "saveCompositePreset",
            json!({ "name": name, "description": description, "tags": tags }),
        );
    }

    pub fn measure_preset_level(&self, state: &mut ClientState, preset_id: &str, scene_id: &str) {
        let req_id = format!(
            "pl-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(1)
        );
        state.ext.preset_level = PresetLevelMeasurement {
            request_id: req_id.clone(),
            preset_id: preset_id.to_string(),
            scene_id: scene_id.to_string(),
            loading: true,
            ..Default::default()
        };
        let mut payload = json!({
            "requestId": req_id,
            "presetId": preset_id,
        });

        if !scene_id.is_empty() {
            payload["sceneId"] = json!(scene_id);
        }

        self.send("measurePresetLevel", payload);
    }

    pub fn end_preset_archive_session(&self) {
        self.send("endPresetArchiveSession", json!({}));
    }

    pub fn set_practice_tool_gain(&self, gain: f64) {
        self.send("setPracticeToolGain", json!({ "gain": gain }));
    }

    pub fn set_practice_tool_balance(&self, balance: f64) {
        self.send("setPracticeToolBalance", json!({ "balance": balance }));
    }

    pub fn list_resource_folder(&self, path: &str) {
        self.send("listResourceFolder", json!({ "path": path }));
    }

    pub fn save_local_library_resource(&self, path: &str, resource_type: &str, name: &str, favorite: bool) {
        self.send(
            "saveLocalLibraryResource",
            json!({ "filePath": path, "resourceType": resource_type, "name": name, "favorite": favorite }),
        );
    }

    pub fn update_library_resource(&self, resource_type: &str, id: &str, name: &str, tags: &[String]) {
        self.send(
            "updateLibraryResource",
            // The engine reads `resourceId` (PluginControllerResources.cpp, HandleUpdateLibraryResourceRequest).
            json!({ "resourceType": resource_type, "resourceId": id, "name": name, "tags": tags }),
        );
    }

    pub fn update_local_index_entry(&self, entry_id: &str, display_name: &str, tags: &[String]) {
        // The engine reads the new display name from `name` (PluginControllerLocalIndex.cpp).
        self.send(
            "updateLocalIndexEntry",
            json!({ "entryId": entry_id, "name": display_name, "tags": tags }),
        );
    }

    pub fn remove_missing_local_index_entries(&self) {
        self.send("removeMissingLocalIndexEntries", json!({}));
    }

    /// Asks the engine to remove the listed library entries and the app's own copies of their
    /// files. The engine keeps anything a preset or blend uses, built-in entries and files in the
    /// user's own folders, so passing every model and IR removes exactly the unused app-stored ones.
    pub fn cleanup_resource_library(&self, resources: &[(String, String)]) {
        let list: Vec<Value> = resources.iter().map(|(t, id)| json!({ "type": t, "id": id })).collect();
        self.send(
            "cleanupResourceLibrary",
            json!({ "scope": "all", "removeFiles": true, "resources": list }),
        );
    }

    pub fn query_resource_usage(&self, resource_type: &str, resource_id: &str) {
        self.send(
            "queryResourceUsage",
            json!({ "resourceType": resource_type, "resourceId": resource_id }),
        );
    }

    pub fn move_setlist_slot(&self, setlist_id: &str, from_index: usize, to_index: usize) {
        self.send(
            "moveSetlistSlot",
            json!({ "setlistId": setlist_id, "fromIndex": from_index, "toIndex": to_index }),
        );
    }

    /// Two pads trade presets; either may be empty.
    pub fn swap_setlist_slots(&self, setlist_id: &str, from_index: usize, to_index: usize) {
        self.send(
            "swapSetlistSlots",
            json!({ "setlistId": setlist_id, "fromIndex": from_index, "toIndex": to_index }),
        );
    }

    pub fn set_riff_library_path(&self, path: &str) {
        self.send("setRiffLibraryPath", json!({ "path": path }));
    }

    pub fn delete_riff(&self, riff_id: &str) {
        self.send("deleteRiff", json!({ "riffId": riff_id }));
    }

    pub fn stop_riff_capture(&self) {
        self.send("stopRiffCapture", json!({ "canceled": true }));
    }

    pub fn delete_library_resource(&self, resource_type: &str, resource_id: &str) {
        self.send(
            "deleteLibraryResource",
            json!({ "resourceType": resource_type, "resourceId": resource_id }),
        );
    }

    pub fn delete_setlist(&self, setlist_id: &str) {
        self.send("deleteSetlist", json!({ "setlistId": setlist_id }));
    }

    pub fn set_setlist_slot(&self, setlist_id: &str, index: usize, preset_id: &str) {
        self.send(
            "setSetlistSlot",
            json!({ "setlistId": setlist_id, "index": index, "presetId": preset_id }),
        );
    }

    pub fn set_setlist_cursor(&self, index: usize) {
        self.send("setSetlistCursor", json!({ "cursorIndex": index }));
    }

    pub fn load_looper_project(&self, project_id: &str) {
        self.send("loadLooperProject", json!({ "projectId": project_id }));
    }

    pub fn delete_looper_project(&self, project_id: &str) {
        self.send("deleteLooperProject", json!({ "projectId": project_id }));
    }

    pub fn toggle_hosted_plugin_favorite(&self, state: &mut ClientState, plugin_id: &str) {
        if state.ext.hosted_plugin_favorites.contains(plugin_id) {
            state.ext.hosted_plugin_favorites.remove(plugin_id);
        } else {
            state.ext.hosted_plugin_favorites.insert(plugin_id.to_string());
        }

        let arr: Vec<String> = state.ext.hosted_plugin_favorites.iter().cloned().collect();
        self.set_app_setting(state, app_config::PLUGINS_HOST_FAVORITES, json!(arr));
    }

    /// Adds or removes tags on many rows at once, as the WebView's editRowsTags: library entries by
    /// (type, id), folder files by (index entry id, path, type).
    pub fn batch_update_row_tags(
        &self,
        library: &[(String, String)],
        files: &[(String, String, String)],
        add: &[String],
        remove: &[String],
    ) {
        let mut change = serde_json::Map::new();

        if !add.is_empty() {
            change.insert("addTags".into(), json!(add));
        }

        if !remove.is_empty() {
            change.insert("removeTags".into(), json!(remove));
        }

        if change.is_empty() {
            return;
        }

        if !library.is_empty() {
            let updates: Vec<Value> = library
                .iter()
                .map(|(rt, id)| {
                    let mut u = change.clone();
                    u.insert("resourceType".into(), json!(rt));
                    u.insert("resourceId".into(), json!(id));
                    Value::Object(u)
                })
                .collect();
            self.send("batchUpdateLibraryResources", json!({ "updates": updates }));
        }

        if !files.is_empty() {
            let updates: Vec<Value> = files
                .iter()
                .map(|(entry_id, path, rt)| {
                    let mut u = change.clone();
                    u.insert("entryId".into(), json!(entry_id));
                    u.insert("filePath".into(), json!(path));
                    u.insert("resourceType".into(), json!(rt));
                    Value::Object(u)
                })
                .collect();
            self.send("batchUpdateLocalIndexEntries", json!({ "updates": updates }));
        }
    }

    /// Deletes an archive an older install kept on disk; the engine takes its `path`.
    pub fn delete_imported_tone_sharing_pack(&self, archive_path: &str) {
        if !archive_path.is_empty() {
            self.send("deleteImportedToneSharingPack", json!({ "path": archive_path }));
        }
    }

    pub fn stop_loudness_watch(&self, slot: i32) {
        self.send("setLoudnessWatch", json!({ "slot": slot, "active": false }));
    }

    pub fn stop_spectrum_watch(&self) {
        self.send(
            "setSpectrumWatch",
            json!({ "active": false, "scope": "", "nodeId": "" }),
        );
    }

    pub fn persist_folder_roots(&self, state: &mut ClientState) {
        let arr: Vec<Value> = state
            .ext
            .folder_roots
            .iter()
            .map(|r| json!({ "id": r.id, "label": r.label, "path": r.path }))
            .collect();
        self.set_app_setting(state, app_config::RESOURCES_FOLDER_BROWSER_ROOTS, Value::Array(arr));
    }

    pub fn export_effect_as_ir(&self, effect_type: &str, params: Value, name: &str) {
        self.send(
            "exportEffectAsIr",
            json!({ "requestId": "export-ir", "effectType": effect_type, "params": params, "name": name }),
        );
    }

    pub fn match_simple_cab_to_ir(&self, resource_id: &str) {
        self.send(
            "matchSimpleCabToIr",
            json!({ "requestId": "match-cab", "resourceId": resource_id }),
        );
    }

    pub fn browse_node_resource(&self, node_id: &str, resource_type: &str, resource_index: i32) {
        self.browse_node_resource_with_exposed(node_id, resource_type, resource_index, None);
    }

    pub fn browse_node_resource_with_exposed(
        &self,
        node_id: &str,
        resource_type: &str,
        resource_index: i32,
        exposed_resource_id: Option<&str>,
    ) {
        let mut payload = json!({
            "nodeId": node_id,
            "resourceType": resource_type,
            "resourceIndex": resource_index
        });

        if let Some(er_id) = exposed_resource_id.filter(|s| !s.is_empty()) {
            payload["exposedResourceId"] = json!(er_id);
        }

        self.send("browseNodeResource", payload);
    }
}

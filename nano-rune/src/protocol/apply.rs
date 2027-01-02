use super::*;

impl ProtocolClient {
    pub(super) fn apply_message(&mut self, m: &Value, state: &mut ClientState) -> bool {
        let msg_type = m.get("type").and_then(|v| v.as_str()).unwrap_or("");

        match msg_type {
            "state" => {
                self.apply_state(m, state);

                if state.ext.t3k_preview_loading
                    && state.active_preset.as_ref().is_some_and(|p| {
                        p.graph
                            .find_node(&state.ext.t3k_preview_node_id)
                            .is_some_and(|n| n.resources.iter().any(|r| r.file_path.contains("preview_")))
                    })
                {
                    state.ext.t3k_preview_loading = false;
                }

                true
            }
            "presetLoaded" => {
                self.apply_preset_loaded(m, state);

                if state.ext.t3k_preview_loading
                    && state.active_preset.as_ref().is_some_and(|p| {
                        p.graph
                            .find_node(&state.ext.t3k_preview_node_id)
                            .is_some_and(|n| n.resources.iter().any(|r| r.file_path.contains("preview_")))
                    })
                {
                    state.ext.t3k_preview_loading = false;
                }

                true
            }
            "signalPathNodeParamUpdated" => {
                if let (Some(nid), Some(key)) = (
                    m.get("nodeId").and_then(|v| v.as_str()),
                    m.get("key").and_then(|v| v.as_str()),
                ) {
                    let val = m
                        .get("value")
                        .and_then(|v| v.as_f64().or_else(|| v.as_bool().map(|b| if b { 1.0 } else { 0.0 })));

                    if let Some(v) = val {
                        if let Some(p) = &mut state.active_preset {
                            if let Some(n) = p.graph.find_node_mut(nid) {
                                n.params.insert(key.to_string(), v);
                            }

                            if let Some(sc) = p.scenes.iter_mut().find(|s| s.id == state.active_scene_id)
                                && let Some(n) = sc.graph.find_node_mut(nid)
                            {
                                n.params.insert(key.to_string(), v);
                            }
                        }

                        return true;
                    }
                }

                false
            }
            "signalPathNodeConfigUpdated" => {
                if let (Some(nid), Some(key), Some(val)) = (
                    m.get("nodeId").and_then(|v| v.as_str()),
                    m.get("key").and_then(|v| v.as_str()),
                    m.get("value").and_then(|v| v.as_str()),
                ) {
                    if let Some(p) = &mut state.active_preset
                        && let Some(n) = p.graph.find_node_mut(nid)
                    {
                        n.config.insert(key.to_string(), val.to_string());
                    }

                    return true;
                }

                false
            }
            "globalSignalChain" | "globalChainState" => {
                let gc = m.get("globalSignalChain").unwrap_or(m);
                parse_global_chain(gc, &mut state.global_chain);
                true
            }
            "effectCatalog" => {
                if let Some(arr) = m.get("catalog").and_then(|v| v.as_array()) {
                    let parsed: Vec<EffectTypeInfo> = arr.iter().filter_map(parse_effect_type).collect();

                    if !parsed.is_empty() {
                        replace_catalog_preserving_presets(state, parsed);
                    }
                }

                true
            }
            "resourceLibrary" => {
                if let Some(lib) = m.get("resourceLibrary").and_then(|v| v.as_object()) {
                    for (rtype, arr_val) in lib {
                        if let Some(arr) = arr_val.as_array() {
                            let list: Vec<LibraryResource> =
                                arr.iter().filter_map(|v| parse_library_resource(rtype, v)).collect();
                            state.resources.insert(rtype.clone(), list);
                        }
                    }
                }

                true
            }
            "globalChain" => {
                if let Some(gc) = m
                    .get("globalSignalChain")
                    .or_else(|| m.get("config"))
                    .filter(|v| v.is_object())
                {
                    parse_global_chain(gc, &mut state.global_chain);
                }

                true
            }
            "presetList" => {
                if let Some(arr) = m.get("presets").and_then(|v| v.as_array()) {
                    state.preset_list = arr.iter().filter_map(parse_preset_summary).collect();
                }

                true
            }
            "presetFavorites" => {
                if let Some(arr) = m.get("favorites").and_then(|v| v.as_array()) {
                    state.favorite_preset_ids = arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
                }

                true
            }
            "theme" => {
                if let Some(t) = m.get("theme").and_then(|v| v.as_str()) {
                    state.theme = normalize_theme(t);
                    return true;
                }

                false
            }
            "effectPresets" => {
                // Cache the latest payload so presets arriving before `effectCatalog` (or
                // overwritten by a subsequent catalog refresh) are always re-applied.
                state.cached_effect_presets = Some(m.clone());
                apply_effect_presets_to_catalog(state, m);
                true
            }
            "sldRoster" => {
                self.roster_keys.clear();
                state.ext.dsp_perf.sld_roster.clear();
                self.roster_seq = m.get("seq").and_then(|v| v.as_i64()).unwrap_or(-1);

                if let Some(arr) = m.get("nodes").and_then(|v| v.as_array()) {
                    for entry in arr {
                        if let Some(a) = entry.as_array()
                            && a.len() >= 3
                        {
                            let part = |i: usize| a.get(i).and_then(|v| v.as_str()).unwrap_or("").to_string();
                            let node = crate::model_ext::RosterNode {
                                scope: part(0),
                                preset_id: part(1),
                                node_id: part(2),
                                node_type: part(3),
                            };
                            self.roster_keys.push((node.key(), node.node_id.clone()));
                            state.ext.dsp_perf.sld_roster.push(node);
                        }
                    }
                }

                // Forward to protocol_ext so spectrogramRange & barkRange are parsed
                protocol_ext::apply_extended_message(msg_type, m, state)
            }
            "sld" => {
                let now = std::time::Instant::now();

                if let Some(arr) = m.get("r").and_then(|v| v.as_array()) {
                    let raw_in = parse_level_tuple(arr, 0, false);

                    let next = match state.ext.raw_input_peak_hold {
                        Some((prev, started)) if now.duration_since(started).as_secs_f64() < 10.0 => {
                            if raw_in.peak_db > prev {
                                (raw_in.peak_db, now)
                            } else {
                                (prev, started)
                            }
                        }
                        _ => (raw_in.peak_db, now),
                    };

                    state.ext.raw_input_peak_hold = Some(next);
                    state.ext.dsp_perf.input_raw_peak_10s = next.0;
                }

                if let Some(arr) = m.get("i").and_then(|v| v.as_array()) {
                    let fresh = parse_level_tuple(arr, 0, false);
                    state.telemetry.input.update_from(fresh, now);

                    if state.ext.raw_input_peak_hold.is_none()
                        && state.telemetry.input.peak_db > state.ext.dsp_perf.input_raw_peak_10s
                    {
                        state.ext.dsp_perf.input_raw_peak_10s = state.telemetry.input.peak_db;
                    }

                    if state.telemetry.input.clipped {
                        *state
                            .ext
                            .dsp_perf
                            .clip_counts
                            .entry("__input__".to_string())
                            .or_insert(0) += 1;
                    }
                }

                if let Some(arr) = m.get("o").and_then(|v| v.as_array()) {
                    let fresh = parse_level_tuple(arr, 0, false);
                    state.telemetry.output.update_from(fresh, now);

                    if state.telemetry.output.clipped {
                        *state
                            .ext
                            .dsp_perf
                            .clip_counts
                            .entry("__output__".to_string())
                            .or_insert(0) += 1;
                    }
                }

                let seq = m.get("seq").and_then(|v| v.as_i64()).unwrap_or(-2);

                if seq == self.roster_seq
                    && let Some(frame) = m.get("d").and_then(|v| v.as_array())
                    && frame.len() == self.roster_keys.len() * 5
                {
                    for (idx, (key, node_id)) in self.roster_keys.iter().enumerate() {
                        let r = parse_level_tuple(frame, idx * 5, true);

                        if r.clipped {
                            if let Some(cnt) = state.ext.dsp_perf.clip_counts.get_mut(key) {
                                *cnt += 1;
                            } else {
                                state.ext.dsp_perf.clip_counts.insert(key.clone(), 1);
                            }
                        }

                        if let Some(entry) = state.ext.dsp_perf.node_peak_10s.get_mut(key) {
                            if now.duration_since(entry.1).as_secs_f64() < 10.0 {
                                if r.peak_db > entry.0 {
                                    *entry = (r.peak_db, now);
                                }
                            } else {
                                *entry = (r.peak_db, now);
                            }
                        } else {
                            state.ext.dsp_perf.node_peak_10s.insert(key.clone(), (r.peak_db, now));
                        }

                        if let Some(slot) = state.telemetry.nodes.get_mut(key) {
                            *slot = r;
                        } else {
                            state.telemetry.nodes.insert(key.clone(), r);
                        }

                        if let Some(slot) = state.telemetry.nodes.get_mut(node_id) {
                            *slot = r;
                        } else {
                            state.telemetry.nodes.insert(node_id.clone(), r);
                        }
                    }
                }

                true
            }
            "layoutLibraryLoaded" | "layoutImagesLoaded" => {
                self.clear_layout_image_cache();
                protocol_ext::apply_extended_message(msg_type, m, state)
            }
            "dspPerformance" => protocol_ext::apply_extended_message(msg_type, m, state),
            "effectResponse" => {
                let node_id = m
                    .get("nodeId")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        m.get("requestId")
                            .and_then(|v| v.as_str())
                            .and_then(|rid| rid.strip_prefix("resp:"))
                    })
                    .unwrap_or("")
                    .to_string();
                let freqs: Vec<f64> = m
                    .get("frequencies")
                    .or_else(|| m.get("freqs"))
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                    .unwrap_or_default();
                let mags: Vec<f64> = m
                    .get("magnitudesDb")
                    .or_else(|| m.get("magsDb"))
                    .or_else(|| m.get("magnitudes"))
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                    .unwrap_or_default();

                if !freqs.is_empty() && freqs.len() == mags.len() {
                    let summary: std::collections::BTreeMap<String, f64> = m
                        .get("summary")
                        .and_then(|v| v.as_object())
                        .map(|sum| sum.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect())
                        .unwrap_or_default();
                    let curve = ResponseCurve {
                        node_id,
                        freqs_hz: freqs,
                        mags_db: mags,
                    };

                    // Its own, so that the selected effect's plot keeps its curve.
                    if curve.node_id == GLOBAL_PICKUP_NODE_ID {
                        state.pickup_response = Some((curve, summary));
                        return true;
                    }

                    state.response_curve = Some(curve);
                    state.response_bands_db = m
                        .get("bandsDb")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|b| b.as_array().map(|xs| xs.iter().filter_map(|x| x.as_f64()).collect()))
                                .collect()
                        })
                        .unwrap_or_default();
                    state.response_summary = summary;
                    return true;
                }

                false
            }
            "spectrum" | "nodeSpectrum" => {
                if let Some(bins) = m.get("d").or_else(|| m.get("bins")).and_then(|v| v.as_array()) {
                    state.spectrum_bins = bins.iter().filter_map(|x| x.as_f64()).collect();
                    state.spectrum_updated_at = Some(std::time::Instant::now());

                    if let Some(freqs) = m.get("f").and_then(|v| v.as_array()) {
                        state.spectrum_freqs = freqs.iter().filter_map(|x| x.as_f64()).collect();
                    }

                    return true;
                }

                false
            }
            "notification" => {
                if let Some(msg) = m.get("message").and_then(|v| v.as_str()) {
                    state.set_toast(msg);
                    return true;
                }

                false
            }
            "openSettings" => {
                state.pending_open_settings = true;
                true
            }
            "confirmAppClose" => {
                state.pending_app_close = true;
                true
            }
            "runeFilesDropped" => {
                if let Some(arr) = m.get("paths").and_then(|v| v.as_array()) {
                    for p in arr {
                        if let Some(s) = p.as_str()
                            && !s.is_empty()
                        {
                            state.pending_dropped_files.push(s.to_string());
                        }
                    }

                    return !state.pending_dropped_files.is_empty();
                }

                false
            }
            "presetData" => {
                if m["requestId"]
                    .as_str()
                    .is_some_and(|id| id.starts_with(protocol_ext::SHARING_REQUEST))
                {
                    return protocol_ext::apply_extended_message(msg_type, m, state);
                }

                if let Some(pv) = m.get("preset").filter(|v| v.is_object()) {
                    state.ext.inspected_preset = Some(parse_preset(pv));
                    return true;
                }

                false
            }
            "simpleCabIrMatch" => {
                let changed = protocol_ext::apply_extended_message(msg_type, m, state);

                if let Some(res) = state.ext.simple_cab_match.clone() {
                    let same_preset = state.ext.simple_cab_match_preset_id.is_empty()
                        || state.ext.simple_cab_match_preset_id == state.active_preset_id;

                    if same_preset && res.error.is_empty() && !res.params.is_empty() {
                        let preferred = state.simple_cab_match_node_id.clone();
                        let cab_nid = state.active_preset.as_ref().and_then(|p| {
                            if !preferred.is_empty() {
                                p.graph.find_node(&preferred).map(|_| preferred)
                            } else {
                                p.graph
                                    .nodes
                                    .iter()
                                    .find(|n| n.node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB))
                                    .map(|n| n.id.clone())
                            }
                        });

                        if let Some(nid) = cab_nid {
                            for (k, v) in &res.params {
                                if k != "outputGain" && k != "autoLevel" && k != "speakerDrive" {
                                    self.set_node_param(state, &nid, k, *v);
                                }
                            }

                            if let Some(node) = state
                                .active_preset
                                .as_ref()
                                .and_then(|p| p.graph.find_node(&nid))
                                .cloned()
                            {
                                self.request_effect_response_for(&node);
                            }
                        }
                    }
                }

                changed
            }
            "runeHttpResponse" => {
                let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
                let is_tone_sharing = req_id.starts_with("ts-") || req_id.starts_with("community:");

                if is_tone_sharing
                    && let Some(new_sid) = m.get("sessionId").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
                    && state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "") != new_sid
                {
                    self.set_app_setting(state, app_config::TONE_SHARING_SESSION_ID, json!(new_sid));
                }

                let changed = protocol_ext::apply_extended_message(msg_type, m, state);
                self.advance_tone_sharing_http_flow(m, state);

                if state.ext.community_session_expired {
                    state.ext.community_session_expired = false;
                    self.set_app_setting(state, app_config::TONE_SHARING_SESSION_ID, Value::Null);
                }

                changed
            }
            "uiBackgroundImageSelected" => {
                if let Some(url) = m.get("url").and_then(|v| v.as_str())
                    && protocol_ext::is_valid_ui_background_url(url)
                {
                    self.set_app_setting(state, app_config::UI_VISUALIZER_BACKGROUND_IMAGE, json!(url));
                }

                protocol_ext::apply_extended_message(msg_type, m, state)
            }
            // Another instance (or the other product) changed something shared. The notice names
            // the domains; fetch each again, as Nano Q's UiClient does (UiClientPresetHandlers.cpp).
            "sharedSyncUpdated" => {
                let domains: Vec<String> = m
                    .get("domains")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|d| d.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let touches = |d: &str| domains.is_empty() || domains.iter().any(|x| x == d);

                if touches("presetLibrary") {
                    self.send("getPresetList", json!({}));
                }

                if touches("presetMetadata") {
                    self.send("getPresetFolders", json!({}));
                    self.send("getPresetFavorites", json!({}));
                    self.send("getPresetRatings", json!({}));
                    self.send("getPresetRecents", json!({}));
                }

                if touches("setlists") {
                    self.send("getSetlists", json!({}));
                }

                if touches("resourceLibrary") || touches("appSettings") || touches("blends") || touches("customEffects")
                {
                    self.send("requestState", json!({}));
                }

                if touches("composites") {
                    self.send("getCompositePresetList", json!({}));
                }

                false
            }
            "resourceFolderPicked" => {
                let prev_len = state.ext.folder_roots.len();
                let changed = protocol_ext::apply_extended_message(msg_type, m, state);

                if state.ext.folder_roots.len() != prev_len {
                    self.persist_folder_roots(state);
                    self.send("reindexLocalFolders", json!({}));
                    self.send("getLocalIndexStatus", json!({}));
                }

                changed
            }
            "presetSaved" => {
                apply_preset_saved_message(state, m);
                self.send("getPresetList", json!({}));
                self.send("getPresetFolders", json!({}));
                true
            }
            // The details alone: the sound keeps its unsaved changes. A presetList follows.
            "presetDetailsUpdated" => {
                let text = |key: &str| m.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
                let name = text("name");

                if let Some(p) = state.active_preset.as_mut().filter(|p| p.id == text("presetId")) {
                    p.name = name.clone();
                    p.description = text("description");
                    p.tags = m
                        .get("tags")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                        .unwrap_or_default();
                }

                state.set_toast(format!("{}: {name}", tr("presets.presetUpdated")));
                self.send("getPresetFolders", json!({}));
                true
            }
            "presetImported" => {
                state.active_preset_dirty = false;
                state.active_preset_created = false;
                state.preset_saved_seq = state.preset_saved_seq.wrapping_add(1);
                state.set_toast(tr("common.presetImported"));
                self.send("getPresetList", json!({}));
                self.send("getPresetFolders", json!({}));
                true
            }
            "installedPresetArchiveDeleted" => {
                // The engine goes on playing a removed preset until another loads, so move on to
                // one (the WebView's removeInstalledPack does the same).
                let removed: Vec<String> = m
                    .get("presetIds")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();

                if !state.active_preset_id.is_empty() && removed.contains(&state.active_preset_id) {
                    state.preset_list.retain(|p| !removed.contains(&p.id));

                    if let Some(next) = state.preset_list.first().map(|p| p.id.clone()) {
                        self.load_preset(&next);
                    }
                }

                protocol_ext::apply_extended_message(msg_type, m, state)
            }
            _ => protocol_ext::apply_extended_message(msg_type, m, state),
        }
    }
}

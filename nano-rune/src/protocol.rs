use crate::app_config;
use crate::bridge::EngineTransport;
use crate::i18n::tr;
use crate::model::*;
use crate::protocol_ext;
use crate::saved_filters::resource_origin;
use serde_json::{Value, json};

/// Ergonomic typed JSON field accessors shared across protocol decoders.
pub(crate) trait JsonExt {
    fn str_opt(&self, key: &str) -> Option<&str>;
    fn str_or<'a>(&'a self, key: &str, default: &'a str) -> &'a str;
    fn i64_or(&self, key: &str, default: i64) -> i64;
    fn bool_or(&self, key: &str, default: bool) -> bool;
    fn str_vec(&self, key: &str) -> Vec<String>;
}

impl JsonExt for Value {
    fn str_opt(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(|v| v.as_str())
    }

    fn str_or<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.str_opt(key).unwrap_or(default)
    }

    fn i64_or(&self, key: &str, default: i64) -> i64 {
        self.get(key).and_then(|v| v.as_i64()).unwrap_or(default)
    }

    fn bool_or(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    fn str_vec(&self, key: &str) -> Vec<String> {
        self.get(key)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default()
    }
}

pub struct ProtocolClient {
    pub bridge: Option<EngineTransport>,
    pub roster_seq: i64,
    pub roster_keys: Vec<(String, String)>, // (owner::nodeId, nodeId)
    /// The Scale Guide view last asked for.
    pub(crate) scale_guide_asked: std::cell::RefCell<Value>,
    /// Memoized `resolve_layout_image(image_id) -> Option<path>` so custom layouts do not cross
    /// the C ABI on every frame. Cleared when `layoutLibraryLoaded` or `layoutImagesLoaded` arrives.
    layout_image_cache: std::cell::RefCell<std::collections::HashMap<String, Option<String>>>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DrainResult {
    pub state_changed: bool,
    pub telemetry_changed: bool,
    /// A `tunerUpdate` reading arrived from the engine (~23 Hz).
    pub tuner_changed: bool,
    /// Input, output and node levels, loudness or DSP load: shown by `AppState::live_levels`.
    pub levels_changed: bool,
    /// A message came that was neither levels nor another high-frequency tick, whether or not it
    /// changed anything visible.
    pub other_messages: bool,
}

impl ProtocolClient {
    pub fn new(bridge: Option<EngineTransport>) -> Self {
        Self {
            bridge,
            roster_seq: -1,
            roster_keys: Vec::new(),
            scale_guide_asked: Default::default(),
            layout_image_cache: Default::default(),
        }
    }

    pub fn resolve_layout_image(&self, image_id: &str) -> Option<String> {
        if image_id.is_empty() {
            return None;
        }

        if let Some(cached) = self.layout_image_cache.borrow().get(image_id) {
            return cached.clone();
        }

        let resolved = self.bridge.as_ref()?.resolve_layout_image(image_id);
        self.layout_image_cache
            .borrow_mut()
            .insert(image_id.to_string(), resolved.clone());
        resolved
    }

    pub fn clear_layout_image_cache(&self) {
        self.layout_image_cache.borrow_mut().clear();
    }

    pub fn send(&self, msg_type: &str, mut payload: Value) {
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("type".to_string(), Value::String(msg_type.to_string()));
        } else {
            payload = json!({ "type": msg_type });
        }

        if let Some(b) = &self.bridge {
            b.send(&payload.to_string());
        }
    }

    // ── Common typed UI→engine protocol wrappers ───────────────────────────
    pub fn stop_demo_audio(&self) {
        self.send("stopDemoAudio", json!({}));
    }

    pub fn get_automation(&self) {
        self.send("getAutomation", json!({}));
    }

    pub fn set_midi_log_enabled(&self, enabled: bool) {
        self.send("setMidiLogEnabled", json!({ "enabled": enabled }));
    }

    pub fn cancel_midi_learn(&self) {
        self.send("cancelMidiLearn", json!({}));
    }

    pub fn arm_key_learn(&self, slot_id: &str) {
        self.send("armKeyLearn", json!({ "slotId": slot_id }));
    }

    pub fn request_layout_images(&self) {
        self.send("requestLayoutImages", json!({}));
    }

    pub fn get_riff_library(&self) {
        self.send("getRiffLibrary", json!({}));
    }

    pub fn stop_scale_guide(&self) {
        self.send("scaleGuide", json!({ "action": "stop" }));
    }

    pub fn reveal_file_in_folder(&self, path: &str) {
        self.send("revealFileInFolder", json!({ "path": path }));
    }

    pub fn reindex_local_folders(&self) {
        self.send("reindexLocalFolders", json!({}));
    }

    pub fn request_resource_library(&self) {
        self.send("requestResourceLibrary", json!({}));
    }

    pub fn get_local_index_status(&self) {
        self.send("getLocalIndexStatus", json!({}));
    }

    pub fn check_for_updates(&self, force: bool) {
        self.send("checkForUpdates", json!({ "force": force }));
    }

    pub fn start_tone3000_oauth(&self) {
        self.send("startTone3000OAuth", json!({}));
    }

    pub fn cancel_tone3000_oauth(&self) {
        self.send("cancelTone3000OAuth", json!({}));
    }

    pub fn disconnect_tone3000_oauth(&self) {
        self.send("disconnectTone3000OAuth", json!({}));
    }

    pub fn select_setlist(&self, setlist_id: &str) {
        self.send("selectSetlist", json!({ "setlistId": setlist_id }));
    }

    pub fn set_preset_mix(&self, preset_id: &str, value: f64) {
        self.send("setPresetMix", json!({ "presetId": preset_id, "value": value }));
    }

    pub fn set_preset_pan(&self, preset_id: &str, value: f64) {
        self.send("setPresetPan", json!({ "presetId": preset_id, "value": value }));
    }

    pub fn set_preset_mute(&self, preset_id: &str, mute: bool) {
        self.send("setPresetMute", json!({ "presetId": preset_id, "mute": mute }));
    }

    pub fn set_preset_solo(&self, preset_id: &str, solo: bool) {
        self.send("setPresetSolo", json!({ "presetId": preset_id, "solo": solo }));
    }

    pub fn set_mix_gain(&self, gain_db: f64) {
        self.send("setMixGain", json!({ "gainDb": gain_db }));
    }

    pub fn select_input_levelling_profile(&self, id: &str) {
        self.send("selectInputLevellingProfile", json!({ "id": id }));
    }

    pub fn stop_input_levelling_training(&self) {
        self.send("stopInputLevellingTraining", json!({}));
    }

    /// Announces UI ready (Tier 1). The engine replies synchronously on `uiReady` with the
    /// active preset's resource library, full `state` (including theme, automation, riff library,
    /// custom effects, blends), `compositeLibrary`, `effectCatalog`, and `layoutLibraryLoaded`
    /// so Frame 1 can render the complete signal chain without waiting behind preset lists or
    /// local-index scans.
    pub fn start(&self) {
        self.send("uiReady", json!({}));
        self.send("setSignalDiagnosticsEnabled", json!({ "enabled": true }));
    }

    /// Tier-2 startup requests sent once the first `state` has arrived (after Frame 1 paints
    /// the signal chain). Heavy on-demand views (`getLocalIndexStatus`, `requestLayoutImages`,
    /// `scaleGuide` catalog, full `requestResourceLibrary` usage/disk stats) stay lazy until
    /// those panels open.
    pub fn start_deferred(&self) {
        self.send("getPresetList", json!({}));
        self.send("getPresetFavorites", json!({}));
        self.send("getEffectPresets", json!({}));
        protocol_ext::start_extended(self);
    }

    /// Drains all queued JSON messages from the engine and applies them to `ClientState`.
    /// Returns `true` if any visible state changed.
    pub fn drain(&mut self, state: &mut ClientState) -> bool {
        let r = self.drain_with_kind(state);
        r.state_changed || r.telemetry_changed || r.levels_changed
    }

    /// Like `drain`, but separates real UI state mutations from levels (`sld`, `sldL`,
    /// `dspPerformance`), most of which need no view build, and from other high-frequency ticks,
    /// whose repaints are throttled.
    pub fn drain_with_kind(&mut self, state: &mut ClientState) -> DrainResult {
        let Some(b) = &self.bridge else {
            return DrainResult::default();
        };
        let msgs = b.poll_all();

        if msgs.is_empty() {
            return DrainResult::default();
        }

        let mut res = DrainResult::default();

        for raw in msgs {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                let mt = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                // Shown through `AppState::live_levels`, or read through `levels` / `dsp_perf`.
                let is_levels = matches!(mt, "sld" | "sldL" | "dspPerformance");
                let is_telem = matches!(
                    mt,
                    "sldS"
                        | "sldA"
                        | "tunerUpdate"
                        | "spatialPosition"
                        | "audioDeviceLevels"
                        | "metronomeBeat"
                        | "inputLevellingTraining"
                        | "riffCaptureProgress"
                );
                res.other_messages |= !is_levels && !is_telem;

                if self.apply_message(&val, state) {
                    if is_levels {
                        res.levels_changed = true;
                    } else if is_telem {
                        res.telemetry_changed = true;

                        if mt == "tunerUpdate" {
                            res.tuner_changed = true;
                        }
                    } else {
                        res.state_changed = true;
                    }
                }
            }
        }

        res
    }

    fn apply_message(&mut self, m: &Value, state: &mut ClientState) -> bool {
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
                            let scope = a[0].as_str().unwrap_or("");
                            let preset_id = a[1].as_str().unwrap_or("");
                            let node_id = a[2].as_str().unwrap_or("");
                            let owner = if scope == "pre" || scope == "post" {
                                scope
                            } else {
                                preset_id
                            };
                            state.ext.dsp_perf.sld_roster.push((
                                scope.to_string(),
                                preset_id.to_string(),
                                node_id.to_string(),
                            ));
                            self.roster_keys
                                .push((format!("{owner}::{node_id}"), node_id.to_string()));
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
                    state.telemetry.raw_input.update_from(raw_in, now);
                    state.telemetry.has_raw_input = true;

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
                    state.response_curve = Some(ResponseCurve {
                        node_id,
                        freqs_hz: freqs,
                        mags_db: mags,
                    });
                    state.response_bands_db = m
                        .get("bandsDb")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|b| b.as_array().map(|xs| xs.iter().filter_map(|x| x.as_f64()).collect()))
                                .collect()
                        })
                        .unwrap_or_default();
                    state.response_summary.clear();

                    if let Some(sum) = m.get("summary").and_then(|v| v.as_object()) {
                        for (k, sv) in sum {
                            if let Some(f) = sv.as_f64() {
                                state.response_summary.insert(k.clone(), f);
                            }
                        }
                    }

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
            "toneSharingPresetArchives" => {
                let changed = protocol_ext::apply_extended_message(msg_type, m, state);

                if state.ext.community_publish.step == "uploading" && !state.ext.community_publish.public_b64.is_empty()
                {
                    self.start_tone_sharing_publish_uploads(state);
                }

                changed
            }
            "runeHttpResponse" => {
                let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
                let is_tone_sharing = !req_id.starts_with("ts-pub:put-")
                    && (req_id.starts_with("ts-") || req_id.starts_with("community-"));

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

    fn apply_state(&mut self, m: &Value, state: &mut ClientState) {
        if let Some(view) = m.get("uiViewState").filter(|v| v.is_object()) {
            state.pending_ui_view_state = Some(view.clone());
        }

        if let Some(preset_val) = m.get("preset").filter(|v| v.is_object()) {
            let mut preset = parse_preset(preset_val);

            if let Some(id) = m.get("activePresetId").and_then(|v| v.as_str()) {
                state.active_preset_id = id.to_string();

                if preset.id.is_empty() {
                    preset.id = id.to_string();
                }
            } else {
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

    fn apply_preset_loaded(&mut self, m: &Value, state: &mut ClientState) {
        if let Some(preset_val) = m.get("preset").filter(|v| v.is_object()) {
            let mut preset = parse_preset(preset_val);
            let prev_id = state.active_preset_id.clone();

            if !preset.id.is_empty() {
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

    pub fn step_preset(&self, state: &ClientState, delta: isize) {
        // Steps through the presets the source filter shows (and no factory preset while the
        // packs feature is off), as the WebView's arrows step its filtered list.
        let list: Vec<&PresetSummary> = state
            .preset_list
            .iter()
            .filter(|p| state.preset_passes_source(p))
            .collect();
        let list = if list.is_empty() {
            state.preset_list.iter().collect()
        } else {
            list
        };

        if list.is_empty() {
            return;
        }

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
        self.load_preset(&list[next].id);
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
    fn with_node_options(mut msg: Value, options: &Value) -> Value {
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

fn normalize_theme(t: &str) -> String {
    match t {
        "default" | "gritty" | "" => "dark".to_string(),
        other => other.to_string(),
    }
}

fn parse_level_tuple(arr: &[Value], offset: usize, with_channels: bool) -> LevelReading {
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

fn parse_resource_ref(v: &Value) -> Option<ResourceRef> {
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
    };

    if r.is_empty() { None } else { Some(r) }
}

fn parse_graph(v: &Value) -> SignalGraph {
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

fn parse_preset_summary(v: &Value) -> Option<PresetSummary> {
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
        tags: obj
            .get("tags")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default(),
    })
}

fn apply_preset_saved_message(state: &mut ClientState, m: &Value) {
    if let Some(preset_val) = m.get("preset").filter(|v| v.is_object()) {
        let preset = parse_preset(preset_val);
        let saved_id = preset.id.clone();

        if !saved_id.is_empty() {
            state.active_preset_id = saved_id.clone();

            let summary = PresetSummary {
                id: saved_id.clone(),
                name: preset.name.clone(),
                category: preset.category.clone(),
                source: "user".to_string(),
                description: preset.description.clone(),
                tags: preset.tags.clone(),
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
    state.set_toast(tr("common.presetSaved"));
}

fn apply_effect_presets_to_catalog(state: &mut ClientState, m: &Value) {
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

fn replace_catalog_preserving_presets(state: &mut ClientState, mut parsed: Vec<EffectTypeInfo>) {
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

fn parse_effect_preset(v: &Value, default_source: &str) -> Option<EffectPresetInfo> {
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

fn parse_effect_type(v: &Value) -> Option<EffectTypeInfo> {
    let obj = v.as_object()?;
    let effect_type = obj.get("type")?.as_str()?.to_string();
    let name = obj
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or(&effect_type)
        .to_string();
    let category = obj
        .get("category")
        .and_then(|x| x.as_str())
        .unwrap_or("utility")
        .to_string();
    let requires_resource = obj.get("requiresResource").and_then(|x| x.as_bool()).unwrap_or(false);
    let resource_type = obj
        .get("resourceType")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let mut parameters = Vec::new();

    if let Some(arr) = obj.get("parameters").and_then(|x| x.as_array()) {
        for pv in arr {
            let Some(p) = pv.as_object() else { continue };
            let key = p
                .get("key")
                .or_else(|| p.get("id"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();

            if key.is_empty() {
                continue;
            }

            let (vw_key, vw_vals) = if let Some(vw) = p.get("visibleWhen").and_then(|x| x.as_object()) {
                let k = vw
                    .get("param")
                    .or_else(|| vw.get("key"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let vals = vw
                    .get("values")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|n| n.as_i64().map(|i| i as i32)).collect())
                    .unwrap_or_default();
                (k, vals)
            } else {
                (String::new(), Vec::new())
            };
            parameters.push(EffectParamInfo {
                name: p.get("name").and_then(|x| x.as_str()).unwrap_or(&key).to_string(),
                key,
                unit: p.get("unit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                group: p.get("group").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                min_value: p
                    .get("min")
                    .or_else(|| p.get("minValue"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(0.0),
                max_value: p
                    .get("max")
                    .or_else(|| p.get("maxValue"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(1.0),
                default_value: p
                    .get("default")
                    .or_else(|| p.get("defaultValue"))
                    .and_then(|x| x.as_f64())
                    .unwrap_or(0.0),
                step: p.get("step").and_then(|x| x.as_f64()).unwrap_or(0.0),
                advanced: p.get("advanced").and_then(|x| x.as_bool()).unwrap_or(false),
                log_taper: p.get("logTaper").and_then(|x| x.as_bool()).unwrap_or(false)
                    || p.get("taper").and_then(|x| x.as_str()) == Some("log"),
                labels: p
                    .get("labels")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|l| l.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default(),
                label_info: p
                    .get("labelInfo")
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|li| ParamLabelInfo {
                                group: li.get("group").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                subgroup: li.get("subgroup").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                detail: li.get("detail").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                control: p.get("control").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                visible_when_key: vw_key,
                visible_when_values: vw_vals,
            });
        }
    }

    let presets = obj
        .get("presets")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|v| parse_effect_preset(v, "factory")).collect())
        .unwrap_or_default();
    let exposed_resources = obj
        .get("exposedResources")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|rv| {
                    let ro = rv.as_object()?;
                    Some(ExposedResourceInfo {
                        resource_id: ro.get("resourceId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        display_name: ro
                            .get("displayName")
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.resource"))
                            .to_string(),
                        resource_type: ro
                            .get("resourceType")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        resource_index: ro.get("resourceIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let catalog_hidden = obj.get("catalogHidden").and_then(|x| x.as_bool()).unwrap_or(false);
    let description = obj
        .get("description")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    Some(EffectTypeInfo {
        effect_type,
        name,
        category,
        requires_resource,
        resource_type,
        parameters,
        presets,
        exposed_resources,
        catalog_hidden,
        description,
    })
}

fn parse_library_resource(rtype: &str, v: &Value) -> Option<LibraryResource> {
    let obj = v.as_object()?;
    let id = obj.get("id")?.as_str()?.to_string();
    let meta = obj.get("metadata").and_then(|x| x.as_object());
    let str_field = |k: &str| {
        obj.get(k)
            .and_then(|x| x.as_str())
            .or_else(|| meta.and_then(|m| m.get(k)).and_then(|x| x.as_str()))
            .unwrap_or("")
            .to_string()
    };
    let meta_str = |k: &str| {
        meta.and_then(|m| m.get(k))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let tone_id = {
        let t = meta_str("toneId");

        if t.is_empty() { meta_str("groupId") } else { t }
    };
    let (pack_key, pack_title) = if !tone_id.is_empty() {
        let t = meta_str("toneTitle");
        (
            format!("tone:{tone_id}"),
            if t.is_empty() { meta_str("groupName") } else { t },
        )
    } else {
        let archive = meta_str("factoryArchiveKey");

        if archive.is_empty() {
            (String::new(), String::new())
        } else {
            let title = archive
                .replace(['-', '_'], " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            (format!("archive:{archive}"), title)
        }
    };
    let in_app_data = obj.get("inAppData").and_then(|x| x.as_bool());
    let provider = ["provider", "archiveProvider", "source"]
        .iter()
        .map(|k| meta_str(k))
        .find(|p| !p.is_empty())
        .unwrap_or_default();
    let origin = resource_origin(
        &provider,
        &meta_str("origin"),
        &str_field("filePath"),
        in_app_data.unwrap_or(false),
    )
    .to_string();
    // Who made it (`ResourceCreator` in ResourceIndex.cpp): a provider only when it is somebody.
    let creator = ["creatorName", "authorUsername", "modeledBy", "creator"]
        .iter()
        .map(|k| str_field(k).trim().to_string())
        .find(|c| !c.is_empty())
        .or_else(|| {
            Some(meta_str("provider"))
                .filter(|p| !matches!(p.to_lowercase().as_str(), "local" | "built-in" | "builtin" | "factory"))
        })
        .unwrap_or_default();
    Some(LibraryResource {
        pack_key,
        pack_title,
        name: obj.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string(),
        id,
        resource_type: obj
            .get("resourceType")
            .and_then(|x| x.as_str())
            .unwrap_or(rtype)
            .to_string(),
        category: str_field("category"),
        creator,
        architecture: str_field("architecture"),
        architecture_version: str_field("architectureVersion"),
        gear: str_field("gear"),
        tone_type: str_field("toneType"),
        file_path: str_field("filePath"),
        image_url: str_field("imageUrl"),
        tags: obj
            .get("tags")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default(),
        favorite: obj.get("favorite").and_then(|x| x.as_bool()).unwrap_or(false),
        input_level_dbu: obj
            .get("inputLevelDbu")
            .and_then(|x| x.as_f64())
            .or_else(|| meta.and_then(|m| m.get("inputLevelDbu")).and_then(|x| x.as_f64())),
        output_level_dbu: obj
            .get("outputLevelDbu")
            .and_then(|x| x.as_f64())
            .or_else(|| meta.and_then(|m| m.get("outputLevelDbu")).and_then(|x| x.as_f64())),
        file_missing: obj.get("fileMissing").and_then(|x| x.as_bool()).unwrap_or(false),
        sample_rate: obj
            .get("sampleRate")
            .and_then(|x| x.as_i64())
            .or_else(|| meta.and_then(|m| m.get("sampleRate")).and_then(|x| x.as_i64()))
            .unwrap_or(0) as i32,
        // The engine's library broadcast sends `fileSizeBytes` (PluginControllerBroadcast.cpp).
        size_bytes: obj
            .get("fileSizeBytes")
            .or_else(|| obj.get("sizeBytes"))
            .or_else(|| obj.get("fileSize"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0),
        modified_ms: obj
            .get("modifiedMs")
            .or_else(|| obj.get("updatedAt"))
            .or_else(|| obj.get("createdAt"))
            .and_then(|x| x.as_u64())
            .unwrap_or(0),
        content_hash: str_field("contentHash"),
        provider: meta
            .and_then(|m| m.get("provider"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        provider_key: meta
            .and_then(|m| m.get("providerKey"))
            .and_then(|x| {
                x.as_str()
                    .map(String::from)
                    .or_else(|| x.as_i64().map(|n| n.to_string()))
            })
            .unwrap_or_default(),
        esr: obj
            .get("esr")
            .and_then(|x| x.as_f64())
            .or_else(|| meta.and_then(|m| m.get("esr")).and_then(|x| x.as_f64())),
        in_app_data,
        in_use: obj.get("inUse").and_then(|x| x.as_bool()).unwrap_or(false),
        origin,
    })
}

fn parse_global_chain(v: &Value, gc: &mut GlobalChainConfig) {
    if let Some(n) = v
        .get("inputGain")
        .or_else(|| v.get("inputGainDb"))
        .and_then(|x| x.as_f64())
    {
        gc.input_gain_db = n;
    }

    if let Some(s) = v.get("inputMode").and_then(|x| x.as_str()) {
        gc.input_mode = s.to_string();
    }

    if let Some(b) = v
        .get("outputGain")
        .or_else(|| v.get("outputGainDb"))
        .and_then(|x| x.as_f64())
    {
        gc.output_gain_db = b;
    }

    if let Some(lim) = v.get("limiterEnabled").and_then(|x| x.as_bool()) {
        gc.limiter_enabled = lim;
    }

    for section in ["preChainGraph", "postChainGraph", "pre", "post"] {
        if let Some(nodes) = v.get(section).and_then(|s| s.get("nodes")).and_then(|n| n.as_array()) {
            for node in nodes {
                let id = node.get("id").and_then(|x| x.as_str()).unwrap_or("");
                let en = node
                    .get("enabled")
                    .and_then(|x| x.as_bool())
                    .or_else(|| node.get("bypassed").and_then(|x| x.as_bool()).map(|b| !b))
                    .unwrap_or(true);
                let params = node.get("params").and_then(|x| x.as_object());
                let pnum = |k: &str| params.and_then(|p| p.get(k)).and_then(|x| x.as_f64());

                match id {
                    "global_input" | "global-input" | "input" => {
                        if let Some(g) = pnum("gain") {
                            gc.input_gain_db = g;
                        }
                    }
                    "global_gate" | "global-gate" | "gate" => {
                        gc.gate_enabled = en;

                        if let Some(t) = pnum("threshold") {
                            gc.gate_threshold_db = t;
                        }

                        if let Some(a) = pnum("attack") {
                            gc.gate_attack_ms = a;
                        }

                        if let Some(h) = pnum("hold") {
                            gc.gate_hold_ms = h;
                        }

                        if let Some(r) = pnum("release") {
                            gc.gate_release_ms = r;
                        }

                        if let Some(hy) = pnum("hysteresis") {
                            gc.gate_hysteresis_db = hy;
                        }

                        if let Some(rg) = pnum("range") {
                            gc.gate_range_db = rg;
                        }

                        if let Some(sl) = pnum("stereoLink") {
                            gc.gate_stereo_link = sl >= 0.5;
                        }

                        if let Some(md) = pnum("mode") {
                            gc.gate_mode = md.round() as i32;
                        }

                        if let Some(sw) = pnum("swell") {
                            gc.gate_swell_ms = sw;
                        }
                    }
                    "global_pickup" | "global-pickup" | "pickup" => {
                        gc.pickup_enabled = en;

                        if let Some(po) = params {
                            for (k, pv) in po {
                                if let Some(f) = pv.as_f64() {
                                    gc.pickup_params.insert(k.clone(), f);
                                }
                            }
                        }
                    }
                    "global_transpose" | "global-transpose" | "transpose" => {
                        if let Some(s) = pnum("semitones") {
                            gc.transpose_semitones = if en { s } else { 0.0 };
                        }
                    }
                    "global_eq" | "global-eq" | "eq" => {
                        gc.eq_enabled = en;

                        if let Some(g) = pnum("lowGain") {
                            gc.eq_bands[0].gain_db = g;
                        }

                        if let Some(f) = pnum("lowFreq") {
                            gc.eq_bands[0].freq_hz = f;
                        }

                        if let Some(q) = pnum("lowQ") {
                            gc.eq_bands[0].q = q;
                        }

                        if let Some(s) = pnum("lowShape") {
                            gc.eq_low_shape = s.round() as i32;
                        }

                        if let Some(g) = pnum("lowMidGain") {
                            gc.eq_bands[1].gain_db = g;
                        }

                        if let Some(f) = pnum("lowMidFreq") {
                            gc.eq_bands[1].freq_hz = f;
                        }

                        if let Some(q) = pnum("lowMidQ") {
                            gc.eq_bands[1].q = q;
                        }

                        if let Some(g) = pnum("highMidGain") {
                            gc.eq_bands[2].gain_db = g;
                        }

                        if let Some(f) = pnum("highMidFreq") {
                            gc.eq_bands[2].freq_hz = f;
                        }

                        if let Some(q) = pnum("highMidQ") {
                            gc.eq_bands[2].q = q;
                        }

                        if let Some(g) = pnum("highGain") {
                            gc.eq_bands[3].gain_db = g;
                        }

                        if let Some(f) = pnum("highFreq") {
                            gc.eq_bands[3].freq_hz = f;
                        }

                        if let Some(q) = pnum("highQ") {
                            gc.eq_bands[3].q = q;
                        }

                        if let Some(s) = pnum("highShape") {
                            gc.eq_high_shape = s.round() as i32;
                        }
                    }
                    "global_doubler" | "global-doubler" | "doubler" => {
                        gc.doubler_enabled = en;

                        if let Some(d) = pnum("time").or_else(|| pnum("delay")) {
                            gc.doubler_delay_ms = d;
                        }

                        if let Some(mx) = pnum("mix") {
                            gc.doubler_mix = mx;
                        }

                        if let Some(dt) = pnum("detune") {
                            gc.doubler_detune = dt;
                        }
                    }
                    "global_output" | "global-output" | "output" => {
                        if let Some(g) = pnum("gain") {
                            gc.output_gain_db = g;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod library_resource_tests {
    use super::*;

    #[test]
    fn creator_and_origin_read_as_in_the_other_uis() {
        for (metadata, creator, origin) in [
            (
                json!({"creatorName": "Sam", "creator": "x", "provider": "tone3000"}),
                "Sam",
                "tone3000",
            ),
            (json!({"modeledBy": " Ann "}), "Ann", "local"),
            (json!({"provider": "factory-archives"}), "factory-archives", "imported"),
            (json!({"provider": "built-in"}), "", "built-in"),
            (json!({"origin": "folder-browser"}), "", "local"),
        ] {
            let entry = json!({"id": "a", "filePath": "C:/amps/a.nam", "inUse": true, "metadata": metadata});
            let r = parse_library_resource("nam", &entry).unwrap();
            assert_eq!(
                (r.creator.as_str(), r.origin.as_str(), r.in_use),
                (creator, origin, true),
                "{metadata}"
            );
        }
    }

    #[test]
    fn global_chain_nodes_default_to_enabled_when_field_is_omitted() {
        // PresetTypesJson.h omits `"enabled"` whenever `node.enabled == true`.
        let global_chain = json!({
            "inputGain": 1.5,
            "outputGain": -2.0,
            "preChainGraph": {
                "nodes": [
                    { "id": "global_gate", "params": { "threshold": -48.0 } },
                    { "id": "global_pickup", "params": { "mix": 0.5 } },
                    { "id": "global_transpose", "params": { "semitones": -3.0 } }
                ]
            },
            "postChainGraph": {
                "nodes": [
                    { "id": "global_eq", "params": { "lowGain": 2.0 } },
                    { "id": "global_doubler", "params": { "time": 12.0 } }
                ]
            }
        });

        let mut gc = GlobalChainConfig::default();
        parse_global_chain(&global_chain, &mut gc);
        assert!(gc.gate_enabled);
        assert!(gc.pickup_enabled);
        assert_eq!(gc.transpose_semitones, -3.0);
        assert!(gc.eq_enabled);
        assert!(gc.doubler_enabled);

        // Explicit `"enabled": false` and legacy `"bypassed": true` must still turn stages off.
        let disabled_chain = json!({
            "preChainGraph": {
                "nodes": [
                    { "id": "global_gate", "enabled": false, "params": { "threshold": -48.0 } },
                    { "id": "global_transpose", "enabled": false, "params": { "semitones": -3.0 } }
                ]
            },
            "postChainGraph": {
                "nodes": [
                    { "id": "global_eq", "bypassed": true },
                    { "id": "global_doubler", "bypassed": false, "params": { "time": 15.0 } }
                ]
            }
        });

        parse_global_chain(&disabled_chain, &mut gc);
        assert!(!gc.gate_enabled);
        assert_eq!(gc.transpose_semitones, 0.0);
        assert!(!gc.eq_enabled);
        assert!(gc.doubler_enabled);
    }

    #[test]
    fn composite_preset_activates_edit_mode_and_resolves_legacy_effect_aliases() {
        let mut state = ClientState::default();
        let composite_preset = json!({
            "id": "clean-jazz-channel",
            "name": "Clean Jazz Channel",
            "category": "channel",
            "graph": {
                "nodes": [
                    { "id": "in", "type": "input" },
                    { "id": "comp", "type": "compressor_opto" },
                    { "id": "amp", "type": "amp_nam" },
                    { "id": "cab", "type": "cab_ir" },
                    { "id": "verb", "type": "reverb_room" },
                    { "id": "out", "type": "output" }
                ],
                "edges": []
            },
            "composite": {
                "effectCategory": "channel",
                "exposedParams": [],
                "exposedResources": []
            }
        });
        let p = parse_preset(&composite_preset);
        assert_eq!(
            p.graph.find_node("comp").unwrap().node_type,
            "9651c79e-6530-4c23-9150-aa4c0ff2f1d8"
        );
        assert_eq!(
            p.graph.find_node("amp").unwrap().node_type,
            "49ea214c-91e6-41f9-bd27-ad6eec0ae90a"
        );
        assert_eq!(p.graph.find_node("cab").unwrap().node_type, GUID_IR_CAB);
        assert_eq!(
            p.graph.find_node("verb").unwrap().node_type,
            "7467cbf1-6c7f-4f07-b5dd-a303d25b475c"
        );

        state.active_preset = Some(p);
        state.active_preset_dirty = true;
        sync_composite_edit_from_active_preset(&mut state);
        assert!(state.ext.composite_edit.active);
        assert_eq!(state.ext.composite_edit.composite_id, "clean-jazz-channel");
        assert_eq!(state.ext.composite_edit.name, "Clean Jazz Channel");
        assert!(state.ext.composite_edit.dirty);

        // Loading a normal preset exits composite edit mode cleanly.
        state.active_preset = Some(parse_preset(&json!({ "id": "p1", "name": "Normal" })));
        sync_composite_edit_from_active_preset(&mut state);
        assert!(!state.ext.composite_edit.active);
    }

    #[test]
    fn preset_saved_updates_active_preset_and_marks_summary_as_user() {
        let mut state = ClientState {
            active_preset_id: "factory-1".to_string(),
            preset_list: vec![PresetSummary {
                id: "factory-1".to_string(),
                name: "Factory Crunch".to_string(),
                category: "Factory".to_string(),
                source: "factory".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };

        let msg = json!({
            "type": "presetSaved",
            "sceneId": "scene-1",
            "preset": {
                "id": "user-copy-1",
                "name": "My Crunch Copy",
                "category": "User",
                "description": "Tweaked",
                "tags": ["rhythm"],
                "graph": { "nodes": [], "edges": [] }
            }
        });
        apply_preset_saved_message(&mut state, &msg);

        assert_eq!(state.active_preset_id, "user-copy-1");
        let summary = state
            .find_preset_summary("user-copy-1")
            .expect("user copy in preset_list");
        assert_eq!(summary.source, "user");
        assert_eq!(summary.name, "My Crunch Copy");
        assert!(!state.active_preset_dirty);
        assert!(!state.active_preset_created);
    }

    #[test]
    fn effect_presets_arriving_before_catalog_survive_catalog_load() {
        let mut state = ClientState::default();
        let presets_msg = json!({
            "type": "effectPresets",
            "byEffectType": {
                "noise_gate": [
                    { "id": "user-gate-1", "name": "A2Gate", "parameters": { "threshold": -45.0 } }
                ]
            }
        });
        state.cached_effect_presets = Some(presets_msg.clone());
        apply_effect_presets_to_catalog(&mut state, &presets_msg);
        assert!(state.catalog.is_empty());

        // Catalog arrives later with canonical GUID for Noise Gate.
        let gate_guid = canonical_effect_type("noise_gate").to_string();
        let catalog = vec![EffectTypeInfo {
            effect_type: gate_guid.clone(),
            name: "Noise Gate".to_string(),
            presets: vec![EffectPresetInfo {
                id: "factory-tight".to_string(),
                name: "Tight".to_string(),
                source: "factory".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        replace_catalog_preserving_presets(&mut state, catalog);

        let eff = state.find_effect_type(&gate_guid).expect("noise gate in catalog");
        assert!(
            eff.presets
                .iter()
                .any(|p| p.id == "factory-tight" && p.source == "factory")
        );
        assert!(eff.presets.iter().any(|p| p.id == "user-gate-1" && p.name == "A2Gate"));
    }

    #[test]
    fn effect_response_falls_back_to_request_id_prefix_for_node_id() {
        let mut client = ClientState::default();
        let mut proto = ProtocolClient::new(None);
        let msg = json!({
            "type": "effectResponse",
            "requestId": "resp:cab-node-42",
            "effectType": "116e750c-560e-4f0c-85a1-0cc6969ef364",
            "frequencies": [20.0, 100.0, 1000.0, 10000.0],
            "magnitudesDb": [-18.0, 2.5, -1.0, -24.0]
        });
        assert!(proto.apply_message(&msg, &mut client));
        let curve = client.response_curve.expect("response_curve populated");
        assert_eq!(curve.node_id, "cab-node-42");
        assert_eq!(curve.freqs_hz.len(), 4);
        assert_eq!(curve.mags_db.len(), 4);
    }
}

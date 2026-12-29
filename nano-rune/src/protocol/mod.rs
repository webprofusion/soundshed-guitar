mod apply;
mod apply_state;
mod commands_chain;
mod commands_misc;
mod parse_catalog;
mod parse_graph;
#[cfg(test)]
mod tests;

use parse_catalog::*;
use parse_graph::*;
pub(crate) use parse_graph::{parse_preset, sync_composite_edit_from_active_preset};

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
    pub fn start_deferred(&self, own_devices: bool) {
        self.send("getPresetList", json!({}));
        self.send("getPresetFavorites", json!({}));
        self.send("getEffectPresets", json!({}));
        protocol_ext::start_extended(self);
        // For Settings, which counts the controls MIDI can reach.
        self.get_automation();

        // Play says when the setup means silence; the engine sends each later change by itself.
        if own_devices {
            self.audio_device_action("getState", json!({}));
        }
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
}

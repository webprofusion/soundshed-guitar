#![allow(dead_code)]

use crate::model::*;
use crate::model_ext::*;
use crate::protocol::ProtocolClient;
use serde_json::{Value, json};

pub const TONE_SHARING_API: &str = "https://api-guitar.soundshed.com/v1";
pub const TONE3000_API: &str = "https://api-guitar.soundshed.com/v1/resourcesearch";
pub const TONE3000_OFFICIAL_API: &str = "https://www.tone3000.com/api/v1";
pub const SCALE_GUIDE_PREVIEW_ID: &str = "scale-guide";

fn decode_base64_bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((s.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\r' | b'\n' | b'\t' => continue,
            _ => continue,
        };
        buf = (buf << 6) | (v as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}

fn parse_waveform_f32(v: &Value) -> Vec<f32> {
    if let Some(s) = v.as_str() {
        let bytes = decode_base64_bytes(s);
        bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    } else if let Some(arr) = v.as_array() {
        arr.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect()
    } else {
        Vec::new()
    }
}

fn parse_folder_node(f: &Value, parent_id: &str) -> Option<PresetFolder> {
    let id = f.get("id").and_then(|x| x.as_str())?.to_string();
    let name = f.get("name").and_then(|x| x.as_str()).unwrap_or("Folder").to_string();
    let pid = f
        .get("parentId")
        .and_then(|x| x.as_str())
        .unwrap_or(parent_id)
        .to_string();
    let preset_ids = f
        .get("presetIds")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let children = f
        .get("children")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|c| parse_folder_node(c, &id)).collect())
        .unwrap_or_default();
    Some(PresetFolder {
        id,
        name,
        parent_id: pid,
        preset_ids,
        children,
    })
}

/// Requests all extended engine datasets on startup (folders, ratings, recents, setlists,
/// looper, riffs, input levelling, automation, app info, scale guide catalog, input mode).
pub fn start_extended(proto: &ProtocolClient) {
    proto.send("getPresetFolders", json!({}));
    proto.send("getPresetRatings", json!({}));
    proto.send("getPresetRecents", json!({}));
    proto.send("getSetlists", json!({}));
    proto.send("getInputLevelling", json!({}));
    proto.send("setInputMode", json!({}));
    proto.send("getAutomation", json!({}));
    proto.send("getAppInfo", json!({}));
    proto.send("getLooperState", json!({}));
    proto.send("getLooperProjects", json!({}));
    proto.send("getRiffLibrary", json!({}));
    proto.send("getCompositePresetList", json!({}));
    proto.send("scaleGuide", json!({ "action": "catalog" }));
}

/// Parses extended fields embedded in the main `"state"` message.
pub fn apply_extended_state(m: &Value, state: &mut ClientState) {
    if let Some(env) = m.get("environment").and_then(|v| v.as_object()) {
        let e = &mut state.ext.environment;
        if let Some(b) = env.get("standalone").and_then(|x| x.as_bool()) { e.standalone = b; }
        if let Some(b) = env.get("audioDeviceSettings").and_then(|x| x.as_bool()) { e.audio_device_settings = b; }
        if let Some(b) = env.get("nativeEditor").and_then(|x| x.as_bool()) { e.native_editor = b; }
        if let Some(b) = env.get("nativeEditorOnly").and_then(|x| x.as_bool()) { e.native_editor_only = b; }
        if let Some(b) = env.get("runeNativeEditor").and_then(|x| x.as_bool()) { e.rune_native_editor = b; }
        if let Some(s) = env.get("version").and_then(|x| x.as_str()) {
            e.version = s.to_string();
            state.ext.app_info.version = s.to_string();
        }
        if let Some(s) = env.get("os").and_then(|x| x.as_str()) {
            e.os = s.to_string();
            state.ext.app_info.os = s.to_string();
        }
        if let Some(s) = env.get("cpu").and_then(|x| x.as_str()) {
            e.cpu = s.to_string();
            state.ext.app_info.cpu = s.to_string();
        }
    }
    if let Some(settings) = m.get("appSettings").and_then(|v| v.as_object()) {
        for (k, v) in settings {
            state.ext.app_settings.insert(k.clone(), v.clone());
        }
        if let Some(favs) = settings.get("resources.favorites").and_then(|v| v.as_array()) {
            state.ext.resource_favorites = favs
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
        }
        if let Some(pfavs) = settings.get("plugins.hostFavorites").and_then(|v| v.as_array()) {
            state.ext.hosted_plugin_favorites = pfavs
                .iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect();
        }
        if let Some(roots) = settings.get("resources.folderBrowser.roots").and_then(|v| v.as_array()) {
            state.ext.watch_folders = roots
                .iter()
                .filter_map(|x| {
                    x.as_str()
                        .map(String::from)
                        .or_else(|| x.get("path").and_then(|p| p.as_str()).map(String::from))
                })
                .collect();
        }
        if let Some(sel) = settings.get("demoAudio.selectedId").and_then(|v| v.as_str()) {
            if !sel.trim().is_empty() {
                state.active_demo_clip_id = sel.to_string();
            }
        }
        if let Some(sr) = settings.get("demoAudio.renderSampleRate").and_then(|v| v.as_i64()) {
            state.demo_render_sample_rate = sr as i32;
        }
        if let Some(bfavs) = settings.get("jam.youtubeFavorites").and_then(|v| v.as_array()) {
            state.ext.backing_favorites = bfavs
                .iter()
                .filter_map(|it| {
                    let vid = it.get("videoId").or_else(|| it.get("id")).and_then(|x| x.as_str())?.to_string();
                    Some(BackingTrackVideo {
                        video_id: vid,
                        title: it.get("title").and_then(|x| x.as_str()).unwrap_or("Backing Track").to_string(),
                        channel: it.get("channelTitle").or_else(|| it.get("channel")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        thumbnail_url: it.get("thumbnailUrl").or_else(|| it.get("thumbnail")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    })
                })
                .collect();
        }
    }
    if let Some(ui) = m.get("uiSettings").and_then(|v| v.as_object()) {
        let z = ui
            .get("native")
            .and_then(|n| n.get("zoom"))
            .or_else(|| ui.get("zoom"))
            .and_then(|x| x.as_f64());
        if let Some(zoom) = z {
            state.zoom = (zoom as f32).clamp(0.5, 2.0);
        }
    }
    if let Some(arr) = m.get("activePresetIds").and_then(|v| v.as_array()) {
        state.ext.mixer.active_preset_ids = arr
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
    }
    if let Some(mixer) = m.get("mixer").and_then(|v| v.as_object()) {
        if let Some(g) = mixer.get("mixGainDb").and_then(|v| v.as_f64()) {
            state.ext.mixer.mix_gain_db = g;
        }
        // Engine sends `mixer.presets` (not `mixer.slots`), with `"mute"` and `"input1"`/`"input2"`/`"all"`.
        if let Some(slots) = mixer
            .get("presets")
            .or_else(|| mixer.get("slots"))
            .and_then(|v| v.as_object())
        {
            for (pid, sv) in slots {
                state.ext.mixer.slots.insert(
                    pid.clone(),
                    MixerSlotState {
                        preset_id: pid.clone(),
                        mix: sv.get("mix").and_then(|x| x.as_f64()).unwrap_or(1.0).clamp(0.0, 1.0),
                        pan: sv.get("pan").and_then(|x| x.as_f64()).unwrap_or(0.0),
                        muted: sv
                            .get("mute")
                            .or_else(|| sv.get("muted"))
                            .and_then(|x| x.as_bool())
                            .unwrap_or(false),
                        solo: sv.get("solo").and_then(|x| x.as_bool()).unwrap_or(false),
                        input_source: sv
                            .get("inputSource")
                            .and_then(|x| x.as_str())
                            .unwrap_or("all")
                            .to_string(),
                    },
                );
            }
        }
    }
    if let Some(metro) = m.get("metronome").and_then(|v| v.as_object()) {
        apply_metronome_obj(metro, state);
    }
    if let Some(clips) = m.get("demoClips").and_then(|v| v.as_array()) {
        let parsed: Vec<DemoClip> = clips
            .iter()
            .filter_map(|c| {
                let id = c.get("id").and_then(|x| x.as_str())?.to_string();
                let name = c
                    .get("name")
                    .or_else(|| c.get("title"))
                    .and_then(|x| x.as_str())
                    .unwrap_or(&id)
                    .to_string();
                Some(DemoClip { id, name })
            })
            .collect();
        if !parsed.is_empty() {
            state.demo_clips = parsed;
            if state.active_demo_clip_id.is_empty() {
                state.active_demo_clip_id = state.demo_clips[0].id.clone();
            }
        }
    }
    if let Some(riffs) = m.get("riffLibrary").and_then(|v| v.as_object()) {
        apply_riff_library_obj(riffs, &mut state.ext.riffs);
    }
    if let Some(auto) = m.get("automation").and_then(|v| v.as_object()) {
        apply_automation_obj(auto, &mut state.ext.automation);
    }
}

/// Handles all extended engine -> UI JSON messages (and `runeHttpResponse`).
pub fn apply_extended_message(msg_type: &str, m: &Value, state: &mut ClientState) -> bool {
    match msg_type {
        // ── Presets metadata & folders ───────────────────────────────────
        "presetFolders" => {
            if let Some(af) = m.get("activeFolderId").and_then(|v| v.as_str()) {
                state.ext.active_folder_id = af.to_string();
            }
            if let Some(arr) = m.get("folders").and_then(|v| v.as_array()) {
                state.ext.preset_folders = arr
                    .iter()
                    .filter_map(|f| parse_folder_node(f, ""))
                    .collect();
            }
            true
        }
        "presetRatings" => {
            if let Some(obj) = m.get("ratings").and_then(|v| v.as_object()) {
                state.ext.preset_ratings.clear();
                for (k, v) in obj {
                    if let Some(r) = v.as_i64() {
                        state.ext.preset_ratings.insert(k.clone(), r as i32);
                    }
                }
            }
            true
        }
        "presetRecents" => {
            if let Some(arr) = m.get("presetIds").and_then(|v| v.as_array()) {
                state.ext.preset_recents = arr
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect();
            }
            true
        }
        "presetDirtyChanged" => {
            if let Some(d) = m.get("dirty").and_then(|v| v.as_bool()) {
                state.active_preset_dirty = d;
            }
            true
        }
        "presetSaved" | "presetImported" => {
            state.active_preset_dirty = false;
            state.toast = Some("Preset saved".to_string());
            true
        }
        "outputMutedChanged" => {
            if let Some(muted) = m.get("muted").and_then(|v| v.as_bool()) {
                state.output_muted = muted;
            }
            true
        }
        "compositePresetList" => {
            if let Some(arr) = m.get("compositePresets").and_then(|v| v.as_array()) {
                state.ext.mixer.composite_presets = arr
                    .iter()
                    .filter_map(|c| {
                        let id = c.get("id").and_then(|x| x.as_str())?.to_string();
                        let name = c.get("name").and_then(|x| x.as_str()).unwrap_or(&id).to_string();
                        Some((id, name))
                    })
                    .collect();
            }
            true
        }
        // ── Demo preview status ──────────────────────────────────────────
        "previewStarted" => {
            let pid = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if pid != SCALE_GUIDE_PREVIEW_ID {
                state.demo_playing = true;
                if !pid.is_empty() {
                    if state.demo_clips.iter().any(|c| c.id == pid) {
                        state.active_demo_clip_id = pid.to_string();
                    } else if state.ext.riffs.riffs.iter().any(|r| r.take_id == pid) {
                        state.active_demo_clip_id = format!("riff:{pid}");
                        state.ext.riffs.playing_take_id = pid.to_string();
                    }
                }
            }
            true
        }
        "previewComplete" | "previewStopped" => {
            let pid = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if pid != SCALE_GUIDE_PREVIEW_ID {
                state.demo_playing = false;
                state.ext.riffs.playing_take_id.clear();
            }
            true
        }
        "demoAudioRenderSaved" => {
            let path = m.get("path").and_then(|v| v.as_str()).unwrap_or("WAV");
            state.toast = Some(format!("Demo WAV saved: {path}"));
            true
        }
        "demoAudioRenderFailed" => {
            let msg = m.get("message").and_then(|v| v.as_str()).unwrap_or("Render failed");
            state.toast = Some(format!("Demo render failed: {msg}"));
            true
        }
        // ── Telemetry: Spectrum (`sldS`), Loudness (`sldL`), Analyzer (`sldA`), Spatial, DSP Perf ──
        "sldRoster" => {
            if let Some(sr) = m.get("spectrogramRange").and_then(|v| v.as_array()) {
                if sr.len() >= 4 {
                    state.ext.analyzer.spectrogram_range = [
                        sr[0].as_f64().unwrap_or(-90.0),
                        sr[1].as_f64().unwrap_or(0.0),
                        sr[2].as_f64().unwrap_or(20.0),
                        sr[3].as_f64().unwrap_or(20000.0),
                    ];
                }
            }
            if let Some(br) = m.get("barkRange").and_then(|v| v.as_array()) {
                if br.len() >= 4 {
                    state.ext.analyzer.bark_range = [
                        br[0].as_f64().unwrap_or(-90.0),
                        br[1].as_f64().unwrap_or(0.0),
                        br[2].as_f64().unwrap_or(20.0),
                        br[3].as_f64().unwrap_or(20000.0),
                    ];
                }
            }
            false
        }
        "sldS" => {
            if let Some(bins) = m.get("s").and_then(|v| v.as_array()) {
                state.spectrum_bins = bins.iter().filter_map(|x| x.as_f64()).collect();
                if let Some(ob) = m.get("o").and_then(|v| v.as_array()) {
                    state.output_spectrum_bins = ob.iter().filter_map(|x| x.as_f64()).collect();
                }
                if let Some(r) = m.get("r").and_then(|v| v.as_array()) {
                    if r.len() >= 2 && !state.spectrum_bins.is_empty() {
                        let min_hz = r[0].as_f64().unwrap_or(20.0).max(1.0);
                        let max_hz = r[1].as_f64().unwrap_or(20000.0).max(min_hz + 1.0);
                        let n = state.spectrum_bins.len();
                        state.spectrum_freqs = (0..n)
                            .map(|i| {
                                let t = i as f64 / (n.saturating_sub(1).max(1)) as f64;
                                min_hz * (max_hz / min_hz).powf(t)
                            })
                            .collect();
                    }
                }
                if let Some(bands) = m.get("b").and_then(|v| v.as_array()) {
                    state.ext.multiband_bands = bands
                        .iter()
                        .filter_map(|bv| {
                            let arr = bv.as_array()?;
                            if arr.len() < 4 {
                                return None;
                            }
                            Some(MultibandBandState {
                                low_hz: arr[0].as_f64().unwrap_or(20.0),
                                high_hz: arr[1].as_f64().unwrap_or(20000.0),
                                gr_db: arr[2].as_f64().unwrap_or(0.0),
                                level_db: arr[3].as_f64().unwrap_or(-120.0),
                                threshold_db: arr.get(4).and_then(|x| x.as_f64()),
                            })
                        })
                        .collect();
                }
                return true;
            }
            false
        }
        "sldL" => {
            if let Some(arr) = m.get("l").and_then(|v| v.as_array()) {
                if arr.len() >= 4 {
                    let lr = LoudnessReading {
                        momentary: arr[0].as_f64().unwrap_or(-120.0),
                        short_term: arr[1].as_f64().unwrap_or(-120.0),
                        integrated: arr[2].as_f64().unwrap_or(-120.0),
                        integrated_seconds: arr[3].as_f64().unwrap_or(0.0),
                    };
                    if m.get("scope").and_then(|v| v.as_str()) == Some("output") {
                        state.ext.dsp_perf.output_loudness = lr;
                    } else {
                        state.ext.dsp_perf.node_loudness = lr;
                    }
                    return true;
                }
            }
            false
        }
        "sldA" => {
            let an = &mut state.ext.analyzer;
            if let Some(id) = m.get("id").and_then(|v| v.as_str()) {
                an.node_id = id.to_string();
            }
            // Engine `sldA.l`: [peakPercent, rmsPercent, rmsDbu, rmsDbv, rmsVolts, momentaryLufs, shortTermLufs, integratedLufs, activeChannelCount, stereoFlag, loudnessValidFlag]
            if let Some(l) = m.get("l").and_then(|v| v.as_array()) {
                if l.len() >= 2 {
                    an.peak_percent = l[0].as_f64().unwrap_or(0.0);
                    an.rms_percent = l[1].as_f64().unwrap_or(0.0);
                    an.peak_dbfs = if an.peak_percent > 1e-4 { 20.0 * (an.peak_percent / 100.0).log10() } else { -120.0 };
                    an.rms_dbfs = if an.rms_percent > 1e-4 { 20.0 * (an.rms_percent / 100.0).log10() } else { -120.0 };
                }
                if l.len() >= 5 {
                    an.rms_dbu = l[2].as_f64().unwrap_or(-120.0);
                    an.rms_dbv = l[3].as_f64().unwrap_or(-120.0);
                    an.rms_volts = l[4].as_f64().unwrap_or(0.0);
                }
                if l.len() >= 8 {
                    an.momentary_lufs = l[5].as_f64().unwrap_or(-120.0);
                    an.short_term_lufs = l[6].as_f64().unwrap_or(-120.0);
                    an.integrated_lufs = l[7].as_f64().unwrap_or(-120.0);
                }
                if l.len() >= 11 {
                    an.active_channels = l[8].as_f64().unwrap_or(0.0).round() as i32;
                    an.stereo = l[9].as_f64().unwrap_or(0.0) >= 0.5;
                    an.loudness_valid = l[10].as_f64().unwrap_or(0.0) >= 0.5;
                }
            }
            if let Some(b) = m.get("b").and_then(|v| v.as_array()) {
                an.bark_bands = b.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }
            if let Some(s) = m.get("s").and_then(|v| v.as_array()) {
                let row: Vec<f32> = s.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                if !row.is_empty() {
                    an.spectrogram_rows.push(row);
                    if an.spectrogram_rows.len() > 96 {
                        an.spectrogram_rows.remove(0);
                    }
                }
            }
            true
        }
        "spatialPosition" => {
            if let Some(nodes) = m.get("nodes").and_then(|v| v.as_array()) {
                let chosen = nodes
                    .iter()
                    .find(|n| {
                        n.get("nodeId")
                            .and_then(|x| x.as_str())
                            .is_some_and(|id| id == state.ext.spatial.node_id)
                    })
                    .or_else(|| nodes.first());
                if let Some(first) = chosen {
                    let nid = first.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let az = first.get("azimuth").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    let el = first.get("elevation").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    let dist = first.get("distance").and_then(|x| x.as_f64()).unwrap_or(1.0);
                    state.ext.spatial.node_id = nid;
                    state.ext.spatial.azimuth = az;
                    state.ext.spatial.elevation = el;
                    state.ext.spatial.distance = dist;
                    state.ext.spatial.itd_us = first.get("itdUs").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    state.ext.spatial.ild_db = first.get("ildDb").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    state.ext.spatial.moving = first.get("moving").and_then(|x| x.as_bool()).unwrap_or(false);
                    state.ext.spatial.trail.push((az as f32, dist as f32));
                    if state.ext.spatial.trail.len() > 96 {
                        state.ext.spatial.trail.remove(0);
                    }
                    return true;
                }
            }
            false
        }
        "dspPerformance" => {
            if let Some(stats) = m.get("stats").and_then(|v| v.as_object()) {
                let dp = &mut state.ext.dsp_perf;
                dp.total_processing_us = stats.get("totalProcessingTimeUs").and_then(|v| v.as_f64()).unwrap_or(0.0);
                dp.real_time_us = stats.get("realTimeUs").and_then(|v| v.as_f64()).unwrap_or(10667.0);
                dp.dsp_load_percent = stats.get("dspLoadPercent").and_then(|v| v.as_f64()).unwrap_or(0.0);
                dp.peak_dsp_load_percent = stats.get("peakDspLoadPercent").and_then(|v| v.as_f64()).unwrap_or(dp.dsp_load_percent);
                dp.total_latency_samples = stats.get("totalLatencySamples").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                dp.load_history.push(dp.dsp_load_percent as f32);
                if dp.load_history.len() > 60 {
                    dp.load_history.remove(0);
                }
                if let Some(nt) = stats.get("nodeProcessingTimesUs").and_then(|v| v.as_object()) {
                    dp.node_times_us.clear();
                    for (k, v) in nt {
                        if let Some(f) = v.as_f64() {
                            dp.node_times_us.insert(k.clone(), f);
                        }
                    }
                }
                if let Some(nl) = stats.get("nodeLatencySamples").and_then(|v| v.as_object()) {
                    dp.node_latency_samples.clear();
                    for (k, v) in nl {
                        if let Some(i) = v.as_i64() {
                            dp.node_latency_samples.insert(k.clone(), i as i32);
                        }
                    }
                }
                state.telemetry.dsp_load_percent = dp.dsp_load_percent;
            }
            if let Some(sr) = m.get("sampleRate").and_then(|v| v.as_f64()) {
                state.ext.dsp_perf.sample_rate = sr;
                state.telemetry.sample_rate = sr;
            }
            if let Some(bs) = m.get("blockSize").and_then(|v| v.as_i64()) {
                state.ext.dsp_perf.block_size = bs as i32;
            }
            true
        }
        // ── Gate Learn & IR Alignment ────────────────────────────────────
        "gateLearnStatus" => {
            let gl = &mut state.ext.gate_learn;
            gl.scope = m.get("scope").and_then(|v| v.as_str()).unwrap_or("").to_string();
            gl.node_id = m.get("nodeId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            gl.state = m.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
            gl.progress = m.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0);
            gl.level_db = m.get("levelDb").and_then(|v| v.as_f64()).unwrap_or(-120.0);
            gl.noise_floor_db = m.get("noiseFloorDb").and_then(|v| v.as_f64()).unwrap_or(-90.0);
            gl.spread_db = m.get("spreadDb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            gl.threshold_db = m.get("thresholdDb").and_then(|v| v.as_f64()).unwrap_or(-60.0);
            gl.reason = m.get("reason").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(bands) = m.get("bands").and_then(|v| v.as_array()) {
                gl.bands_floor_db = bands
                    .iter()
                    .map(|b| b.get("noiseFloorDb").and_then(|x| x.as_f64()).unwrap_or(-90.0))
                    .collect();
                gl.bands_level_db = bands
                    .iter()
                    .map(|b| b.get("levelDb").and_then(|x| x.as_f64()).unwrap_or(-120.0))
                    .collect();
                gl.bands_threshold_db = bands
                    .iter()
                    .map(|b| b.get("thresholdDb").and_then(|x| x.as_f64()).unwrap_or(-60.0))
                    .collect();
            }
            true
        }
        "irAlignment" => {
            let ia = &mut state.ext.ir_alignment;
            ia.sample_rate = m.get("sampleRate").and_then(|v| v.as_f64()).unwrap_or(48000.0);
            ia.aligned_offset_ms = m.get("alignedOffsetMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            ia.invert_b = m.get("invertB").and_then(|v| v.as_bool()).unwrap_or(false);
            ia.match_score = m.get("match").and_then(|v| v.as_f64()).unwrap_or(0.0);
            ia.onset_a_ms = m.get("onsetAMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            ia.onset_b_ms = m.get("onsetBMs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if let Some(a) = m.get("waveformA") {
                ia.waveform_a = parse_waveform_f32(a);
            }
            if let Some(b) = m.get("waveformB") {
                ia.waveform_b = parse_waveform_f32(b);
            }
            if let Some(mo) = m.get("matchByOffset").and_then(|v| v.as_array()) {
                ia.match_by_offset = mo.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }
            true
        }
        "irAlignmentResponse" => {
            let ia = &mut state.ext.ir_alignment;
            if let Some(f) = m.get("frequencies").and_then(|v| v.as_array()) {
                ia.summed_freqs = f.iter().filter_map(|x| x.as_f64()).collect();
            }
            if let Some(s) = m.get("summedDb").and_then(|v| v.as_array()) {
                ia.summed_db = s.iter().filter_map(|x| x.as_f64()).collect();
            }
            if let Some(u) = m.get("unrelatedDb").and_then(|v| v.as_array()) {
                ia.unrelated_db = u.iter().filter_map(|x| x.as_f64()).collect();
            }
            true
        }
        "simpleCabIrMatch" => {
            if let Some(err) = m.get("error").and_then(|v| v.as_str()) {
                state.toast = Some(format!("IR match failed: {err}"));
            } else if let Some(rms) = m.get("rmsErrorDb").and_then(|v| v.as_f64()) {
                state.toast = Some(format!("Matched Simple Cab to IR (RMS error {rms:.1} dB)"));
            }
            true
        }
        // ── Tuner ────────────────────────────────────────────────────────
        "tunerStarted" => {
            state.ext.tuner.active = true;
            if let Some(rf) = m.get("referenceFrequency").and_then(|v| v.as_f64()) {
                state.ext.tuner.reference_hz = rf;
            }
            if let Some(lm) = m.get("liveMode").and_then(|v| v.as_bool()) {
                state.ext.tuner.live_mode = lm;
            }
            true
        }
        "tunerStopped" => {
            state.ext.tuner.active = false;
            state.ext.tuner.detected = false;
            true
        }
        "tunerLiveModeChanged" => {
            if let Some(lm) = m.get("liveMode").and_then(|v| v.as_bool()) {
                state.ext.tuner.live_mode = lm;
            }
            true
        }
        "tunerReferenceChanged" => {
            if let Some(rf) = m.get("referenceFrequency").and_then(|v| v.as_f64()) {
                state.ext.tuner.reference_hz = rf;
            }
            true
        }
        "tunerUpdate" => {
            let raw_cents = m.get("centOffset").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let detected = m.get("detected").and_then(|v| v.as_bool()).unwrap_or(false);
            if detected {
                state.ext.tuner_cent_history.push(raw_cents);
                if state.ext.tuner_cent_history.len() > 6 {
                    state.ext.tuner_cent_history.remove(0);
                }
            } else {
                state.ext.tuner_cent_history.clear();
            }
            let smooth_cents = if state.ext.tuner_cent_history.is_empty() {
                raw_cents
            } else {
                state.ext.tuner_cent_history.iter().sum::<f64>() / state.ext.tuner_cent_history.len() as f64
            };
            let t = &mut state.ext.tuner;
            t.detected = detected;
            t.note_name = m.get("noteName").and_then(|v| v.as_str()).unwrap_or("--").to_string();
            t.octave = m.get("octave").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            t.frequency = m.get("frequency").and_then(|v| v.as_f64()).unwrap_or(0.0);
            t.cent_offset = smooth_cents;
            t.confidence = m.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);
            t.level_db = m.get("levelDb").and_then(|v| v.as_f64()).unwrap_or(-120.0);
            if let Some(ch) = m.get("chroma").and_then(|v| v.as_array()) {
                t.chroma = ch.iter().filter_map(|x| x.as_f64()).collect();
            }
            if let Some(h) = m.get("heard").and_then(|v| v.as_object()) {
                t.heard_key = h
                    .get("key")
                    .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
                    .unwrap_or("")
                    .to_string();
                t.heard_chord = h
                    .get("chord")
                    .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
                    .unwrap_or("")
                    .to_string();
                if let Some(rec) = h.get("recent").and_then(|v| v.as_array()) {
                    t.heard_recent = rec
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("name").and_then(|n| n.as_str()))
                                .map(String::from)
                        })
                        .collect();
                }
            }
            true
        }
        // ── Metronome ────────────────────────────────────────────────────
        "metronomeBeat" => {
            state.ext.metronome.current_beat = m.get("beatIndex").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            true
        }
        // ── Input Levelling & Input Mode ─────────────────────────────────
        "inputLevelling" | "inputLevellingState" => {
            let il = &mut state.ext.input_levelling;
            il.active_id = m.get("activeId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            il.training_active = m.get("trainingActive").and_then(|v| v.as_bool()).unwrap_or(false);
            il.target_peak_dbfs = m.get("targetPeakDbfs").and_then(|v| v.as_f64()).unwrap_or(-12.0);
            if let Some(arr) = m.get("profiles").and_then(|v| v.as_array()) {
                il.profiles = arr
                    .iter()
                    .filter_map(|p| {
                        Some(InputLevellingProfile {
                            id: p.get("id").and_then(|x| x.as_str())?.to_string(),
                            name: p.get("name").and_then(|x| x.as_str()).unwrap_or("Profile").to_string(),
                            description: p.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            trim_db: p
                                .get("gainDb")
                                .or_else(|| p.get("trimDb"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0),
                        })
                    })
                    .collect();
            }
            true
        }
        "inputLevellingSaved" => {
            let ok = m.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            if ok {
                state.toast = Some("Input levelling profile saved".to_string());
                state.ext.input_levelling.training_active = false;
            } else {
                let msg = m
                    .get("message")
                    .or_else(|| m.get("error"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Could not save input profile");
                state.toast = Some(msg.to_string());
            }
            true
        }
        "inputLevellingTraining" => {
            let il = &mut state.ext.input_levelling;
            il.training_active = m.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
            il.live_peak_dbfs = m.get("livePeakDbfs").and_then(|v| v.as_f64()).unwrap_or(-120.0);
            il.captured_peak_dbfs = m.get("capturedPeakDbfs").and_then(|v| v.as_f64()).unwrap_or(-120.0);
            il.recommended_trim_db = m.get("recommendedTrimDb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            il.clipped = m.get("clipped").and_then(|v| v.as_bool()).unwrap_or(false);
            true
        }
        "inputModeChanged" => {
            let im = &mut state.ext.input_mode;
            im.mode = m.get("mode").and_then(|v| v.as_str()).unwrap_or("mono1").to_string();
            im.effective_mode = m.get("effectiveMode").and_then(|v| v.as_str()).unwrap_or(&im.mode).to_string();
            im.host_controlled = m.get("hostControlled").and_then(|v| v.as_bool()).unwrap_or(false);
            im.input_channels = m.get("inputChannels").and_then(|v| v.as_i64()).unwrap_or(2) as i32;
            im.output_channels = m.get("outputChannels").and_then(|v| v.as_i64()).unwrap_or(2) as i32;
            true
        }
        // ── Looper ───────────────────────────────────────────────────────
        "looperState" => {
            let l = &mut state.ext.looper;
            l.available = m.get("available").and_then(|v| v.as_bool()).unwrap_or(true);
            l.enabled = m.get("enabled").and_then(|v| v.as_bool()).unwrap_or(l.enabled);
            l.state = m.get("state").and_then(|v| v.as_str()).unwrap_or("empty").to_string();
            l.playing = m.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
            l.position_sec = m.get("positionSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.length_sec = m.get("lengthSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.can_undo = m.get("canUndo").and_then(|v| v.as_bool()).unwrap_or(false);
            l.can_redo = m.get("canRedo").and_then(|v| v.as_bool()).unwrap_or(false);
            l.layer_count = m.get("layerCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            l.memory_mb = m.get("memoryMb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.tempo_locked = m.get("tempoLocked").and_then(|v| v.as_bool()).unwrap_or(false);
            l.click = m.get("click").and_then(|v| v.as_bool()).unwrap_or(l.click);
            if let Some(b) = m.get("bars").and_then(|v| v.as_i64()) {
                l.bars = b as i32;
            }
            if let Some(bi) = m.get("barIndex").and_then(|v| v.as_i64()) {
                l.bar_index = bi as i32;
            }
            l.count_in_beats_left = m.get("countInBeatsLeft").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            l.project_id = m.get("projectId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(t) = m.get("projectTitle").and_then(|v| v.as_str()) {
                if !t.is_empty() {
                    l.project_title = t.to_string();
                }
            }
            l.dirty = m.get("dirty").and_then(|v| v.as_bool()).unwrap_or(false);
            l.recoverable = m.get("recoverable").and_then(|v| v.as_bool()).unwrap_or(false);
            l.notice = m.get("notice").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(s) = m.get("settings").and_then(|v| v.as_object()) {
                if let Some(v) = s.get("start").and_then(|x| x.as_str()) { l.start_mode = v.to_string(); }
                if let Some(v) = s.get("length").and_then(|x| x.as_str()) { l.length_mode = v.to_string(); }
                if let Some(v) = s.get("afterRecord").and_then(|x| x.as_str()) { l.after_record = v.to_string(); }
                if let Some(v) = s.get("level").and_then(|x| x.as_f64()) { l.level = v; }
                if let Some(v) = s.get("bars").and_then(|x| x.as_i64()) { l.bars = v as i32; }
                if let Some(v) = s.get("countInBars").and_then(|x| x.as_i64()) { l.count_in_bars = v as i32; }
                if let Some(v) = s.get("clickWhileRecording").and_then(|x| x.as_bool()) { l.click_while_recording = v; }
                if let Some(v) = s.get("armThresholdDb").and_then(|x| x.as_f64()) { l.arm_threshold_db = v; }
                if let Some(v) = s.get("alignOffsetMs").and_then(|x| x.as_f64()) { l.align_offset_ms = v; }
            }
            true
        }
        "looperLayers" => {
            if let Some(arr) = m.get("layers").and_then(|v| v.as_array()) {
                let prev_peaks: std::collections::HashMap<String, Vec<f32>> = state
                    .ext
                    .looper
                    .layers
                    .iter()
                    .map(|l| (l.id.clone(), l.peaks.clone()))
                    .collect();
                state.ext.looper.layers = arr
                    .iter()
                    .filter_map(|lv| {
                        let id = lv.get("id").or_else(|| lv.get("layerId")).and_then(|x| x.as_str())?.to_string();
                        Some(LooperLayer {
                            peaks: prev_peaks.get(&id).cloned().unwrap_or_default(),
                            id,
                            title: lv.get("title").and_then(|x| x.as_str()).unwrap_or("Layer").to_string(),
                            level: lv.get("level").and_then(|x| x.as_f64()).unwrap_or(1.0),
                            balance: lv.get("balance").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            muted: lv.get("muted").and_then(|x| x.as_bool()).unwrap_or(false),
                            solo: lv.get("solo").and_then(|x| x.as_bool()).unwrap_or(false),
                            preset_name: lv
                                .get("tone")
                                .and_then(|t| t.get("presetName"))
                                .or_else(|| lv.get("presetName"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            has_original: lv
                                .get("canRevert")
                                .or_else(|| lv.get("hasOriginal"))
                                .and_then(|x| x.as_bool())
                                .unwrap_or(false),
                        })
                    })
                    .collect();
            }
            true
        }
        "looperWaveforms" => {
            if let Some(obj) = m.get("layers").and_then(|v| v.as_object()) {
                for layer in &mut state.ext.looper.layers {
                    if let Some(w) = obj.get(&layer.id) {
                        if let Some(p) = w.get("peaksL").and_then(|v| v.as_array()) {
                            layer.peaks = p.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                        }
                    }
                }
            }
            true
        }
        "looperProjects" => {
            if let Some(arr) = m.get("projects").and_then(|v| v.as_array()) {
                state.ext.looper.projects = arr
                    .iter()
                    .filter_map(|p| {
                        Some(LooperProjectSummary {
                            id: p.get("id").and_then(|x| x.as_str())?.to_string(),
                            title: p.get("title").and_then(|x| x.as_str()).unwrap_or("Loop").to_string(),
                            layer_count: p.get("layerCount").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                            length_sec: p.get("lengthSec").and_then(|x| x.as_f64()).unwrap_or(0.0),
                        })
                    })
                    .collect();
            }
            true
        }
        // ── Practice Tool ────────────────────────────────────────────────
        "practiceToolFileLoaded" => {
            let p = &mut state.ext.practice;
            p.file_path = m.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.title = m.get("title").and_then(|v| v.as_str()).unwrap_or("Audio Track").to_string();
            p.duration_sec = m.get("durationSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            p.position_sec = 0.0;
            if let Some(wl) = m
                .get("waveformPeaksL")
                .or_else(|| m.get("waveformPeaks"))
                .and_then(|v| v.as_array())
            {
                let left: Vec<f32> = wl.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                if let Some(wr) = m.get("waveformPeaksR").and_then(|v| v.as_array()) {
                    let right: Vec<f32> = wr.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
                    p.waveform_peaks = left
                        .iter()
                        .enumerate()
                        .map(|(i, &lv)| right.get(i).map(|&rv| lv.max(rv)).unwrap_or(lv))
                        .collect();
                } else {
                    p.waveform_peaks = left;
                }
            }
            true
        }
        "practiceToolTransportState" => {
            let p = &mut state.ext.practice;
            p.transport = m.get("state").and_then(|v| v.as_str()).unwrap_or("stopped").to_string();
            p.position_sec = m.get("positionSec").and_then(|v| v.as_f64()).unwrap_or(p.position_sec);
            true
        }
        "practiceToolPlaybackEnded" => {
            state.ext.practice.transport = "stopped".to_string();
            state.ext.practice.position_sec = 0.0;
            true
        }
        "practiceToolStemsState" => {
            let p = &mut state.ext.practice;
            p.stems_available = m.get("engineAvailable").and_then(|v| v.as_bool()).unwrap_or(true);
            p.stems_status = m.get("status").and_then(|v| v.as_str()).unwrap_or("idle").to_string();
            p.stems_progress = m.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0);
            p.stems_stage = m.get("stage").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.stems_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(arr) = m.get("stems").and_then(|v| v.as_array()) {
                for sv in arr {
                    let sid = sv
                        .get("id")
                        .or_else(|| sv.get("label"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("");
                    if let Some(st) = p.stems.iter_mut().find(|s| s.name.eq_ignore_ascii_case(sid)) {
                        st.gain = sv.get("gain").and_then(|x| x.as_f64()).unwrap_or(st.gain);
                        st.muted = sv.get("muted").and_then(|x| x.as_bool()).unwrap_or(st.muted);
                        st.solo = sv.get("solo").and_then(|x| x.as_bool()).unwrap_or(st.solo);
                    }
                }
            } else if let Some(stems) = m.get("stems").and_then(|v| v.as_object()) {
                for st in &mut p.stems {
                    let key = st.name.to_lowercase();
                    if let Some(sv) = stems.get(&key).or_else(|| stems.get(&st.name)) {
                        st.gain = sv.get("gain").and_then(|x| x.as_f64()).unwrap_or(st.gain);
                        st.muted = sv.get("muted").and_then(|x| x.as_bool()).unwrap_or(st.muted);
                        st.solo = sv.get("solo").and_then(|x| x.as_bool()).unwrap_or(st.solo);
                    }
                }
            }
            true
        }
        "practiceToolSmartMetronomeState" => {
            let sm = &mut state.ext.practice.smart_metro;
            sm.enabled = m.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            sm.valid = m.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
            sm.bpm = m.get("bpm").and_then(|v| v.as_f64()).unwrap_or(120.0);
            sm.effective_bpm = m.get("effectiveBpm").and_then(|v| v.as_f64()).unwrap_or(sm.bpm);
            sm.time_sig_num = m.get("timeSigNum").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            sm.time_sig_den = m.get("timeSigDen").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            sm.offset_sec = m.get("offsetSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            sm.confidence = m.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);
            true
        }
        "practiceToolTabLoaded" => {
            state.ext.practice.tab_file_name = m.get("fileName").and_then(|v| v.as_str()).unwrap_or("Tab").to_string();
            true
        }
        // ── Riff Library & Capture ───────────────────────────────────────
        "riffLibraryState" | "riffSaved" | "riffUpdated" => {
            if let Some(lib) = m.get("library").and_then(|v| v.as_object()) {
                apply_riff_library_obj(lib, &mut state.ext.riffs);
            }
            true
        }
        "riffCaptureArmed" => {
            state.ext.riffs.capture.armed = true;
            state.ext.riffs.capture.active = false;
            true
        }
        "riffCaptureStarted" => {
            state.ext.riffs.capture.armed = false;
            state.ext.riffs.capture.active = true;
            state.ext.riffs.capture.take_id = m.get("takeId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            true
        }
        "riffCaptureProgress" => {
            if let Some(w) = m.get("waveformPeaks").and_then(|v| v.as_array()) {
                state.ext.riffs.capture.waveform_peaks = w.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }
            true
        }
        "riffCaptureStopped" => {
            let c = &mut state.ext.riffs.capture;
            c.armed = false;
            c.active = false;
            c.has_audio = m.get("hasAudio").and_then(|v| v.as_bool()).unwrap_or(true);
            if let Some(tid) = m.get("takeId").and_then(|v| v.as_str()) {
                c.take_id = tid.to_string();
            }
            if let Some(w) = m.get("waveformPeaks").and_then(|v| v.as_array()) {
                c.waveform_peaks = w.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }
            true
        }
        "riffCaptureCanceled" => {
            state.ext.riffs.capture.armed = false;
            state.ext.riffs.capture.active = false;
            true
        }
        // ── Scale Guide ──────────────────────────────────────────────────
        "scaleGuideCatalog" => {
            let sg = &mut state.ext.scale_guide;
            sg.loaded = true;
            if let Some(keys) = m.get("keys").and_then(|v| v.as_array()) {
                let parsed: Vec<String> = keys
                    .iter()
                    .filter_map(|k| k.as_str().or_else(|| k.get("id").and_then(|x| x.as_str())).map(String::from))
                    .collect();
                if !parsed.is_empty() { sg.keys = parsed; }
            }
            let parse_pairs = |key: &str| -> Vec<(String, String)> {
                m.get(key)
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|it| {
                                let id = it.get("id").or_else(|| it.get("key")).and_then(|x| x.as_str())?.to_string();
                                let name = it.get("name").or_else(|| it.get("label")).and_then(|x| x.as_str()).unwrap_or(&id).to_string();
                                Some((id, name))
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let sc = parse_pairs("scales");
            if !sc.is_empty() { sg.scales = sc; }
            let ch = parse_pairs("chords");
            if !ch.is_empty() { sg.chords = ch; }
            let pr = parse_pairs("progressions");
            if !pr.is_empty() { sg.progressions = pr; }
            let tu = parse_pairs("tunings");
            if !tu.is_empty() { sg.tunings = tu; }
            true
        }
        "scaleGuideView" => {
            if let Some(view) = m.get("view").and_then(|v| v.as_object()) {
                let mut open_midis: Vec<i32> = Vec::new();
                if let Some(strings) = view.get("strings").and_then(|v| v.as_array()) {
                    let labels: Vec<String> = strings
                        .iter()
                        .filter_map(|s| s.get("name").or_else(|| s.get("label")).and_then(|x| x.as_str()).map(String::from))
                        .collect();
                    open_midis = strings
                        .iter()
                        .map(|s| s.get("openMidi").and_then(|x| x.as_i64()).unwrap_or(40) as i32)
                        .collect();
                    if !labels.is_empty() {
                        state.ext.scale_guide.string_labels = labels;
                    }
                    if !open_midis.is_empty() {
                        state.ext.scale_open_midis = open_midis.clone();
                    }
                }
                let midis = if !open_midis.is_empty() {
                    open_midis
                } else {
                    state.ext.scale_open_midis.clone()
                };
                let sg = &mut state.ext.scale_guide;
                if let Some(dots) = view.get("dots").or_else(|| view.get("notes")).and_then(|v| v.as_array()) {
                    sg.dots = dots
                        .iter()
                        .map(|d| {
                            let st = d.get("string").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                            let fr = d.get("fret").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                            let midi = d
                                .get("midi")
                                .and_then(|x| x.as_i64())
                                .map(|m| m as i32)
                                .unwrap_or_else(|| {
                                    midis.get(st.max(0) as usize).copied().unwrap_or(40) + fr
                                });
                            let degree = d
                                .get("degree")
                                .and_then(|x| {
                                    x.as_str()
                                        .map(String::from)
                                        .or_else(|| x.as_i64().map(|n| n.to_string()))
                                })
                                .unwrap_or_default();
                            ScaleGuideDot {
                                string: st,
                                fret: fr,
                                midi,
                                note: d.get("note").or_else(|| d.get("name")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                interval: d.get("interval").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                degree,
                                is_root: d.get("root").or_else(|| d.get("isRoot")).and_then(|x| x.as_bool()).unwrap_or(false),
                                is_chord_tone: d.get("chordTone").or_else(|| d.get("isChordTone")).and_then(|x| x.as_bool()).unwrap_or(false),
                                finger: d.get("finger").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                order: d.get("order").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                            }
                        })
                        .collect();
                }
                if let Some(sn) = view.get("tones").or_else(|| view.get("scaleNotes")).and_then(|v| v.as_array()) {
                    sg.scale_notes = sn
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("name").and_then(|n| n.as_str()))
                                .map(String::from)
                        })
                        .collect();
                }
                if let Some(dc) = view
                    .get("scale")
                    .and_then(|s| s.get("diatonic"))
                    .or_else(|| view.get("diatonicChords"))
                    .and_then(|v| v.as_array())
                {
                    sg.diatonic_chords = dc
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("symbol").and_then(|s| s.as_str()))
                                .or_else(|| x.get("name").and_then(|s| s.as_str()))
                                .map(String::from)
                        })
                        .collect();
                }
                if let Some(sum) = view
                    .get("summary")
                    .or_else(|| view.get("scale").and_then(|s| s.get("formula")))
                    .or_else(|| view.get("chord").and_then(|s| s.get("formula")))
                    .or_else(|| view.get("arpeggio").and_then(|s| s.get("advice")))
                    .or_else(|| view.get("title"))
                    .and_then(|v| v.as_str())
                {
                    sg.summary_text = sum.to_string();
                }
            }
            true
        }
        // ── Setlists ─────────────────────────────────────────────────────
        "setlists" => {
            let sl = &mut state.ext.setlists;
            if let Some(id) = m.get("activeSetlistId").and_then(|v| v.as_str()) {
                sl.active_setlist_id = id.to_string();
            }
            if let Some(ci) = m.get("cursorIndex").and_then(|v| v.as_i64()) {
                sl.cursor_index = ci as i32;
            }
            if let Some(arr) = m.get("setlists").and_then(|v| v.as_array()) {
                sl.banks = arr
                    .iter()
                    .filter_map(|b| {
                        let id = b.get("id").and_then(|x| x.as_str())?.to_string();
                        let name = b.get("name").and_then(|x| x.as_str()).unwrap_or("Bank").to_string();
                        let bank_number = b.get("bank").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        let slots = b
                            .get("slots")
                            .or_else(|| b.get("presetIds"))
                            .and_then(|x| x.as_array())
                            .map(|a| {
                                a.iter()
                                    .map(|s| {
                                        s.as_str()
                                            .or_else(|| s.get("presetId").and_then(|p| p.as_str()))
                                            .unwrap_or("")
                                            .to_string()
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        Some(SetlistBank {
                            id,
                            name,
                            bank_number,
                            slots,
                        })
                    })
                    .collect();
            }
            true
        }
        "setlistCursorChanged" => {
            if let Some(id) = m.get("activeSetlistId").and_then(|v| v.as_str()) {
                state.ext.setlists.active_setlist_id = id.to_string();
            }
            if let Some(ci) = m.get("cursorIndex").and_then(|v| v.as_i64()) {
                state.ext.setlists.cursor_index = ci as i32;
            }
            true
        }
        // ── Automation / MIDI ────────────────────────────────────────────
        "automation" => {
            if let Some(obj) = m.as_object() {
                apply_automation_obj(obj, &mut state.ext.automation);
            }
            true
        }
        "midiLearnCapture" => {
            state.ext.automation.midi_learn_slot_id.clear();
            let ch = m.get("channel").and_then(|v| v.as_i64()).unwrap_or(1);
            let cc = m.get("controller").and_then(|v| v.as_i64()).unwrap_or(0);
            state.toast = Some(format!("MIDI Learned: Ch {ch} CC {cc}"));
            true
        }
        "midiLog" => {
            state.ext.automation.midi_log.push(MidiLogEntry {
                midi_type: m.get("midiType").and_then(|v| v.as_str()).unwrap_or("CC").to_string(),
                channel: m.get("channel").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                data1: m.get("data1").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                data2: m.get("data2").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            });
            if state.ext.automation.midi_log.len() > 64 {
                state.ext.automation.midi_log.remove(0);
            }
            true
        }
        // ── Settings, App Info, Audio Device, OAuth, Diagnostics ─────────
        "appSettingChanged" => {
            if let Some(k) = m.get("key").and_then(|v| v.as_str()) {
                if let Some(val) = m.get("value") {
                    if val.is_null() {
                        state.ext.app_settings.remove(k);
                    } else {
                        state.ext.app_settings.insert(k.to_string(), val.clone());
                    }
                    if k == "resources.favorites" {
                        if let Some(arr) = val.as_array() {
                            state.ext.resource_favorites = arr
                                .iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect();
                        }
                    }
                }
            }
            true
        }
        "appInfo" => {
            if let Some(v) = m.get("version").and_then(|v| v.as_str()) {
                state.ext.app_info.version = v.to_string();
            }
            if let Some(v) = m.get("os").and_then(|v| v.as_str()) {
                state.ext.app_info.os = v.to_string();
            }
            if let Some(v) = m.get("cpu").and_then(|v| v.as_str()) {
                state.ext.app_info.cpu = v.to_string();
            }
            true
        }
        "audioDeviceState" => {
            state.ext.audio_device_available = m.get("available").and_then(|v| v.as_bool()).unwrap_or(false);
            state.ext.audio_device_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if let Some(st) = m.get("state").and_then(|v| v.as_object()) {
                let ad = &mut state.ext.audio_device;
                ad.known = true;
                ad.device_types = st.get("deviceTypes").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                ad.device_type = st.get("deviceType").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.separate_io = st.get("separateIO").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_devices = st.get("inputDevices").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                ad.output_devices = st.get("outputDevices").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                ad.input_device = st.get("inputDevice").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.output_device = st.get("outputDevice").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.device_open = st.get("deviceOpen").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_channels = st.get("inputChannels").and_then(|v| v.as_array()).map(|a| {
                    a.iter().map(|c| AudioChannelOption {
                        name: c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        active: c.get("active").and_then(|x| x.as_bool()).unwrap_or(false),
                    }).collect()
                }).unwrap_or_default();
                ad.output_channels = st.get("outputChannels").and_then(|v| v.as_array()).map(|a| {
                    a.iter().map(|c| AudioChannelOption {
                        name: c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        active: c.get("active").and_then(|x| x.as_bool()).unwrap_or(false),
                    }).collect()
                }).unwrap_or_default();
                ad.sample_rates = st.get("sampleRates").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
                ad.buffer_sizes = st.get("bufferSizes").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect()).unwrap_or_default();
                ad.sample_rate = st.get("sampleRate").and_then(|v| v.as_f64()).unwrap_or(0.0);
                ad.buffer_size = st.get("bufferSize").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.input_latency = st.get("inputLatency").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.output_latency = st.get("outputLatency").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.has_control_panel = st.get("hasControlPanel").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.can_mute_input = st.get("canMuteInput").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_muted = st.get("inputMuted").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.feedback_risk = st.get("feedbackRisk").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_permission = st.get("inputPermission").and_then(|v| v.as_str()).unwrap_or("granted").to_string();
                ad.midi_inputs = st.get("midiInputs").and_then(|v| v.as_array()).map(|a| {
                    a.iter().map(|mi| MidiInputOption {
                        identifier: mi.get("identifier").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        name: mi.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        enabled: mi.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                    }).collect()
                }).unwrap_or_default();
                ad.midi_outputs = st.get("midiOutputs").and_then(|v| v.as_array()).map(|a| {
                    a.iter().map(|mo| MidiOutputOption {
                        identifier: mo.get("identifier").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        name: mo.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    }).collect()
                }).unwrap_or_default();
                ad.midi_output = st.get("midiOutput").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.show_midi_output = st.get("showMidiOutput").and_then(|v| v.as_bool()).unwrap_or(false);
            }
            true
        }
        "audioDeviceLevels" => {
            state.ext.audio_device.input_level_db = m.get("input").and_then(|v| v.as_f64()).unwrap_or(-60.0);
            state.ext.audio_device.xruns = m.get("xruns").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            true
        }
        "hostedPluginResourceLoadCompleted" => {
            if let Some(nid) = m.get("nodeId").and_then(|v| v.as_str()) {
                if state.ext.hosted_plugin_loading_node == nid {
                    state.ext.hosted_plugin_loading_node.clear();
                }
                state.ext.hosted_plugin_errors.remove(nid);
            }
            true
        }
        "hostedPluginResourceLoadFailed" => {
            let nid = m.get("nodeId").and_then(|v| v.as_str()).unwrap_or("");
            let msg = m.get("message").and_then(|v| v.as_str()).unwrap_or("Failed to load plugin");
            if state.ext.hosted_plugin_loading_node == nid {
                state.ext.hosted_plugin_loading_node.clear();
            }
            if !nid.is_empty() {
                state.ext.hosted_plugin_errors.insert(nid.to_string(), msg.to_string());
            }
            state.toast = Some(msg.to_string());
            true
        }
        "resourceFolderPicked" => {
            if m.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
                if let Some(path) = m.get("path").and_then(|v| v.as_str()) {
                    if !path.is_empty() && !state.ext.watch_folders.iter().any(|p| p == path) {
                        state.ext.watch_folders.push(path.to_string());
                        state.toast = Some(format!("Added folder: {path}"));
                    }
                }
            }
            true
        }
        "presetExportSaved" | "libraryExportSaved" => {
            let path = m.get("path").and_then(|v| v.as_str()).unwrap_or("Archive");
            state.toast = Some(format!("Exported: {path}"));
            true
        }
        "presetExportFailed" | "libraryExportFailed" | "presetArchivesInstallFailed" => {
            let msg = m.get("message").and_then(|v| v.as_str()).unwrap_or("Operation failed");
            state.toast = Some(msg.to_string());
            true
        }
        "uiSettings" | "uiSettingsChanged" => {
            let obj = m.get("settings").unwrap_or(m);
            let z = obj
                .get("native")
                .and_then(|n| n.get("zoom"))
                .or_else(|| obj.get("zoom"))
                .and_then(|x| x.as_f64());
            if let Some(zoom) = z {
                state.zoom = (zoom as f32).clamp(0.5, 2.0);
                return true;
            }
            false
        }
        "signalPathTestResult" => {
            let elapsed = m.get("elapsed").and_then(|v| v.as_f64()).unwrap_or(0.0);
            state.ext.signal_test_result = format!("Signal path test passed ({elapsed:.1} ms)");
            state.toast = Some(state.ext.signal_test_result.clone());
            true
        }
        "tone3000OAuthStatus" => {
            let o = &mut state.ext.t3k_oauth;
            o.status = m.get("status").and_then(|v| v.as_str()).unwrap_or("disconnected").to_string();
            o.username = m.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string();
            o.auth_url = m.get("authUrl").and_then(|v| v.as_str()).unwrap_or("").to_string();
            o.error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();
            true
        }
        "presetArchivePreviewed" => {
            let title = m.get("title").and_then(|v| v.as_str()).unwrap_or("Community Preset");
            state.ext.previewing_community_title = title.to_string();
            state.toast = Some(format!("Previewing: {title}"));
            true
        }
        "presetArchivesInstalled" => {
            let n = m.get("presetIds").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(1);
            state.toast = Some(format!("Installed {n} preset(s)"));
            true
        }
        "resourceImported" => {
            let name = m.get("name").and_then(|v| v.as_str()).unwrap_or("Resource");
            state.toast = Some(format!("Imported {name}"));
            true
        }
        "error" => {
            state.demo_playing = false;
            if let Some(msg) = m.get("message").and_then(|v| v.as_str()) {
                state.toast = Some(msg.to_string());
            }
            true
        }
        // ── Async Bridge HTTP Responses (Tone Sharing, Tone3000, Backing Tracks) ──
        "runeHttpResponse" => handle_http_response(m, state),
        _ => false,
    }
}

fn apply_metronome_obj(metro: &serde_json::Map<String, Value>, state: &mut ClientState) {
    let mt = &mut state.ext.metronome;
    if let Some(bpm) = metro.get("bpm").and_then(|v| v.as_f64()) {
        mt.bpm = bpm;
        state.metronome_bpm = bpm;
    }
    if let Some(en) = metro.get("enabled").and_then(|v| v.as_bool()) {
        mt.enabled = en;
        state.metronome_enabled = en;
    }
    if let Some(v) = metro.get("volumeDb").and_then(|v| v.as_f64()) { mt.volume_db = v; }
    if let Some(v) = metro.get("pan").and_then(|v| v.as_f64()) { mt.pan = v; }
    if let Some(v) = metro.get("clickType").and_then(|v| v.as_str()) { mt.click_type = v.to_string(); }
    if let Some(v) = metro.get("timeSigNum").and_then(|v| v.as_i64()) { mt.time_sig_num = v as i32; }
    if let Some(v) = metro.get("timeSigDen").and_then(|v| v.as_i64()) { mt.time_sig_den = v as i32; }
    if let Some(v) = metro.get("grouping").and_then(|v| v.as_str()) { mt.grouping = v.to_string(); }
    if let Some(v) = metro.get("subdivision").and_then(|v| v.as_str()) { mt.subdivision = v.to_string(); }
    if let Some(v) = metro.get("tempoLocked").and_then(|v| v.as_bool()) { mt.tempo_locked = v; }
    if let Some(cts) = metro.get("clickTypes").and_then(|v| v.as_array()) {
        let parsed: Vec<(String, String)> = cts
            .iter()
            .filter_map(|c| {
                let id = c.get("id").and_then(|x| x.as_str())?.to_string();
                let lbl = c.get("label").or_else(|| c.get("name")).and_then(|x| x.as_str()).unwrap_or(&id).to_string();
                Some((id, lbl))
            })
            .collect();
        if !parsed.is_empty() {
            mt.click_types = parsed;
        }
    }
    // Engine sends beatPattern as a STRING ("HLLL", "HMLL", ...); also accept legacy array.
    if let Some(s) = metro.get("beatPattern").and_then(|v| v.as_str()) {
        let pat: Vec<String> = s
            .chars()
            .map(|c| match c.to_ascii_uppercase() {
                'H' | 'A' => "accent".to_string(),
                'M' => "medium".to_string(),
                'S' | '.' | '-' => "silent".to_string(),
                _ => "normal".to_string(),
            })
            .collect();
        if !pat.is_empty() {
            mt.beat_pattern = pat;
        }
    } else if let Some(arr) = metro.get("beatPattern").and_then(|v| v.as_array()) {
        let pat: Vec<String> = arr.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        if !pat.is_empty() {
            mt.beat_pattern = pat;
        }
    }
}

fn apply_riff_library_obj(lib: &serde_json::Map<String, Value>, out: &mut RiffLibraryState) {
    if let Some(p) = lib.get("path").and_then(|v| v.as_str()) {
        out.storage_path = p.to_string();
    }
    if let Some(arr) = lib.get("riffs").and_then(|v| v.as_array()) {
        out.riffs = arr
            .iter()
            .filter_map(|rv| {
                let id = rv.get("id").and_then(|x| x.as_str())?.to_string();
                let preferred_take_id = rv.get("preferredTakeId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let takes: Vec<RiffTake> = rv
                    .get("takes")
                    .and_then(|x| x.as_array())
                    .map(|ta| {
                        ta.iter()
                            .filter_map(|tv| {
                                let tid = tv.get("id").and_then(|x| x.as_str())?.to_string();
                                Some(RiffTake {
                                    id: tid,
                                    tempo_bpm: tv.get("tempoBpm").and_then(|x| x.as_f64()).unwrap_or(120.0),
                                    time_sig_num: tv.get("timeSigNum").and_then(|x| x.as_i64()).unwrap_or(4) as i32,
                                    time_sig_den: tv.get("timeSigDen").and_then(|x| x.as_i64()).unwrap_or(4) as i32,
                                    duration_sec: tv.get("durationSec").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                    preset_id: tv.get("presetId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                    preset_name: tv.get("presetName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                    trim_start_ratio: tv.get("trimStartRatio").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                    trim_end_ratio: tv.get("trimEndRatio").and_then(|x| x.as_f64()).unwrap_or(1.0),
                                    waveform_peaks: tv
                                        .get("waveformPeaks")
                                        .and_then(|x| x.as_array())
                                        .map(|a| a.iter().filter_map(|f| f.as_f64().map(|v| v as f32)).collect())
                                        .unwrap_or_default(),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let primary_take = takes
                    .iter()
                    .find(|t| !preferred_take_id.is_empty() && t.id == preferred_take_id)
                    .or_else(|| takes.first());
                let take_id = primary_take
                    .map(|t| t.id.clone())
                    .or_else(|| rv.get("takeId").or_else(|| rv.get("latestTakeId")).and_then(|x| x.as_str()).map(String::from))
                    .unwrap_or_else(|| id.clone());
                let tempo_bpm = primary_take
                    .map(|t| t.tempo_bpm)
                    .unwrap_or_else(|| rv.get("tempoBpm").and_then(|x| x.as_f64()).unwrap_or(120.0));
                let time_sig_num = primary_take
                    .map(|t| t.time_sig_num)
                    .unwrap_or_else(|| rv.get("timeSigNum").and_then(|x| x.as_i64()).unwrap_or(4) as i32);
                let time_sig_den = primary_take
                    .map(|t| t.time_sig_den)
                    .unwrap_or_else(|| rv.get("timeSigDen").and_then(|x| x.as_i64()).unwrap_or(4) as i32);
                let duration_sec = primary_take
                    .map(|t| t.duration_sec)
                    .unwrap_or_else(|| rv.get("durationSec").and_then(|x| x.as_f64()).unwrap_or(0.0));
                let preset_id = primary_take
                    .map(|t| t.preset_id.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| rv.get("presetId").and_then(|x| x.as_str()).unwrap_or("").to_string());
                let waveform_peaks = primary_take
                    .map(|t| t.waveform_peaks.clone())
                    .filter(|w| !w.is_empty())
                    .unwrap_or_else(|| {
                        rv.get("waveformPeaks")
                            .and_then(|x| x.as_array())
                            .map(|a| a.iter().filter_map(|f| f.as_f64().map(|v| v as f32)).collect())
                            .unwrap_or_default()
                    });
                Some(RiffItem {
                    id,
                    take_id,
                    preferred_take_id,
                    takes,
                    title: rv.get("title").and_then(|x| x.as_str()).unwrap_or("Untitled Riff").to_string(),
                    favorite: rv.get("favorite").and_then(|x| x.as_bool()).unwrap_or(false),
                    used: rv.get("used").and_then(|x| x.as_bool()).unwrap_or(false),
                    song_title: rv.get("songTitle").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    notes: rv.get("notes").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    tags: rv
                        .get("tags")
                        .and_then(|x| x.as_array())
                        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                        .unwrap_or_default(),
                    tempo_bpm,
                    time_sig_num,
                    time_sig_den,
                    preset_id,
                    duration_sec,
                    waveform_peaks,
                })
            })
            .collect();
    }
}

fn apply_automation_obj(obj: &serde_json::Map<String, Value>, out: &mut AutomationState) {
    if let Some(kl) = obj.get("keyLearnSlotId").and_then(|v| v.as_str()) {
        out.key_learn_slot_id = kl.to_string();
    }
    if let Some(arr) = obj.get("slots").and_then(|v| v.as_array()) {
        out.slots = arr
            .iter()
            .filter_map(|sv| {
                let slot_id = sv.get("slotId").or_else(|| sv.get("id")).and_then(|x| x.as_str())?.to_string();
                let midi_desc = sv
                    .get("midiMap")
                    .and_then(|m| m.as_object())
                    .map(|m| {
                        let ch = m.get("channel").and_then(|x| x.as_i64()).unwrap_or(1);
                        let cc = m.get("controller").and_then(|x| x.as_i64()).unwrap_or(0);
                        let ev = match m.get("eventType") {
                            Some(Value::String(s)) => s.as_str(),
                            Some(Value::Number(n)) => match n.as_i64().unwrap_or(0) {
                                1 => "Note",
                                2 => "PC",
                                3 => "PB",
                                _ => "CC",
                            },
                            _ => "CC",
                        };
                        format!("Ch {ch} {ev} {cc}")
                    })
                    .unwrap_or_default();
                let key_desc = sv
                    .get("keyMap")
                    .and_then(|k| k.as_array())
                    .and_then(|a| a.first())
                    .and_then(|k| k.get("key").and_then(|x| x.as_str()))
                    .unwrap_or("")
                    .to_string();
                Some(AutomationSlot {
                    slot_id,
                    label: sv.get("label").and_then(|x| x.as_str()).unwrap_or("Slot").to_string(),
                    address: sv.get("address").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    preset_id: sv.get("presetId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    midi_desc,
                    key_desc,
                    value: sv.get("value").and_then(|x| x.as_f64()).unwrap_or(0.0),
                })
            })
            .collect();
    }
}

fn handle_http_response(m: &Value, state: &mut ClientState) -> bool {
    let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
    let status = m.get("status").and_then(|v| v.as_i64()).unwrap_or(0);
    let err = m.get("error").and_then(|v| v.as_str()).unwrap_or("");
    let body_text = m.get("bodyText").and_then(|v| v.as_str()).unwrap_or("");

    if req_id.starts_with("community:") {
        state.ext.community_loading = false;
        if status < 200 || status >= 300 {
            state.ext.community_error = if !err.is_empty() {
                err.to_string()
            } else {
                format!("HTTP {status}")
            };
            return true;
        }
        state.ext.community_error.clear();
        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let data = val.get("data").unwrap_or(&val);
            let arr = data
                .get("items")
                .or_else(|| data.get("packs"))
                .or_else(|| val.get("items"))
                .or_else(|| val.get("packs"))
                .and_then(|v| v.as_array())
                .or_else(|| data.as_array())
                .or_else(|| val.as_array());
            if let Some(items) = arr {
                state.ext.community_items = items
                    .iter()
                    .filter_map(|it| {
                        let id = it.get("id").and_then(|x| x.as_str())?.to_string();
                        let kind = if req_id.contains("packs") || it.get("itemCount").is_some() {
                            "pack"
                        } else {
                            "preset"
                        };
                        Some(CommunityItem {
                            id,
                            kind: kind.to_string(),
                            title: it.get("title").or_else(|| it.get("name")).and_then(|x| x.as_str()).unwrap_or("Untitled").to_string(),
                            description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            creator_name: it
                                .get("creatorDisplayName")
                                .or_else(|| it.get("creatorName"))
                                .or_else(|| it.get("author"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("Community")
                                .to_string(),
                            creator_handle: it
                                .get("creatorProfileHandle")
                                .or_else(|| it.get("creatorHandle"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            downloads: it
                                .get("downloadCount")
                                .or_else(|| it.get("downloadsCount"))
                                .or_else(|| it.get("downloads"))
                                .and_then(|x| x.as_i64())
                                .unwrap_or(0),
                            tags: it
                                .get("tags")
                                .and_then(|x| x.as_array())
                                .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                                .unwrap_or_default(),
                            thumbnail_url: it.get("thumbnailUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            archive_url: it.get("archiveUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            installed: false,
                            preset_count: it.get("itemCount").and_then(|x| x.as_u64()).unwrap_or(1) as usize,
                        })
                    })
                    .collect();
            }
        }
        return true;
    }

    if let Some(tone_id) = req_id.strip_prefix("t3k-models:") {
        if status >= 200 && status < 300 {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let arr = val
                    .get("data")
                    .or_else(|| val.get("models"))
                    .and_then(|v| v.as_array())
                    .or_else(|| val.as_array());
                if let Some(ma) = arr {
                    let parsed: Vec<Tone3000Model> = ma
                        .iter()
                        .filter_map(|mv| {
                            let mid = mv.get("id").and_then(|x| x.as_str().map(String::from).or_else(|| x.as_i64().map(|n| n.to_string())))?;
                            Some(Tone3000Model {
                                id: mid,
                                name: mv.get("name").and_then(|x| x.as_str()).unwrap_or("Model").to_string(),
                                download_url: mv.get("model_url").or_else(|| mv.get("url")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                size_label: mv.get("size").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                architecture: mv.get("architecture").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            })
                        })
                        .collect();
                    if let Some(sel) = &mut state.ext.t3k_selected_tone {
                        if sel.id == tone_id {
                            for m in parsed {
                                if !sel.models.iter().any(|e| e.id == m.id) {
                                    sel.models.push(m);
                                }
                            }
                        }
                    }
                }
            }
        }
        return true;
    }

    if req_id.starts_with("t3k:") {
        state.ext.t3k_loading = false;
        if status < 200 || status >= 300 {
            state.ext.t3k_error = if !err.is_empty() {
                err.to_string()
            } else {
                format!("HTTP {status}")
            };
            return true;
        }
        state.ext.t3k_error.clear();
        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            if let Some(tp) = val.get("total_pages").and_then(|v| v.as_i64()) {
                state.ext.t3k_total_pages = (tp as i32).max(1);
            }
            let arr = val
                .get("data")
                .or_else(|| val.get("tones"))
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());
            if let Some(items) = arr {
                state.ext.t3k_tones = items
                    .iter()
                    .filter_map(|it| {
                        let id = it
                            .get("id")
                            .and_then(|x| x.as_str().map(String::from).or_else(|| x.as_i64().map(|n| n.to_string())))?;
                        let models = it
                            .get("models")
                            .and_then(|x| x.as_array())
                            .map(|ma| {
                                ma.iter()
                                    .filter_map(|mv| {
                                        let mid = mv.get("id").and_then(|x| x.as_str().map(String::from).or_else(|| x.as_i64().map(|n| n.to_string())))?;
                                        Some(Tone3000Model {
                                            id: mid,
                                            name: mv.get("name").and_then(|x| x.as_str()).unwrap_or("Model").to_string(),
                                            download_url: mv.get("model_url").or_else(|| mv.get("url")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                            size_label: mv.get("size").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                            architecture: mv.get("architecture").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        Some(Tone3000Tone {
                            id,
                            title: it.get("title").or_else(|| it.get("name")).and_then(|x| x.as_str()).unwrap_or("Tone").to_string(),
                            creator: it
                                .get("user")
                                .and_then(|u| u.get("username"))
                                .or_else(|| it.get("creator"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("Tone3000")
                                .to_string(),
                            gear: it.get("gear").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            category: it.get("category").and_then(|x| x.as_str()).unwrap_or("amp").to_string(),
                            downloads: it.get("downloads_count").or_else(|| it.get("downloads")).and_then(|x| x.as_i64()).unwrap_or(0),
                            favorites: it.get("favorites_count").or_else(|| it.get("favorites")).and_then(|x| x.as_i64()).unwrap_or(0),
                            thumbnail_url: it
                                .get("images")
                                .and_then(|i| i.as_array())
                                .and_then(|a| a.first())
                                .and_then(|s| s.as_str())
                                .or_else(|| it.get("thumbnailUrl").and_then(|x| x.as_str()))
                                .unwrap_or("")
                                .to_string(),
                            description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            license: it.get("license").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            architecture: it.get("architecture").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            models,
                        })
                    })
                    .collect();
                state.ext.t3k_query_cache.insert(
                    req_id.to_string(),
                    (std::time::Instant::now(), state.ext.t3k_tones.clone(), state.ext.t3k_total_pages),
                );
            }
        }
        return true;
    }

    if req_id.starts_with("backing:") {
        state.ext.backing_loading = false;
        if status < 200 || status >= 300 {
            state.ext.backing_error = if !err.is_empty() {
                err.to_string()
            } else {
                format!("HTTP {status}")
            };
            return true;
        }
        state.ext.backing_error.clear();
        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            if let Some(items) = val.get("items").and_then(|v| v.as_array()) {
                state.ext.backing_tracks = items
                    .iter()
                    .filter_map(|it| {
                        let vid = it.get("id").and_then(|i| i.get("videoId").or(Some(i))).and_then(|x| x.as_str())?.to_string();
                        let snip = it.get("snippet");
                        Some(BackingTrackVideo {
                            video_id: vid,
                            title: snip.and_then(|s| s.get("title")).or_else(|| it.get("title")).and_then(|x| x.as_str()).unwrap_or("Backing Track").to_string(),
                            channel: snip.and_then(|s| s.get("channelTitle")).or_else(|| it.get("channel")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            thumbnail_url: snip.and_then(|s| s.get("thumbnails")).and_then(|t| t.get("medium")).and_then(|m| m.get("url")).and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        })
                    })
                    .collect();
            }
        }
        return true;
    }

    false
}

// ── Extended Outgoing Commands on ProtocolClient ───────────────────────────────
impl ProtocolClient {
    pub fn open_url(&self, url: &str) {
        if let Some(b) = &self.bridge {
            b.open_url(url);
        }
    }

    pub fn http_get(&self, request_id: &str, url: &str, headers_json: &str, as_binary: bool) {
        if let Some(b) = &self.bridge {
            b.http_request(request_id, "GET", url, headers_json, &[], as_binary);
        }
    }

    // ── Signal Chain Extended ────────────────────────────────────────────
    pub fn rename_node(&self, state: &mut ClientState, node_id: &str, title: &str) {
        if let Some(p) = &mut state.active_preset {
            if let Some(n) = p.graph.find_node_mut(node_id) {
                n.title = title.to_string();
            }
        }
        self.send("renameSignalPathNode", json!({ "nodeId": node_id, "title": title }));
    }

    pub fn set_node_channel_mode(&self, state: &mut ClientState, node_id: &str, mode: &str) {
        if let Some(p) = &mut state.active_preset {
            if let Some(n) = p.graph.find_node_mut(node_id) {
                n.channel_mode = mode.to_string();
            }
        }
        self.send("setSignalPathNodeChannelMode", json!({ "nodeId": node_id, "channelMode": mode }));
    }

    pub fn set_node_config(&self, state: &mut ClientState, node_id: &str, key: &str, value: &str) {
        if let Some(p) = &mut state.active_preset {
            if let Some(n) = p.graph.find_node_mut(node_id) {
                n.config.insert(key.to_string(), value.to_string());
            }
        }
        self.send("updateSignalPathNodeConfig", json!({ "nodeId": node_id, "key": key, "value": value, "persist": true }));
    }

    pub fn split_edge(&self, edge: &GraphEdge) {
        self.send(
            "splitSignalPathEdge",
            json!({ "edge": { "from": edge.from, "to": edge.to, "fromPort": edge.from_port, "toPort": edge.to_port } }),
        );
    }

    pub fn collapse_split(&self, splitter_id: &str, mixer_id: &str) {
        self.send("collapseSignalPathSplit", json!({ "splitterId": splitter_id, "mixerId": mixer_id }));
    }

    pub fn rename_scene(&self, scene_id: &str, title: &str) {
        self.send("renameScene", json!({ "sceneId": scene_id, "title": title }));
    }

    pub fn save_effect_preset(&self, effect_type: &str, name: &str, node_id: &str) {
        self.send("saveEffectPreset", json!({ "effectType": effect_type, "name": name, "nodeId": node_id }));
    }

    pub fn delete_effect_preset(&self, effect_type: &str, preset_id: &str) {
        self.send("deleteEffectPreset", json!({ "effectType": effect_type, "presetId": preset_id }));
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
        self.send("gateLearn", json!({ "action": action, "scope": scope, "nodeId": node_id }));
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

    pub fn request_ir_alignment_response(&self, ir_a: Option<&ResourceRef>, ir_b: Option<&ResourceRef>, offset_ms: f64, params: Value) {
        let mut payload = json!({ "requestId": "ir-align-resp", "offsetMs": offset_ms, "params": params, "points": 160 });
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

    pub fn move_scene(&self, scene_id: &str, target_index: usize) {
        self.send("moveScene", json!({ "sceneId": scene_id, "targetIndex": target_index }));
    }

    pub fn rename_preset_folder(&self, folder_id: &str, name: &str) {
        self.send("renamePresetFolder", json!({ "folderId": folder_id, "name": name }));
    }

    pub fn move_preset_to_folder(&self, preset_id: &str, folder_id: &str) {
        self.send("movePresetToFolder", json!({ "presetId": preset_id, "folderId": folder_id }));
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

    pub fn set_ui_zoom(&self, state: &mut ClientState, zoom: f32) {
        let z = zoom.clamp(0.5, 2.0);
        state.zoom = z;
        self.send("setUiSettings", json!({ "settings": { "native": { "zoom": z }, "zoom": z } }));
    }

    pub fn export_effect_as_ir(&self, effect_type: &str, params: Value, name: &str) {
        self.send("exportEffectAsIr", json!({ "requestId": "export-ir", "effectType": effect_type, "params": params, "name": name }));
    }

    pub fn match_simple_cab_to_ir(&self, resource_id: &str) {
        self.send("matchSimpleCabToIr", json!({ "requestId": "match-cab", "resourceId": resource_id }));
    }

    pub fn browse_node_resource(&self, node_id: &str, resource_type: &str, resource_index: i32) {
        self.send("browseNodeResource", json!({ "nodeId": node_id, "resourceType": resource_type, "resourceIndex": resource_index }));
    }

    // ── Presets, Folders, Ratings, Multi-Rig ─────────────────────────────
    pub fn new_preset_with(&self, configuration: &str) {
        self.send("newPreset", json!({ "configuration": configuration }));
    }

    pub fn save_preset_detailed(
        &self,
        preset_id: &str,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
        folder_id: &str,
        save_mode: &str,
    ) {
        self.send(
            "savePreset",
            json!({
                "presetId": preset_id,
                "name": name,
                "category": category,
                "description": description,
                "tags": tags,
                "folderId": folder_id,
                "saveMode": save_mode,
                "requireNewPresetId": save_mode == "save-as",
            }),
        );
    }

    pub fn delete_preset(&self, preset_id: &str) {
        self.send("deletePreset", json!({ "presetId": preset_id }));
    }

    pub fn export_preset_archive(&self, preset_ids: &[String], name: &str) {
        self.send("exportPresetArchive", json!({ "presetIds": preset_ids, "name": name }));
    }

    pub fn import_preset_archive(&self) {
        self.send("importPresetArchiveFile", json!({}));
    }

    pub fn set_preset_rating(&self, state: &mut ClientState, preset_id: &str, rating: i32) {
        state.ext.preset_ratings.insert(preset_id.to_string(), rating);
        self.send("setPresetRating", json!({ "presetId": preset_id, "rating": rating }));
    }

    pub fn create_preset_folder(&self, name: &str, parent_id: &str) {
        self.send("createPresetFolder", json!({ "name": name, "parentId": parent_id }));
    }

    pub fn delete_preset_folder(&self, folder_id: &str) {
        self.send("deletePresetFolder", json!({ "folderId": folder_id }));
    }

    pub fn add_active_preset_to_mixer(&self, preset_id: &str) {
        self.send("addActivePreset", json!({ "presetId": preset_id }));
    }

    pub fn remove_active_preset_from_mixer(&self, preset_id: &str) {
        self.send("removeActivePreset", json!({ "presetId": preset_id }));
    }

    pub fn focus_mixer_preset(&self, preset_id: &str) {
        self.send("focusMixerPreset", json!({ "presetId": preset_id }));
    }

    // ── Tuner & Metronome ────────────────────────────────────────────────
    pub fn tuner_action(&self, action: &str, extra: Value) {
        let mut obj = extra;
        if let Some(m) = obj.as_object_mut() {
            m.insert("action".to_string(), json!(action));
        }
        self.send("tuner", obj);
    }

    pub fn send_metronome(&self, mt: &MetronomeState) {
        let pattern_str: String = mt
            .beat_pattern
            .iter()
            .map(|s| match s.as_str() {
                "accent" => 'H',
                "medium" => 'M',
                "silent" => 'S',
                _ => 'L',
            })
            .collect();
        self.send(
            "setMetronome",
            json!({
                "enabled": mt.enabled,
                "bpm": mt.bpm,
                "volumeDb": mt.volume_db,
                "pan": mt.pan,
                "clickType": mt.click_type,
                "timeSigNum": mt.time_sig_num,
                "timeSigDen": mt.time_sig_den,
                "grouping": mt.grouping,
                "subdivision": mt.subdivision,
                "beatPattern": pattern_str,
            }),
        );
    }

    // ── Looper ───────────────────────────────────────────────────────────
    pub fn looper_cmd(&self, command: &str) {
        self.send("looperCommand", json!({ "command": command }));
    }

    pub fn set_looper(&self, payload: Value) {
        self.send("setLooper", payload);
    }

    pub fn set_looper_layer(&self, payload: Value) {
        self.send("setLooperLayer", payload);
    }

    pub fn remove_looper_layer(&self, layer_id: &str) {
        self.send("removeLooperLayer", json!({ "layerId": layer_id }));
    }

    // ── Practice Tool, Riffs, Scale Guide ────────────────────────────────
    pub fn practice_cmd(&self, msg_type: &str, payload: Value) {
        self.send(msg_type, payload);
    }

    pub fn scale_guide_view(&self, sg: &ScaleGuideState) {
        self.send(
            "scaleGuide",
            json!({
                "action": "view",
                "request": {
                    "mode": sg.mode,
                    "key": sg.key,
                    "scale": sg.scale,
                    "chord": sg.chord,
                    "progression": sg.progression,
                    "tuning": sg.tuning,
                    "capo": sg.capo,
                    "position": sg.position,
                    "arpeggioStyle": sg.arpeggio_style,
                    "frets": 15,
                }
            }),
        );
    }

    pub fn scale_guide_play(&self, sg: &ScaleGuideState) {
        let action = match sg.mode.as_str() {
            "chord" => "playChord",
            "arpeggio" => "play",
            _ => "playScale",
        };
        self.send(
            "scaleGuide",
            json!({
                "action": action,
                "volume": sg.play_volume,
                "request": {
                    "mode": sg.mode,
                    "key": sg.key,
                    "scale": sg.scale,
                    "chord": sg.chord,
                    "progression": sg.progression,
                    "tuning": sg.tuning,
                    "capo": sg.capo,
                    "position": sg.position,
                }
            }),
        );
    }

    pub fn scale_guide_play_note(&self, midi: i32, volume: f64) {
        self.send("scaleGuide", json!({ "action": "playNote", "midi": midi, "volume": volume }));
    }

    // ── Setlists, Settings, Input Levelling, MIDI ────────────────────────
    pub fn set_app_setting(&self, state: &mut ClientState, key: &str, value: Value) {
        if value.is_null() {
            state.ext.app_settings.remove(key);
        } else {
            state.ext.app_settings.insert(key.to_string(), value.clone());
        }
        self.send("setSetting", json!({ "key": key, "value": value }));
    }

    pub fn set_input_mode(&self, mode: &str) {
        self.send("setInputMode", json!({ "mode": mode }));
    }

    pub fn fetch_community(&self, state: &mut ClientState, section: &str, query: &str) {
        if section == "installed" {
            state.ext.community_loading = false;
            state.ext.community_error.clear();
            let mut items = Vec::new();
            if let Some(arr) = state.ext.app_settings.get("toneSharing.installedPacks").and_then(|v| v.as_array()) {
                for it in arr {
                    if let Some(id) = it.get("id").and_then(|x| x.as_str()) {
                        items.push(CommunityItem {
                            id: id.to_string(),
                            kind: it.get("kind").and_then(|x| x.as_str()).unwrap_or("pack").to_string(),
                            title: it.get("title").and_then(|x| x.as_str()).unwrap_or("Installed Pack").to_string(),
                            description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            creator_name: it.get("creatorDisplayName").or_else(|| it.get("creatorName")).and_then(|x| x.as_str()).unwrap_or("Installed").to_string(),
                            creator_handle: String::new(),
                            downloads: 0,
                            tags: Vec::new(),
                            thumbnail_url: String::new(),
                            archive_url: String::new(),
                            installed: true,
                            preset_count: it.get("presetIds").and_then(|a| a.as_array()).map(|a| a.len()).unwrap_or(1),
                        });
                    }
                }
            }
            state.ext.community_items = items;
            return;
        }
        state.ext.community_loading = true;
        state.ext.community_error.clear();
        let page = state.ext.community_page.max(1);
        let (path, hdrs) = if section == "mine" {
            let sid = state.ext.setting_str("toneSharing.sessionId", "");
            let h = if sid.is_empty() {
                "{}".to_string()
            } else {
                json!({ "x-session-id": sid }).to_string()
            };
            ("items/me/list", h)
        } else if section == "packs" {
            ("packs", "{}".to_string())
        } else {
            ("items", "{}".to_string())
        };
        let mut url = format!("{TONE_SHARING_API}/{path}?page={page}&pageSize=24");
        if !query.trim().is_empty() {
            url.push_str(&format!("&q={}", url_encode(query.trim())));
        }
        self.http_get(&format!("community:{section}"), &url, &hdrs, false);
    }

    pub fn fetch_tone3000(&self, state: &mut ClientState, mode: &str, query: &str, sort: &str, category: &str) {
        let page = state.ext.t3k_page.max(1);
        let arch = state.ext.t3k_arch.clone();
        let cache_key = format!("t3k:{mode}:{query}:{sort}:{category}:{arch}:{page}");
        // 1-hour client cache per tone3000-and-shared-sync.md
        if let Some((ts, cached, tp)) = state.ext.t3k_query_cache.get(&cache_key) {
            if ts.elapsed().as_secs() < 3600 {
                state.ext.t3k_tones = cached.clone();
                state.ext.t3k_total_pages = *tp;
                state.ext.t3k_loading = false;
                state.ext.t3k_error.clear();
                return;
            }
        }
        state.ext.t3k_loading = true;
        state.ext.t3k_error.clear();
        if mode == "favorites" {
            let token = state.ext.setting_str("tone3000.oauthAccessToken", "");
            if token.is_empty() {
                state.ext.t3k_loading = false;
                state.ext.t3k_error = "Sign in with TONE3000 in Settings -> General to view favourites.".to_string();
                return;
            }
            let url = format!("{TONE3000_OFFICIAL_API}/tones/favorited?page={page}&page_size=20");
            let hdrs = json!({ "Authorization": format!("Bearer {token}") }).to_string();
            self.http_get(&cache_key, &url, &hdrs, false);
            return;
        }
        let url = if mode == "discover" && query.trim().is_empty() && arch.is_empty() && page == 1 {
            if !category.is_empty() && category != "all" {
                format!("{TONE3000_API}/tones/trending?gear={}", url_encode(category))
            } else {
                format!("{TONE3000_API}/tones/trending")
            }
        } else {
            let api_sort = match sort {
                "popular" => "downloads-all-time",
                s => s,
            };
            let mut u = format!("{TONE3000_API}/tones/search?page={page}&page_size=20&sort={api_sort}");
            if !query.trim().is_empty() {
                u.push_str(&format!("&query={}", url_encode(query.trim())));
            }
            if !category.is_empty() && category != "all" {
                u.push_str(&format!("&gear={}", url_encode(category)));
            }
            if !arch.is_empty() {
                u.push_str(&format!("&architecture={}", url_encode(&arch)));
            }
            u
        };
        self.http_get(&cache_key, &url, "{}", false);
    }

    pub fn fetch_tone3000_models(&self, tone_id: &str) {
        let url1 = format!("{TONE3000_API}/models?tone_id={}&page=1&page_size=100", url_encode(tone_id));
        let url2 = format!("{TONE3000_API}/models?tone_id={}&page=1&page_size=100&architecture=2", url_encode(tone_id));
        self.http_get(&format!("t3k-models:{tone_id}"), &url1, "{}", false);
        self.http_get(&format!("t3k-models:{tone_id}"), &url2, "{}", false);
    }

    pub fn fetch_backing_tracks(&self, state: &mut ClientState, query: &str) {
        let api_key = state.ext.setting_str("jam.youtubeApiKey", "");
        if api_key.trim().is_empty() {
            state.ext.backing_loading = false;
            state.ext.backing_error = "Set your YouTube Data API v3 key below (saved to jam.youtubeApiKey) to search backing tracks.".to_string();
            return;
        }
        state.ext.backing_loading = true;
        state.ext.backing_error.clear();
        let trimmed = query.trim();
        let normalized = if trimmed.is_empty() {
            "guitar backing track".to_string()
        } else if trimmed.to_lowercase().contains("backing track") {
            trimmed.to_string()
        } else {
            format!("{trimmed} backing track")
        };
        let url = format!(
            "https://www.googleapis.com/youtube/v3/search?part=snippet&type=video&videoEmbeddable=true&videoSyndicated=true&maxResults=16&q={}&key={}",
            url_encode(&normalized),
            url_encode(api_key.trim())
        );
        self.http_get("backing:search", &url, "{}", false);
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' || b == b'~' {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

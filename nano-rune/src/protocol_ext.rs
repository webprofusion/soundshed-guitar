#![allow(dead_code)]

use crate::app_config;
use crate::i18n::{tr, tr_args, tr_text};
use crate::model::*;
use crate::model_ext::*;
use crate::protocol::ProtocolClient;
use serde_json::{Value, json};

pub const TONE_SHARING_API: &str = app_config::LINK_SOUNDSHED_API;
pub const TONE3000_API: &str = app_config::LINK_SOUNDSHED_TONE3000_PROXY;
pub const TONE3000_OFFICIAL_API: &str = app_config::LINK_TONE3000_API;
pub const SCALE_GUIDE_PREVIEW_ID: &str = "scale-guide";

/// Standard base64 (with padding), for file bytes the engine takes as a message's `data`.
pub fn encode_base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);

    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }

    out
}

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
    let name = f
        .get("name")
        .and_then(|x| x.as_str())
        .unwrap_or(tr("common.folder"))
        .to_string();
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

/// Requests Tier-2 extended engine datasets once the first chain state has arrived.
/// Datasets already included in `BroadcastState(Full)` (`automation`, `riffLibrary`,
/// `compositeLibrary`, `customEffectLibrary`, `theme`) and heavy panel-specific queries
/// (`getLocalIndexStatus`, `requestLayoutImages`, `scaleGuide` catalog) are omitted here.
pub fn start_extended(proto: &ProtocolClient) {
    proto.send("getPresetFolders", json!({}));
    proto.send("getPresetRatings", json!({}));
    proto.send("getPresetRecents", json!({}));
    proto.send("getSetlists", json!({}));
    proto.send("getInputLevelling", json!({}));
    proto.send("setInputMode", json!({}));
    proto.send("getAppInfo", json!({}));
    proto.send("getLooperState", json!({}));
    proto.send("getLooperProjects", json!({}));
    proto.send("getCompositePresetList", json!({}));
    // The startup update check waits for the settings (AppState::maybe_check_for_updates).
}

/// Parses extended fields embedded in the main `"state"` message.
pub fn apply_extended_state(m: &Value, state: &mut ClientState) {
    if let Some(pas) = m.get("presetArchiveSession") {
        apply_preset_archive_session(pas, state);
    }

    if let Some(env) = m.get("environment").and_then(|v| v.as_object()) {
        let e = &mut state.ext.environment;

        if let Some(b) = env.get("standalone").and_then(|x| x.as_bool()) {
            e.standalone = b;
        }

        if let Some(b) = env.get("audioDeviceSettings").and_then(|x| x.as_bool()) {
            e.audio_device_settings = b;
        }

        if let Some(b) = env.get("nativeEditor").and_then(|x| x.as_bool()) {
            e.native_editor = b;
        }

        if let Some(b) = env.get("nativeEditorOnly").and_then(|x| x.as_bool()) {
            e.native_editor_only = b;
        }

        if let Some(b) = env.get("runeNativeEditor").and_then(|x| x.as_bool()) {
            e.rune_native_editor = b;
        }

        if let Some(b) = env.get("compareEditors").and_then(|x| x.as_bool()) {
            e.compare_editors = b;
        }

        if let Some(code) = env.get("language").and_then(|x| x.as_str()) {
            crate::i18n::set_language(code);
        }

        if let Some(languages) = env.get("languages").and_then(|x| x.as_array()) {
            let text = |l: &Value, part: &str| l[part].as_str().unwrap_or_default().to_string();
            e.languages = languages.iter().map(|l| (text(l, "code"), text(l, "name"))).collect();
        }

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

        if let Some(favs) = settings.get(app_config::RESOURCES_FAVORITES).and_then(|v| v.as_array()) {
            state.ext.resource_favorites = favs.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        }

        if let Some(pfavs) = settings
            .get(app_config::PLUGINS_HOST_FAVORITES)
            .and_then(|v| v.as_array())
        {
            state.ext.hosted_plugin_favorites = pfavs.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        }

        if let Some(roots) = settings
            .get(app_config::RESOURCES_FOLDER_BROWSER_ROOTS)
            .and_then(|v| v.as_array())
        {
            let mut parsed_roots = Vec::new();
            let mut paths = Vec::new();

            for (idx, x) in roots.iter().enumerate() {
                if let Some(p) = x.as_str() {
                    if !p.is_empty() {
                        let lbl = std::path::Path::new(p)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(p)
                            .to_string();
                        parsed_roots.push(FolderRoot {
                            id: format!("root-{idx}"),
                            label: lbl,
                            path: p.to_string(),
                            exists: std::path::Path::new(p).exists(),
                        });
                        paths.push(p.to_string());
                    }
                } else if let Some(p) = x.get("path").and_then(|v| v.as_str()) {
                    if !p.is_empty() {
                        let id = x
                            .get("id")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .map(String::from)
                            .unwrap_or_else(|| format!("root-{idx}"));
                        let lbl = x
                            .get("label")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .map(String::from)
                            .unwrap_or_else(|| {
                                std::path::Path::new(p)
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or(p)
                                    .to_string()
                            });
                        parsed_roots.push(FolderRoot {
                            id,
                            label: lbl,
                            path: p.to_string(),
                            exists: std::path::Path::new(p).exists(),
                        });
                        paths.push(p.to_string());
                    }
                }
            }

            state.ext.folder_roots = parsed_roots;
            state.ext.watch_folders = paths;
        }

        if let Some(sel) = settings
            .get(app_config::DEMO_AUDIO_SELECTED_ID)
            .and_then(|v| v.as_str())
        {
            if !sel.trim().is_empty() {
                state.active_demo_clip_id = sel.to_string();
            }
        }

        if let Some(sr) = settings
            .get(app_config::DEMO_AUDIO_RENDER_SAMPLE_RATE)
            .and_then(|v| v.as_i64())
        {
            state.demo_render_sample_rate = sr as i32;
        }

        let bfavs_opt = settings.get(app_config::JAM_FAVORITES).and_then(|v| v.as_array());

        if let Some(bfavs) = bfavs_opt {
            state.ext.backing_favorites = bfavs
                .iter()
                .filter_map(|it| {
                    let vid = it
                        .get("videoId")
                        .or_else(|| it.get("id"))
                        .and_then(|x| x.as_str())?
                        .to_string();
                    Some(BackingTrackVideo {
                        video_id: vid,
                        title: it
                            .get("title")
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.backingTrack"))
                            .to_string(),
                        channel: it
                            .get("channelTitle")
                            .or_else(|| it.get("channel"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        thumbnail_url: it
                            .get("thumbnailUrl")
                            .or_else(|| it.get("thumbnail"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    })
                })
                .collect();
        }

        sync_settings_to_ext(settings, state);
    }

    if let Some(blends) = m.get("blendLibrary").and_then(|v| v.as_array()) {
        state.ext.blends = parse_blend_library(blends, &state.resources);
    }

    if let Some(comps) = m.get("compositeLibrary").and_then(|v| v.as_array()) {
        state.ext.composites = parse_composite_library(comps);
    }

    if let Some(ce) = m.get("customEffectLibrary").and_then(|v| v.as_array()) {
        state.ext.custom_effects = parse_custom_effect_library(ce);
    }

    if let Some(ui) = m.get("uiSettings").and_then(|v| v.as_object()) {
        apply_ui_settings_obj(ui, state);
    }

    if let Some(arr) = m.get("activePresetIds").and_then(|v| v.as_array()) {
        state.ext.mixer.active_preset_ids = arr.iter().filter_map(|x| x.as_str().map(String::from)).collect();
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

    if let Some(riffs) = m.get("riffLibrary").and_then(|v| v.as_object()) {
        apply_riff_library_obj(riffs, &mut state.ext.riffs);
    }

    if let Some(auto) = m.get("automation").and_then(|v| v.as_object()) {
        apply_automation_obj(auto, &mut state.ext.automation);
    }
}

/// Handles all extended engine -> UI JSON messages (and `runeHttpResponse`).
/// A number no earlier HTTP request id in this process has used, for telling a stale reply from
/// the latest.
fn next_request_seq() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub fn apply_extended_message(msg_type: &str, m: &Value, state: &mut ClientState) -> bool {
    // An export or import whose file dialog was closed is not a failure to report.
    if msg_type.ends_with("Failed") && m.get("canceled").and_then(|v| v.as_bool()).unwrap_or(false) {
        return true;
    }

    match msg_type {
        // ── Presets metadata & folders ───────────────────────────────────
        "presetFolders" => {
            if let Some(af) = m.get("activeFolderId").and_then(|v| v.as_str()) {
                state.ext.active_folder_id = af.to_string();
            }

            if let Some(arr) = m.get("folders").and_then(|v| v.as_array()) {
                state.ext.preset_folders = arr.iter().filter_map(|f| parse_folder_node(f, "")).collect();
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
                state.ext.preset_recents = arr.iter().filter_map(|x| x.as_str().map(String::from)).collect();
            }

            true
        }
        "presetDirtyChanged" => {
            if let Some(d) = m.get("dirty").and_then(|v| v.as_bool()) {
                state.active_preset_dirty = d;

                if state.ext.composite_edit.active {
                    state.ext.composite_edit.dirty = d;
                }
            }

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

            if !state.ext.mixer.active_composite_preset_id.is_empty()
                && !state
                    .ext
                    .mixer
                    .composite_presets
                    .iter()
                    .any(|(id, _)| id == &state.ext.mixer.active_composite_preset_id)
            {
                state.ext.mixer.active_composite_preset_id.clear();
            }

            true
        }
        "compositePresetLoaded" | "compositePresetSaved" => {
            if let Some(id) = m
                .get("compositePresetId")
                .or_else(|| m.get("id"))
                .or_else(|| m.get("preset").and_then(|p| p.get("id")))
                .and_then(|v| v.as_str())
            {
                state.ext.mixer.active_composite_preset_id = id.to_string();
            }

            true
        }
        // ── Demo preview status ──────────────────────────────────────────
        "scaleGuidePlayback" => {
            let sg = &mut state.ext.scale_guide;
            sg.play_notes = m
                .get("notes")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|n| {
                            Some(ScaleGuideTimedNote {
                                string: n.get("string")?.as_i64()? as i32,
                                fret: n.get("fret")?.as_i64()? as i32,
                                start_ms: n.get("startMs").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                length_ms: n.get("lengthMs").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                step: n.get("step").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                                chord: n.get("chord").and_then(|x| x.as_i64()).unwrap_or(-1) as i32,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            sg.play_delay_ms = m.get("delayMs").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
            sg.play_notes_at = Some(std::time::Instant::now());
            sg.play_last_chord = None;
            true
        }
        "previewStarted" if m.get("id").and_then(|v| v.as_str()) == Some(SCALE_GUIDE_PREVIEW_ID) => {
            let sg = &mut state.ext.scale_guide;
            sg.playing = true;
            sg.play_requested_at = None;
            true
        }
        "previewComplete" | "previewStopped"
            if m.get("id").and_then(|v| v.as_str()) == Some(SCALE_GUIDE_PREVIEW_ID) =>
        {
            state.ext.scale_guide.clear_playback();
            true
        }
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
            state.set_toast(tr_args("app.demoWavSaved", &[("path", &path)]));
            true
        }
        "demoAudioRenderFailed" => {
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.renderFailed"));
            state.set_toast(tr_args("app.demoRenderFailed", &[("msg", &msg)]));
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
                state.spectrum_updated_at = Some(std::time::Instant::now());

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
                        momentary: arr[0].as_f64().filter(|x| x.is_finite() && *x > -119.5),
                        short_term: arr[1].as_f64().filter(|x| x.is_finite() && *x > -119.5),
                        integrated: arr[2].as_f64().filter(|x| x.is_finite() && *x > -119.5),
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
            // One entry per analyzer: a chain can have several, each sending its own.
            let id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let an = state.ext.analyzers.entry(id.clone()).or_default();
            an.node_id = id;

            // Engine `sldA.l`: [peakPercent, rmsPercent, rmsDbu, rmsDbv, rmsVolts, momentaryLufs, shortTermLufs, integratedLufs, activeChannelCount, stereoFlag, loudnessValidFlag]
            if let Some(l) = m.get("l").and_then(|v| v.as_array()) {
                if l.len() >= 2 {
                    an.peak_percent = l[0].as_f64().unwrap_or(0.0);
                    an.rms_percent = l[1].as_f64().unwrap_or(0.0);
                    an.peak_dbfs = if an.peak_percent > 1e-4 {
                        20.0 * (an.peak_percent / 100.0).log10()
                    } else {
                        -120.0
                    };
                    an.rms_dbfs = if an.rms_percent > 1e-4 {
                        20.0 * (an.rms_percent / 100.0).log10()
                    } else {
                        -120.0
                    };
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
                dp.total_processing_us = stats
                    .get("totalProcessingTimeUs")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                dp.real_time_us = stats.get("realTimeUs").and_then(|v| v.as_f64()).unwrap_or(10667.0);
                dp.dsp_load_percent = stats.get("dspLoadPercent").and_then(|v| v.as_f64()).unwrap_or(0.0);
                dp.peak_dsp_load_percent = stats
                    .get("peakDspLoadPercent")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(dp.dsp_load_percent);
                dp.total_latency_samples =
                    stats.get("totalLatencySamples").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                dp.load_history.push(dp.dsp_load_percent as f32);

                if dp.load_history.len() > 100 {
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

            // Nothing of the last pair's stays up: its waveforms, a 0 % match and a 0 ms Auto-Align.
            if let Some(err) = m.get("error").and_then(|v| v.as_str()) {
                let error = if err.is_empty() {
                    tr("app.noAnalysisCameBack").to_string()
                } else {
                    err.to_string()
                };
                *ia = IrAlignmentData {
                    error,
                    ..IrAlignmentData::default()
                };
                return true;
            }

            ia.error.clear();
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
            let err = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let rms = m.get("rmsErrorDb").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let res_id = m.get("resourceId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let mut params = std::collections::BTreeMap::new();

            if let Some(obj) = m.get("params").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(f) = v.as_f64() {
                        params.insert(k.clone(), f);
                    }
                }
            }

            if !err.is_empty() {
                state.set_toast(tr_args("app.irMatchFailed", &[("err", &err)]));
            } else {
                state.set_toast(tr_args("app.matchedSimpleCabToIr", &[("rms", &format!("{:.1}", rms))]));
            }

            state.ext.simple_cab_match = Some(SimpleCabMatchResult {
                resource_id: res_id,
                rms_error_db: rms,
                params,
                error: err,
            });
            true
        }
        // ── Tuner ────────────────────────────────────────────────────────
        "tunerStarted" => {
            state.ext.tuner.active = true;
            state.ext.pending_tuner_modal = Some(true);

            if let Some(rf) = m.get("referenceFrequency").and_then(|v| v.as_f64()) {
                state.ext.tuner.reference_hz = rf;
                state.ext.tuner.intonation.reference_hz = rf;
            }

            if let Some(lm) = m.get("liveMode").and_then(|v| v.as_bool()) {
                state.ext.tuner.live_mode = lm;
            }

            true
        }
        "tunerStopped" => {
            state.ext.tuner.active = false;
            state.ext.tuner.detected = false;
            state.ext.pending_tuner_modal = Some(false);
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
                state.ext.tuner.intonation.reference_hz = rf;
            }

            true
        }
        "tunerUpdate" => {
            let raw_cents = m.get("centOffset").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let detected = m.get("detected").and_then(|v| v.as_bool()).unwrap_or(false);
            let freq = m.get("frequency").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let conf = m.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let level_db = m.get("levelDb").and_then(|v| v.as_f64());
            let new_note = m.get("noteName").and_then(|v| v.as_str()).unwrap_or("--");

            // Feed raw unsmoothed reading into IntonationTest before chromatic smoothing
            state.ext.tuner.intonation.push(detected, freq, level_db);

            if detected {
                if state.ext.tuner.note_name != new_note {
                    state.ext.tuner_cent_history.clear();
                    state.ext.tuner_freq_history.clear();
                    state.ext.tuner_conf_history.clear();
                }

                state.ext.tuner_cent_history.push(raw_cents);
                state.ext.tuner_freq_history.push(freq);
                state.ext.tuner_conf_history.push(conf);

                if state.ext.tuner_cent_history.len() > 6 {
                    state.ext.tuner_cent_history.remove(0);
                    state.ext.tuner_freq_history.remove(0);
                    state.ext.tuner_conf_history.remove(0);
                }
            } else {
                state.ext.tuner_cent_history.clear();
                state.ext.tuner_freq_history.clear();
                state.ext.tuner_conf_history.clear();
            }

            let smooth_cents = if state.ext.tuner_cent_history.is_empty() {
                raw_cents
            } else {
                state.ext.tuner_cent_history.iter().sum::<f64>() / state.ext.tuner_cent_history.len() as f64
            };
            let smooth_freq = if state.ext.tuner_freq_history.is_empty() {
                freq
            } else {
                state.ext.tuner_freq_history.iter().sum::<f64>() / state.ext.tuner_freq_history.len() as f64
            };
            let smooth_conf = if state.ext.tuner_conf_history.is_empty() {
                conf
            } else {
                state.ext.tuner_conf_history.iter().sum::<f64>() / state.ext.tuner_conf_history.len() as f64
            };
            let t = &mut state.ext.tuner;
            t.detected = detected;
            t.note_name = new_note.to_string();
            t.octave = m.get("octave").and_then(|v| v.as_i64()).unwrap_or(4) as i32;
            t.frequency = smooth_freq;
            t.cent_offset = smooth_cents;
            t.confidence = smooth_conf;
            t.level_db = level_db.unwrap_or(-120.0);
            let mut chroma_copy = [0.0f32; 12];
            let mut has_chroma = false;

            if let Some(ch) = m.get("chroma").and_then(|v| v.as_array()) {
                t.chroma = ch.iter().filter_map(|x| x.as_f64()).collect();

                for (i, v) in t.chroma.iter().take(12).enumerate() {
                    chroma_copy[i] = *v as f32;
                    has_chroma = true;
                }
            }

            let mut hk_out = String::new();
            let mut hk_tonic = None;
            let mut hk_minor = false;
            let mut hk_scale = String::new();
            let mut hk_scale_name = String::new();
            let mut hk_alt = String::new();
            let mut hc_out = String::new();
            let mut hc_root = None;
            let mut hc_id = String::new();
            let mut hc_ringing = false;
            let mut hc_recent: Vec<(String, i32, String)> = Vec::new();
            let mut has_heard = false;

            if let Some(h) = m.get("heard").and_then(|v| v.as_object()) {
                has_heard = true;
                hk_out = h
                    .get("key")
                    .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
                    .unwrap_or("")
                    .to_string();

                if let Some(k) = h.get("key").filter(|v| v.is_object()) {
                    hk_tonic = k.get("tonic").and_then(|v| v.as_i64()).map(|r| r as i32);
                    hk_minor = k.get("minor").and_then(|v| v.as_bool()).unwrap_or(false);
                    hk_scale = k.get("scale").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    hk_scale_name = k.get("scaleName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    hk_alt = k.get("alternative").and_then(|v| v.as_str()).unwrap_or("").to_string();
                }

                hc_out = h
                    .get("chord")
                    .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
                    .unwrap_or("")
                    .to_string();

                if let Some(c) = h.get("chord").filter(|v| v.is_object()) {
                    hc_root = c.get("root").and_then(|v| v.as_i64()).map(|r| r as i32);
                    hc_id = c.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    hc_ringing = c.get("ringing").and_then(|v| v.as_bool()).unwrap_or(false);
                }

                t.heard_key = hk_out.clone();
                t.heard_chord = hc_out.clone();

                if let Some(rec) = h.get("recent").and_then(|v| v.as_array()) {
                    t.heard_recent = rec
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("name").and_then(|n| n.as_str()))
                                .map(String::from)
                        })
                        .collect();
                    hc_recent = rec
                        .iter()
                        .filter_map(|x| {
                            let name = x.get("name").and_then(|n| n.as_str())?.to_string();
                            let root = x.get("root").and_then(|r| r.as_i64()).unwrap_or(0) as i32;
                            let id = x.get("id").and_then(|i| i.as_str()).unwrap_or("").to_string();
                            Some((name, root, id))
                        })
                        .collect();
                }
            }

            if t.detected {
                if let Some(pc) = parse_pitch_class(&t.note_name) {
                    let midi = (t.octave + 1) * 12 + pc as i32;
                    let label = format!("{}{}", t.note_name.split('/').next().unwrap_or(&t.note_name), t.octave);
                    state.ext.scale_guide.last_heard_note = Some((pc, midi, label, std::time::Instant::now()));
                }
            }

            if has_chroma {
                state.ext.scale_guide.live_chroma = chroma_copy;
            }

            if has_heard {
                state.ext.scale_guide.heard_key = hk_out;
                state.ext.scale_guide.heard_key_tonic = hk_tonic;
                state.ext.scale_guide.heard_key_minor = hk_minor;
                state.ext.scale_guide.heard_key_scale = hk_scale;
                state.ext.scale_guide.heard_key_scale_name = hk_scale_name;
                state.ext.scale_guide.heard_key_alt = hk_alt;
                state.ext.scale_guide.heard_chord = hc_out;
                state.ext.scale_guide.heard_chord_root = hc_root;
                state.ext.scale_guide.heard_chord_id = hc_id;
                state.ext.scale_guide.heard_chord_ringing = hc_ringing;
                state.ext.scale_guide.heard_recent_chords = hc_recent;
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
                            name: p
                                .get("name")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.profile"))
                                .to_string(),
                            description: p.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            trim_db: p
                                .get("gainDb")
                                .or_else(|| p.get("trimDb"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0),
                            peak_dbfs: p
                                .get("measuredPeakDbfs")
                                .or_else(|| p.get("peakDbfs"))
                                .and_then(|x| x.as_f64()),
                        })
                    })
                    .collect();
            }

            true
        }
        "inputLevellingSaved" => {
            let ok = m.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);

            if ok {
                state.set_toast(tr("common.inputLevellingProfileSaved").to_string());
                state.ext.input_levelling.training_active = false;
                state.ext.input_levelling.save_succeeded = true;
            } else {
                let msg = m
                    .get("message")
                    .or_else(|| m.get("error"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(tr("app.couldNotSaveInputProfile"));
                state.set_toast(msg.to_string());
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
            let prev_mode = im.mode.clone();
            im.mode = m.get("mode").and_then(|v| v.as_str()).unwrap_or("mono1").to_string();
            im.effective_mode = m
                .get("effectiveMode")
                .and_then(|v| v.as_str())
                .unwrap_or(&im.mode)
                .to_string();
            im.host_controlled = m.get("hostControlled").and_then(|v| v.as_bool()).unwrap_or(false);
            im.input_channels = m.get("inputChannels").and_then(|v| v.as_i64()).unwrap_or(2) as i32;
            im.dual_mono_shared = m.get("dualMonoShared").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let text = |v: &Value, key: &str| v.get(key).and_then(|t| t.as_str()).unwrap_or("").to_string();

            if let Some(options) = m.get("options").and_then(|v| v.as_array()) {
                im.options = options
                    .iter()
                    .map(|o| crate::model_ext::InputModeOption {
                        mode: text(o, "mode"),
                        icon: format!("ui-im-{}", text(o, "icon")),
                        name: text(o, "name"),
                        description: text(o, "description"),
                        unavailable: text(o, "unavailable"),
                    })
                    .collect();
            }

            im.shown_mode = text(m, "shownMode");
            im.fallback = text(m, "fallback");
            im.note = text(m, "note");

            if im.mode != prev_mode {
                state.ext.other_input_hint.dismissed_pair = None;
            }

            state.ext.other_input_hint.suggested_mode = None;
            state.ext.other_input_hint.shown_at = None;
            true
        }
        "otherInputSignalDetected" => {
            if !state.ext.environment.standalone {
                return false;
            }

            if m.get("canSwitchTo").and_then(|v| v.as_bool()) == Some(false) {
                return false;
            }

            let im = &state.ext.input_mode;

            if im.host_controlled || im.input_channels < 2 {
                return false;
            }

            let cur = im.mode.as_str();

            if cur != "mono1" && cur != "mono2" {
                return false;
            }

            let active_ch = m.get("activeChannel").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
            let selected_ch = m.get("selectedChannel").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;

            let suggested = match m.get("suggestedMode").and_then(|v| v.as_str()) {
                Some("mono1") => Some("mono1"),
                Some("mono2") => Some("mono2"),
                _ => match active_ch {
                    0 => Some("mono1"),
                    1 => Some("mono2"),
                    _ => None,
                },
            };

            let Some(sugg) = suggested else { return false };

            if sugg == cur {
                return false;
            }

            let pair = format!("{cur}->{sugg}");

            if state.ext.other_input_hint.dismissed_pair.as_deref() == Some(pair.as_str()) {
                return false;
            }

            let h = &mut state.ext.other_input_hint;
            h.suggested_mode = Some(sugg.to_string());
            h.source_mode = cur.to_string();
            h.active_channel = if active_ch >= 0 {
                active_ch
            } else if sugg == "mono2" {
                1
            } else {
                0
            };
            h.selected_channel = if selected_ch >= 0 {
                selected_ch
            } else if cur == "mono2" {
                1
            } else {
                0
            };
            h.shown_at = Some(std::time::Instant::now());
            true
        }
        // ── Looper ───────────────────────────────────────────────────────
        "looperState" => {
            let l = &mut state.ext.looper;
            l.available = m.get("available").and_then(|v| v.as_bool()).unwrap_or(true);
            l.known = true;
            l.state = m.get("state").and_then(|v| v.as_str()).unwrap_or("empty").to_string();
            l.playing = m.get("playing").and_then(|v| v.as_bool()).unwrap_or(false);
            l.position_sec = m.get("positionSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.length_sec = m.get("lengthSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.can_undo = m.get("canUndo").and_then(|v| v.as_bool()).unwrap_or(false);
            l.can_redo = m.get("canRedo").and_then(|v| v.as_bool()).unwrap_or(false);
            l.layer_count = m.get("layerCount").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            l.memory_mb = m.get("memoryMb").and_then(|v| v.as_f64()).unwrap_or(0.0);

            if let Some(mb) = m.get("memoryBudgetMb").and_then(|v| v.as_f64()) {
                l.memory_budget_mb = mb;
            }

            l.armed_waiting_sec = m
                .get("armWaitingSec")
                .or_else(|| m.get("armedWaitingSec"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            l.recorded_sec = m.get("recordedSec").and_then(|v| v.as_f64()).unwrap_or(0.0);
            l.tempo_locked = m.get("tempoLocked").and_then(|v| v.as_bool()).unwrap_or(false);
            l.tempo_bpm = m.get("tempoBpm").and_then(|v| v.as_f64()).unwrap_or(l.tempo_bpm);
            l.click = m.get("click").and_then(|v| v.as_bool()).unwrap_or(l.click);
            l.loop_bars = m.get("bars").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            l.bar_index = m.get("barIndex").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            l.adding_riff_progress = m
                .get("addingRiffs")
                .and_then(|v| v.get(0))
                .map(|riff| riff.get("progress").and_then(|p| p.as_f64()).unwrap_or(0.0));
            l.count_in_beats_left = m.get("countInBeatsLeft").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            l.project_id = m.get("projectId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            l.project_title = m.get("projectTitle").and_then(|v| v.as_str()).unwrap_or("").to_string();
            l.dirty = m.get("dirty").and_then(|v| v.as_bool()).unwrap_or(false);
            l.recoverable = m.get("recoverable").and_then(|v| v.as_bool()).unwrap_or(false);
            let new_notice = m.get("notice").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let new_detail = m.get("noticeDetail").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let toast_notice = if !new_notice.is_empty() && (new_notice != l.notice || new_detail != l.notice_detail) {
                let base = tr_text(crate::ui_shared::looper_notice(&new_notice));
                Some(if new_detail.is_empty() {
                    base.to_string()
                } else {
                    format!("{base} — {new_detail}")
                })
            } else {
                None
            };
            l.notice = new_notice;
            l.notice_detail = new_detail;

            if let Some(s) = m.get("settings").and_then(|v| v.as_object()) {
                if let Some(v) = s.get("enabled").and_then(|x| x.as_bool()) {
                    l.enabled = v;
                }

                if let Some(v) = s.get("start").and_then(|x| x.as_str()) {
                    l.start_mode = v.to_string();
                }

                if let Some(v) = s.get("length").and_then(|x| x.as_str()) {
                    l.length_mode = v.to_string();
                }

                if let Some(v) = s.get("afterRecord").and_then(|x| x.as_str()) {
                    l.after_record = v.to_string();
                }

                if let Some(v) = s.get("level").and_then(|x| x.as_f64()) {
                    l.level = v;
                }

                if let Some(v) = s.get("bars").and_then(|x| x.as_i64()) {
                    l.bars = v as i32;
                }

                if let Some(v) = s.get("countInBars").and_then(|x| x.as_i64()) {
                    l.count_in_bars = v as i32;
                }

                if let Some(v) = s.get("clickWhileRecording").and_then(|x| x.as_bool()) {
                    l.click_while_recording = v;
                }

                if let Some(v) = s.get("armThresholdDb").and_then(|x| x.as_f64()) {
                    l.arm_threshold_db = v;
                }

                if let Some(v) = s.get("maxSeconds").and_then(|x| x.as_f64()) {
                    l.max_seconds = v;
                }

                if let Some(v) = s.get("memoryBudgetMb").and_then(|x| x.as_f64()) {
                    l.memory_budget_mb = v;
                }

                if let Some(v) = s.get("alignOffsetMs").and_then(|x| x.as_f64()) {
                    l.align_offset_ms = v;
                }
            }

            if l.state == "empty" || l.state == "stopped" {
                l.live_peaks.clear();
            }

            if let Some(tn) = toast_notice {
                state.set_toast(tn);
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
                        let id = lv
                            .get("id")
                            .or_else(|| lv.get("layerId"))
                            .and_then(|x| x.as_str())?
                            .to_string();
                        Some(LooperLayer {
                            peaks: prev_peaks.get(&id).cloned().unwrap_or_default(),
                            id,
                            title: lv
                                .get("title")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("app.layer"))
                                .to_string(),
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
                            recording: lv.get("recording").and_then(|x| x.as_bool()).unwrap_or(false),
                            tone_changed: lv.get("toneChanged").and_then(|x| x.as_bool()).unwrap_or(false),
                            is_reamped: matches!(
                                lv.get("wetSource").and_then(|x| x.as_str()),
                                Some("reamp" | "reamped")
                            ),
                            retone_progress: lv
                                .get("retone")
                                .and_then(|r| r.get("progress"))
                                .or_else(|| lv.get("retoneProgress"))
                                .and_then(|x| x.as_f64()),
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

            if let Some(live) = m
                .get("live")
                .and_then(|w| w.get("peaks").or_else(|| w.get("peaksL")))
                .and_then(|v| v.as_array())
            {
                state.ext.looper.live_peaks = live.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
            }

            true
        }
        "looperProjectSaved" => {
            let title = m.get("title").and_then(|v| v.as_str()).unwrap_or("");
            state.ext.looper.dirty = false;
            state.set_toast(tr_args("looper.savedInTheRiffLibrary", &[("title", &title)]));
            true
        }
        "looperProjects" => {
            if let Some(arr) = m.get("projects").and_then(|v| v.as_array()) {
                state.ext.looper.projects = arr
                    .iter()
                    .filter_map(|p| {
                        Some(LooperProjectSummary {
                            id: p.get("id").and_then(|x| x.as_str())?.to_string(),
                            title: p
                                .get("title")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.loop"))
                                .to_string(),
                            layer_count: p.get("layerCount").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
                            length_sec: p.get("lengthSec").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            bars: p.get("bars").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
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
            p.title = m
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.audioTrack"))
                .to_string();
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
                    p.waveform_peaks_r = right.clone();
                    p.waveform_peaks = left
                        .iter()
                        .enumerate()
                        .map(|(i, &lv)| right.get(i).map(|&rv| lv.max(rv)).unwrap_or(lv))
                        .collect();
                } else {
                    p.waveform_peaks_r = left.clone();
                    p.waveform_peaks = left;
                }
            }

            // Restore saved per-file loops from practiceTool.loops setting
            let loop_key = format!("{}|{:.2}", p.file_path.trim().to_lowercase(), p.duration_sec);
            p.saved_loops.clear();
            p.active_loop_idx = None;

            if let Some(arr) = state
                .ext
                .app_settings
                .get(app_config::PRACTICE_TOOL_LOOPS)
                .and_then(|v| v.get(&loop_key))
                .and_then(|v| v.as_array())
            {
                for lv in arr {
                    let name = lv
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.loop"))
                        .to_string();
                    let start = lv.get("startSec").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    let end = lv.get("endSec").and_then(|x| x.as_f64()).unwrap_or(0.0);

                    if end > start {
                        let id = lv
                            .get("id")
                            .and_then(|x| x.as_str())
                            .filter(|x| !x.is_empty())
                            .map(str::to_string)
                            .unwrap_or_else(|| new_practice_loop_id(&p.saved_loops));
                        let settings = lv.get("settings").and_then(PracticeLoopSettings::from_json);
                        p.saved_loops.push(PracticeLoopItem {
                            id,
                            name,
                            start_sec: start,
                            end_sec: end,
                            settings,
                        });
                    }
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
            p.stems_model_downloaded = m
                .get("modelDownloaded")
                .and_then(|v| v.as_bool())
                .unwrap_or(p.stems_model_downloaded);
            p.stems_cached_available = m.get("cachedAvailable").and_then(|v| v.as_bool()).unwrap_or(false);
            p.stems_status = m.get("status").and_then(|v| v.as_str()).unwrap_or("idle").to_string();
            p.stems_progress = m.get("progress").and_then(|v| v.as_f64()).unwrap_or(0.0);
            p.stems_stage = m.get("stage").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.stems_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();

            if let Some(arr) = m.get("stems").and_then(|v| v.as_array()) {
                let is_ready = p.stems_status == "ready";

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

                        if !is_ready {
                            st.waveform_peaks.clear();
                        } else if let Some(wp) = sv.get("waveformPeaks") {
                            let peaks = parse_waveform_f32(wp);

                            if !peaks.is_empty() {
                                st.waveform_peaks = peaks;
                            }
                        }
                    }
                }
            } else if let Some(stems) = m.get("stems").and_then(|v| v.as_object()) {
                let is_ready = p.stems_status == "ready";

                for st in &mut p.stems {
                    let key = st.name.to_lowercase();

                    if let Some(sv) = stems.get(&key).or_else(|| stems.get(&st.name)) {
                        st.gain = sv.get("gain").and_then(|x| x.as_f64()).unwrap_or(st.gain);
                        st.muted = sv.get("muted").and_then(|x| x.as_bool()).unwrap_or(st.muted);
                        st.solo = sv.get("solo").and_then(|x| x.as_bool()).unwrap_or(st.solo);

                        if !is_ready {
                            st.waveform_peaks.clear();
                        } else if let Some(wp) = sv.get("waveformPeaks") {
                            let peaks = parse_waveform_f32(wp);

                            if !peaks.is_empty() {
                                st.waveform_peaks = peaks;
                            }
                        }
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
            sm.from_drums = m.get("fromDrums").and_then(|v| v.as_bool()).unwrap_or(false);
            true
        }
        "practiceToolTabLoaded" => {
            let p = &mut state.ext.practice;
            p.tab_id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            p.tab_file_name = m
                .get("fileName")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.tab"))
                .to_string();
            let raw_b64 = m.get("data").and_then(|v| v.as_str()).unwrap_or("");
            p.tab_data_len = (raw_b64.len() * 3) / 4;
            p.tab_data_base64 = raw_b64.to_string();
            p.tab_generation = p.tab_generation.wrapping_add(1).max(1);
            p.tab_tracks.clear();
            p.tab_track_idx = 0;
            p.tab_webview_unavailable = false;
            p.tab_error.clear();
            let msg = tr_args("app.loadedTablature", &[("tabFileName", &p.tab_file_name)]);
            state.set_toast(msg);
            true
        }
        "practiceToolTabFailed" => {
            let err = m
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.failedToLoadTablature"));
            state.ext.practice.tab_error = err.to_string();
            state.set_toast(tr_args("app.tabError", &[("err", &err)]));
            true
        }
        "runePracticeTabEvent" => {
            let p = &mut state.ext.practice;

            match m.get("event").and_then(|v| v.as_str()).unwrap_or("") {
                "tracks" => {
                    p.tab_tracks = m
                        .get("tracks")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|t| t.as_str().map(String::from))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();

                    if p.tab_track_idx >= p.tab_tracks.len() {
                        p.tab_track_idx = 0;
                    }

                    true
                }
                "seek" => {
                    if let Some(ms) = m.get("ms").and_then(|v| v.as_f64()) {
                        if ms.is_finite() && ms >= 0.0 && p.duration_sec > 0.0 {
                            let sec = (ms / 1000.0).clamp(0.0, p.duration_sec);
                            p.position_sec = sec;
                            p.pending_tab_seek_sec = Some(sec);
                            return true;
                        }
                    }

                    false
                }
                "error" => {
                    let err = m
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or(tr("app.failedToLoadTablature"));
                    p.tab_error = err.to_string();
                    true
                }
                "unavailable" => {
                    p.tab_webview_unavailable = true;
                    true
                }
                _ => false,
            }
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
                state.ext.riffs.capture.waveform_peaks =
                    w.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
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

            if let Some(bpm) = m.get("tempoBpm").and_then(|v| v.as_f64()) {
                c.tempo_bpm = bpm;
            }

            if let Some(bars) = m.get("bars").and_then(|v| v.as_i64()) {
                c.bars = bars as i32;
            }

            if let Some(dur) = m.get("fullDurationSec").and_then(|v| v.as_f64()) {
                c.full_duration_sec = dur;
            } else {
                let samples = m.get("capturedSamples").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let sr = m.get("sampleRate").and_then(|v| v.as_f64()).unwrap_or(48000.0).max(1.0);

                if samples > 0.0 {
                    c.full_duration_sec = samples / sr;
                }
            }

            c.start_ratio = m
                .get("trimStartRatio")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .clamp(0.0, 0.99);
            c.end_ratio = m
                .get("trimEndRatio")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .clamp(c.start_ratio + 0.01, 1.0);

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
                    .filter_map(|k| {
                        k.as_str()
                            .or_else(|| k.get("id").and_then(|x| x.as_str()))
                            .map(String::from)
                    })
                    .collect();

                if !parsed.is_empty() {
                    sg.keys = parsed;
                }
            }

            let parse_pairs = |key: &str| -> Vec<(String, String)> {
                m.get(key)
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|it| {
                                let id = it
                                    .get("id")
                                    .or_else(|| it.get("key"))
                                    .and_then(|x| x.as_str())?
                                    .to_string();
                                let name = it
                                    .get("name")
                                    .or_else(|| it.get("label"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or(&id)
                                    .to_string();
                                Some((id, name))
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let sc = parse_pairs("scales");

            if !sc.is_empty() {
                sg.scales = sc;
            }

            let ch = parse_pairs("chords");

            if !ch.is_empty() {
                sg.chords = ch;
            }

            let pr = parse_pairs("progressions");

            if !pr.is_empty() {
                sg.progressions = pr;
            }

            let tu = parse_pairs("tunings");

            if !tu.is_empty() {
                sg.tunings = tu;
            }

            true
        }
        "scaleGuideView" => {
            if let Some(view) = m.get("view").and_then(|v| v.as_object()) {
                let mut open_midis: Vec<i32> = Vec::new();

                if let Some(strings) = view.get("strings").and_then(|v| v.as_array()) {
                    let labels: Vec<String> = strings
                        .iter()
                        .filter_map(|s| {
                            s.get("name")
                                .or_else(|| s.get("label"))
                                .and_then(|x| x.as_str())
                                .map(String::from)
                        })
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

                if let Some(fr) = view.get("frets").and_then(|v| v.as_i64()) {
                    sg.neck_frets = fr.clamp(12, 30) as i32;
                }

                if let Some(dots) = view
                    .get("dots")
                    .or_else(|| view.get("notes"))
                    .and_then(|v| v.as_array())
                {
                    sg.dots = dots
                        .iter()
                        .map(|d| {
                            let st = d.get("string").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                            let fr = d.get("fret").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                            let midi = d
                                .get("midi")
                                .and_then(|x| x.as_i64())
                                .map(|m| m as i32)
                                .unwrap_or_else(|| midis.get(st.max(0) as usize).copied().unwrap_or(40) + fr);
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
                                note: d
                                    .get("note")
                                    .or_else(|| d.get("name"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                interval: d.get("interval").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                degree,
                                is_root: d
                                    .get("root")
                                    .or_else(|| d.get("isRoot"))
                                    .and_then(|x| x.as_bool())
                                    .unwrap_or(false),
                                is_chord_tone: d
                                    .get("chordTone")
                                    .or_else(|| d.get("isChordTone"))
                                    .and_then(|x| x.as_bool())
                                    .unwrap_or(false),
                                finger: d.get("finger").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                order: d.get("order").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                in_position: d.get("inPosition").and_then(|x| x.as_bool()).unwrap_or(true),
                            }
                        })
                        .collect();
                }

                if let Some(sn) = view
                    .get("tones")
                    .or_else(|| view.get("scaleNotes"))
                    .and_then(|v| v.as_array())
                {
                    sg.scale_notes = sn
                        .iter()
                        .filter_map(|x| {
                            x.as_str()
                                .or_else(|| x.get("name").and_then(|n| n.as_str()))
                                .map(String::from)
                        })
                        .collect();
                    sg.tones = sn
                        .iter()
                        .filter_map(|x| {
                            let name = x.get("name").and_then(|n| n.as_str())?.to_string();
                            Some(ScaleGuideToneInfo {
                                name,
                                interval: x.get("interval").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                degree: x.get("degree").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                pitch_class: x.get("pitchClass").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                is_root: x.get("root").and_then(|v| v.as_bool()).unwrap_or(false),
                            })
                        })
                        .collect();
                }

                sg.flats = view.get("flats").and_then(|v| v.as_bool()).unwrap_or(false);

                let parse_shape = |sh: &Value| -> Option<ScaleGuideShape> {
                    let frets: Vec<i32> = sh
                        .get("frets")?
                        .as_array()?
                        .iter()
                        .filter_map(|x| x.as_i64().map(|n| n as i32))
                        .collect();
                    let fingers: Vec<i32> = sh
                        .get("fingers")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect())
                        .unwrap_or_default();
                    let barres: Vec<ScaleGuideBarre> = sh
                        .get("barres")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|b| {
                                    Some(ScaleGuideBarre {
                                        fret: b.get("fret")?.as_i64()? as i32,
                                        from_string: b.get("fromString")?.as_i64()? as i32,
                                        to_string: b.get("toString")?.as_i64()? as i32,
                                        finger: b.get("finger").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(ScaleGuideShape {
                        frets,
                        fingers,
                        barres,
                        position: sh.get("position").and_then(|v| v.as_i64()).unwrap_or(1) as i32,
                        caged: sh.get("caged").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    })
                };

                let parse_run_notes = |arr: &Value| -> Vec<ScaleGuideRunNote> {
                    arr.as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|n| {
                                    Some(ScaleGuideRunNote {
                                        string: n.get("string")?.as_i64()? as i32,
                                        fret: n.get("fret")?.as_i64()? as i32,
                                        tone: n.get("tone").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                        name: n.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                        interval: n.get("interval").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                        is_root: n.get("root").and_then(|v| v.as_bool()).unwrap_or(false),
                                        finger: n.get("finger").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                };

                let parse_run_steps = |arr: &Value| -> Vec<ScaleGuideRunStep> {
                    arr.as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|st| {
                                    Some(ScaleGuideRunStep {
                                        note: st.get("note")?.as_u64()? as usize,
                                        stroke: st.get("stroke").and_then(|v| v.as_str()).unwrap_or("down").to_string(),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                };

                sg.run = view.get("run").and_then(|r| r.as_object()).map(|r| ScaleGuideRun {
                    name: r.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    start: r.get("start").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                    fret_from: r.get("fretFrom").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    fret_to: r.get("fretTo").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    notes: r.get("notes").map(&parse_run_notes).unwrap_or_default(),
                    steps: r.get("steps").map(&parse_run_steps).unwrap_or_default(),
                });

                sg.progression_run =
                    view.get("progressionRun")
                        .and_then(|r| r.as_object())
                        .map(|r| ScaleGuideProgRun {
                            name: r.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            slides: r.get("slides").and_then(|v| v.as_bool()).unwrap_or(false),
                            fret_from: r.get("fretFrom").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            fret_to: r.get("fretTo").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            notes: r.get("notes").map(&parse_run_notes).unwrap_or_default(),
                            steps: r.get("steps").map(&parse_run_steps).unwrap_or_default(),
                            bars: r
                                .get("bars")
                                .and_then(|v| v.as_array())
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|b| {
                                            Some(ScaleGuideProgBar {
                                                chord: b.get("chord")?.as_u64()? as usize,
                                                name: b.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                                numeral: b
                                                    .get("numeral")
                                                    .and_then(|v| v.as_str())
                                                    .unwrap_or("")
                                                    .to_string(),
                                                from: b.get("from").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                                                count: b.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                                                run: b.get("run").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                                fret_from: b.get("fretFrom").and_then(|v| v.as_i64()).unwrap_or(0)
                                                    as i32,
                                                fret_to: b.get("fretTo").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                                            })
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                        });

                sg.shapes = view
                    .get("shapes")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(&parse_shape).collect())
                    .unwrap_or_default();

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
                    sg.diatonic_details = dc
                        .iter()
                        .filter_map(|x| {
                            let name = x
                                .get("name")
                                .or_else(|| x.get("symbol"))
                                .and_then(|s| s.as_str())?
                                .to_string();
                            let num = x.get("numeral").and_then(|s| s.as_str()).unwrap_or("").to_string();
                            let qual = x.get("quality").and_then(|s| s.as_str()).unwrap_or("maj").to_string();
                            let root = x.get("rootPitchClass").and_then(|s| s.as_i64()).unwrap_or(0) as i32;
                            Some((name, num, qual, root))
                        })
                        .collect();
                }

                if let Some(arp) = view.get("arpeggio").and_then(|v| v.as_object()) {
                    if let Some(sc) = arp.get("stringChoices").and_then(|v| v.as_array()) {
                        sg.arpeggio_string_choices = sc.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect();
                    }

                    if let Some(chosen) = arp.get("strings").and_then(|v| v.as_i64()) {
                        sg.arpeggio_strings = chosen as i32;
                    }
                }

                // A view with no progression or no shapes (another mode) leaves no strip or chord box.
                if !view.get("progression").is_some_and(|v| v.is_object()) {
                    sg.progression_chords.clear();
                    sg.progression_chord_items.clear();
                    sg.progression_step = 0;
                    sg.progression_anchor_step = 0;
                }

                if !view
                    .get("shapes")
                    .and_then(|v| v.as_array())
                    .is_some_and(|a| !a.is_empty())
                {
                    sg.current_chord_frets.clear();
                }

                if let Some(prog) = view.get("progression").and_then(|v| v.as_object()) {
                    if let Some(chords) = prog.get("chords").and_then(|v| v.as_array()) {
                        sg.progression_chords = chords
                            .iter()
                            .filter_map(|c| {
                                c.as_str()
                                    .or_else(|| c.get("name").and_then(|s| s.as_str()))
                                    .or_else(|| c.get("numeral").and_then(|s| s.as_str()))
                                    .map(String::from)
                            })
                            .collect();
                        sg.progression_chord_items = chords
                            .iter()
                            .filter_map(|c| {
                                let name = c.get("name").and_then(|s| s.as_str())?.to_string();
                                Some(ScaleGuideProgChord {
                                    name,
                                    numeral: c.get("numeral").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                                    root_pc: c.get("rootPitchClass").and_then(|s| s.as_i64()).unwrap_or(0) as i32,
                                    shape: c.get("shape").and_then(&parse_shape),
                                    position: c.get("position").and_then(|s| s.as_i64()).unwrap_or(0) as i32,
                                })
                            })
                            .collect();
                    }

                    if let Some(st) = prog.get("step").and_then(|v| v.as_i64()) {
                        sg.progression_step = st as i32;
                    }

                    if let Some(anchor) = prog.get("anchorStep").and_then(|v| v.as_i64()) {
                        sg.progression_anchor_step = anchor.max(0) as i32;
                    } else {
                        sg.progression_anchor_step = 0;
                    }
                }

                // The positions on offer, as the web UI's Position row (positionsView.ts) lists them.
                {
                    let mode = view
                        .get("mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or(sg.mode.as_str())
                        .to_string();
                    let list = |k: &str| view.get(k).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    sg.position_titles = if mode == "chord" {
                        list("shapes")
                            .iter()
                            .enumerate()
                            .map(
                                |(i, sh)| match sh.get("caged").and_then(|v| v.as_str()).filter(|c| !c.is_empty()) {
                                    Some(c) => tr_args("common.shape3", &[("caged", &c)]),
                                    None => tr_args("common.shape2", &[("value", &(i + 1))]),
                                },
                            )
                            .collect()
                    } else if mode == "arpeggio" {
                        view.get("arpeggio")
                            .and_then(|a| a.get("runs"))
                            .and_then(|v| v.as_array())
                            .map(|runs| {
                                runs.iter()
                                    .enumerate()
                                    .map(|(i, r)| {
                                        let name = r.get("name").and_then(|v| v.as_str()).unwrap_or(tr("app.run"));

                                        match r.get("fretFrom").and_then(|v| v.as_i64()) {
                                            Some(f) => tr_args("app.fret2", &[("name", &name), ("value", &f)]),
                                            None => tr_args("app.run2", &[("value", &(i + 1))]),
                                        }
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    } else {
                        list("positions")
                            .iter()
                            .enumerate()
                            .map(|(i, p)| {
                                match (
                                    p.get("fretFrom").and_then(|v| v.as_i64()),
                                    p.get("fretTo").and_then(|v| v.as_i64()),
                                ) {
                                    (Some(a), Some(b)) => tr_args(
                                        "app.positionFrets",
                                        &[("value", &(i + 1)), ("value2", &a), ("value3", &b)],
                                    ),
                                    _ => tr_args("app.position", &[("value", &(i + 1))]),
                                }
                            })
                            .collect()
                    };

                    sg.position_hints = if mode == "chord" {
                        list("shapes")
                            .iter()
                            .map(|sh| sh.get("caged").and_then(|v| v.as_str()).unwrap_or("").to_string())
                            .collect()
                    } else if mode == "arpeggio" {
                        view.get("arpeggio")
                            .and_then(|a| a.get("runs"))
                            .and_then(|v| v.as_array())
                            .map(|runs| {
                                runs.iter()
                                    .map(|r| r.get("start").and_then(|v| v.as_str()).unwrap_or("").to_string())
                                    .collect()
                            })
                            .unwrap_or_default()
                    } else {
                        Vec::new()
                    };

                    let max_pos = sg.position_titles.len() as i32;
                    let view_pos = view.get("position").and_then(|v| v.as_i64()).map(|p| p.max(0) as i32);
                    let anchor_pos = view
                        .get("progression")
                        .and_then(|p| p.get("anchorPosition"))
                        .and_then(|v| v.as_i64())
                        .map(|p| p.max(0) as i32);

                    if let Some(ap) = anchor_pos {
                        sg.position = ap;
                    } else if let Some(vp) = view_pos {
                        sg.position = vp.min(max_pos);
                    }

                    if let Some(vp) = view_pos {
                        sg.view_position = vp.min(max_pos);
                    } else {
                        sg.view_position = sg.position.min(max_pos);
                    }
                }

                if let Some(shapes) = view.get("shapes").and_then(|v| v.as_array()) {
                    let shape_idx = sg.view_position.saturating_sub(1).max(0) as usize;

                    if let Some(sh) = shapes.get(shape_idx).or_else(|| shapes.first()) {
                        if let Some(frets) = sh.get("frets").and_then(|v| v.as_array()) {
                            sg.current_chord_frets =
                                frets.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect();
                        }
                    }
                }

                {
                    let s_of = |v: Option<&serde_json::Value>, k: &str| {
                        v.and_then(|o| o.get(k))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string()
                    };
                    let scale_o = view.get("scale").filter(|v| v.is_object());
                    let chord_o = view.get("chord").filter(|v| v.is_object());
                    sg.steps = s_of(scale_o, "steps");
                    let vmode = view
                        .get("mode")
                        .and_then(|v| v.as_str())
                        .unwrap_or(sg.mode.as_str())
                        .to_string();
                    sg.summary_name = if vmode == "scale" {
                        s_of(scale_o, "name")
                    } else {
                        let (n, q) = (s_of(chord_o, "name"), s_of(chord_o, "quality"));

                        if q.is_empty() { n } else { format!("{n} · {q}") }
                    };
                    sg.progression_next = s_of(view.get("progression").filter(|v| v.is_object()), "next");
                    sg.arpeggio_advice = s_of(view.get("arpeggio").filter(|v| v.is_object()), "advice");
                    sg.tone_intervals = view
                        .get("tones")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().map(|x| s_of(Some(x), "interval")).collect())
                        .unwrap_or_default();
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
                        let name = b
                            .get("name")
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.bank2"))
                            .to_string();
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
            let raw_ch = m.get("channel").and_then(|v| v.as_i64()).unwrap_or(-1);
            let ch_disp = if let Some(lbl) = m.get("channelLabel").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                lbl.to_string()
            } else if raw_ch < 0 {
                tr("common.any").to_string()
            } else {
                format!("{}", raw_ch + 1)
            };

            let ev_type = match m.get("eventType") {
                Some(Value::String(s)) if !s.is_empty() => s.as_str(),
                Some(Value::Number(n)) => match n.as_i64().unwrap_or(0) {
                    1 => "PC",
                    2 => "NoteOn",
                    3 => "NoteOff",
                    4 => "PB",
                    _ => "CC",
                },
                _ => "CC",
            };

            let cc = m
                .get("controller")
                .or_else(|| m.get("data1"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            state.set_toast(tr_args(
                "app.midiLearnedCh",
                &[("chDisp", &ch_disp), ("evType", &ev_type), ("value", &cc)],
            ));
            true
        }
        "midiLog" => {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let total_s = (secs / 1000) % 86400;
            let hh = total_s / 3600;
            let mm = (total_s / 60) % 60;
            let ss = total_s % 60;
            let ms = secs % 1000;
            let raw_ch = m.get("channel").and_then(|v| v.as_i64()).unwrap_or(0);
            let ch_1based = m
                .get("channelLabel")
                .and_then(|v| v.as_str())
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or_else(|| (raw_ch as i32) + 1);
            state.ext.automation.midi_log.push(MidiLogEntry {
                timestamp: format!("{hh:02}:{mm:02}:{ss:02}.{ms:03}"),
                midi_type: m.get("midiType").and_then(|v| v.as_str()).unwrap_or("CC").to_string(),
                channel: ch_1based,
                data1: m.get("data1").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                data2: m.get("data2").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            });

            if state.ext.automation.midi_log.len() > 200 {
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

                    if k == app_config::RESOURCES_FAVORITES {
                        if let Some(arr) = val.as_array() {
                            state.ext.resource_favorites =
                                arr.iter().filter_map(|x| x.as_str().map(String::from)).collect();
                        }
                    }

                    let mut single = serde_json::Map::new();
                    single.insert(k.to_string(), val.clone());
                    sync_settings_to_ext(&single, state);
                }
            }

            true
        }
        "updateCheckResult" => {
            let ai = &mut state.ext.app_info;
            ai.update_checking = false;
            ai.update_checked = true;
            ai.update_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let avail = m.get("available").and_then(|v| v.as_bool()).unwrap_or(false);
            let force = m.get("force").and_then(|v| v.as_bool()).unwrap_or(false);

            if avail {
                ai.update_available_version = m
                    .get("latestVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ai.update_url = m.get("downloadUrl").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ai.update_notes = m.get("releaseNotes").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let msg = tr_args("app.updateAvailableV", &[("version", &ai.update_available_version)]);
                state.set_toast(msg);
            } else if force {
                if !ai.update_error.is_empty() {
                    let msg = tr_args("app.updateCheckFailed", &[("updateError", &ai.update_error)]);
                    state.set_toast(msg);
                } else {
                    state.set_toast(tr("app.youAreRunningTheLatest").to_string());
                }
            }

            true
        }
        "compositeLibrary" => {
            if let Some(arr) = m.get("definitions").and_then(|v| v.as_array()) {
                state.ext.composites = parse_composite_library(arr);
            }

            true
        }
        "compositeDefinitionAdded" => {
            if let Some(def_v) = m.get("definition") {
                let parsed = parse_composite_library(std::slice::from_ref(def_v));

                if let Some(def) = parsed.into_iter().next() {
                    if let Some(pos) = state.ext.composites.iter().position(|c| c.id == def.id) {
                        state.ext.composites[pos] = def;
                    } else {
                        state.ext.composites.push(def);
                    }

                    state.set_toast(tr("app.compositeEffectSaved").to_string());
                }
            }

            true
        }
        "compositeDefinitionRemoved" => {
            if let Some(id) = m.get("id").and_then(|v| v.as_str()) {
                state.ext.composites.retain(|c| c.id != id);
                state.set_toast(tr("app.compositeEffectDeleted").to_string());
            }

            true
        }
        "customEffectLibrary" => {
            if let Some(arr) = m.get("entries").and_then(|v| v.as_array()) {
                state.ext.custom_effects = parse_custom_effect_library(arr);
            }

            true
        }
        "customEffectSaved" => {
            let name = m
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.customEffect"));
            state.set_toast(tr_args("app.savedCustomEffect", &[("name", &name)]));
            true
        }
        "layoutImagesLoaded" => {
            if let Some(arr) = m.get("images").and_then(|v| v.as_array()) {
                state.ext.layout_images = arr
                    .iter()
                    .filter_map(|iv| {
                        let id = iv
                            .get("imageId")
                            .or_else(|| iv.get("id"))
                            .and_then(|x| x.as_str())?
                            .to_string();
                        Some(LayoutImageRef {
                            id,
                            file_name: iv.get("fileName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            url: iv.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            category: iv
                                .get("category")
                                .and_then(|x| x.as_str())
                                .unwrap_or("general")
                                .to_string(),
                            factory: iv.get("factory").and_then(|x| x.as_bool()).unwrap_or(false),
                            license: iv.get("license").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            credit: iv.get("credit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        })
                    })
                    .collect();
            }

            true
        }
        "layoutImageSelected" => {
            if let Some(id) = m.get("imageId").and_then(|v| v.as_str()) {
                let img = LayoutImageRef {
                    id: id.to_string(),
                    file_name: m.get("fileName").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    url: m.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    category: m
                        .get("category")
                        .and_then(|x| x.as_str())
                        .unwrap_or("general")
                        .to_string(),
                    factory: m.get("factory").and_then(|x| x.as_bool()).unwrap_or(false),
                    license: String::new(),
                    credit: String::new(),
                };

                if !state.ext.layout_images.iter().any(|x| x.id == img.id) {
                    state.ext.layout_images.push(img);
                }

                state.set_toast(tr_args("app.addedLayoutImage", &[("value", &id)]));
            }

            true
        }
        "layoutSaved" => {
            let lid = m.get("layoutId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            state.ext.layout_save_status = Some(Ok(lid));
            state.set_toast(tr("common.layoutSaved").to_string());
            true
        }
        "generatedCustomEffectBundleExported" => {
            let p = m.get("path").and_then(|v| v.as_str()).unwrap_or("bundle");
            state.set_toast(tr_args("app.exportedCustomEffectBundle", &[("value", &p)]));
            true
        }
        "layoutSaveFailed"
        | "layoutImportFailed"
        | "layoutExportFailed"
        | "blendExportFailed"
        | "generatedCustomEffectBundleExportFailed"
        | "resourceImportFailed"
        | "toneSharingPackDeleteFailed"
        | "riffExportFailed"
        | "resourceDeleteFailed" => {
            let msg = m
                .get("detail")
                .or_else(|| m.get("message"))
                .or_else(|| m.get("error"))
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.operationFailed"));

            if msg_type == "layoutSaveFailed" {
                state.ext.layout_save_status = Some(Err(msg.to_string()));
            }

            if msg_type == "resourceImportFailed" {
                let rid = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");

                if !rid.is_empty() {
                    if let Some(pb) = state.ext.pending_blend_import.as_mut() {
                        pb.expected_req_ids.retain(|id| id != rid);

                        if pb.expected_req_ids.is_empty() && pb.imported_model_ids.is_empty() {
                            state.ext.pending_blend_import = None;
                        }
                    }

                    if state
                        .ext
                        .pending_resource_assign
                        .as_ref()
                        .is_some_and(|p| p.request_id == rid)
                    {
                        state.ext.pending_resource_assign = None;
                    }

                    state.ext.missing_importing.remove(rid);
                } else {
                    state.ext.pending_resource_assign = None;
                }
            }

            state.set_toast(msg);
            true
        }
        "presetArchivePreviewFailed" => {
            let msg = m
                .get("detail")
                .or_else(|| m.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.previewFailed"));
            let item = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");

            if !item.is_empty() && item != state.ext.previewing_community_item_id {
                // A preview already stopped or replaced by another: nothing of it is showing.
                if state.ext.preview_cancelled.as_ref().is_some_and(|(id, _)| id == item) {
                    state.ext.preview_cancelled = None;
                }

                return true;
            }

            // Back to the preview still loaded, if any, which Stop still undoes; else nothing
            // changed, and there is nothing to restore.
            match state.ext.previewing_community_confirmed.clone() {
                Some((id, title)) => {
                    state.ext.previewing_community_item_id = id;
                    state.ext.previewing_community_title = title;
                }
                None => {
                    state.ext.previewing_community_title.clear();
                    state.ext.previewing_community_item_id.clear();
                    state.ext.prior_preset_before_preview.clear();
                }
            }

            state.set_toast(msg);
            true
        }
        "riffExported" => {
            let p = m.get("path").and_then(|v| v.as_str()).unwrap_or("WAV");
            state.set_toast(tr_args("app.exportedRiff", &[("value", &p)]));
            true
        }
        "uiBackgroundImageSelected" => {
            if let Some(url) = m.get("url").or_else(|| m.get("path")).and_then(|v| v.as_str()) {
                state.ext.visualizer_bg_image = url.to_string();
                state
                    .ext
                    .app_settings
                    .insert(app_config::UI_VISUALIZER_BACKGROUND_IMAGE.to_string(), json!(url));
                state.set_toast(tr("app.effectPanelBackgroundUpdated"));
            }

            true
        }
        "compositeEditState" => {
            state.ext.composite_edit.active = m.get("active").and_then(|v| v.as_bool()).unwrap_or(true);
            state.ext.composite_edit.composite_id = m
                .get("compositeId")
                .or_else(|| m.get("id"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            state.ext.composite_edit.name = m
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.compositeEffect2"))
                .to_string();
            state.ext.composite_edit.dirty = m.get("dirty").and_then(|v| v.as_bool()).unwrap_or(false);
            true
        }
        "compositeEditModeExited" => {
            state.ext.composite_edit = CompositeEditState::default();
            true
        }
        // The engine's catch-up after a shared change: `appSettings`, `uiSettings`, `blendLibrary`
        // and `customEffectLibrary` (PluginControllerSharedSync.cpp). `sharedSyncUpdated` (a list
        // of changed domains) is answered in protocol.rs, which can send the re-requests.
        "sharedSyncState" => {
            if let Some(settings) = m.get("appSettings").and_then(|v| v.as_object()) {
                for (k, v) in settings {
                    state.ext.app_settings.insert(k.clone(), v.clone());
                }

                sync_settings_to_ext(settings, state);
            }

            if let Some(ui) = m.get("uiSettings").and_then(|v| v.as_object()) {
                apply_ui_settings_obj(ui, state);
            }

            if let Some(blends) = m.get("blendLibrary").and_then(|v| v.as_array()) {
                state.ext.blends = parse_blend_library(blends, &state.resources);
            }

            if let Some(ce) = m.get("customEffectLibrary").and_then(|v| v.as_array()) {
                state.ext.custom_effects = parse_custom_effect_library(ce);
            }

            true
        }
        "resourceRemoved" => {
            if let Some(rid) = m.get("resourceId").or_else(|| m.get("id")).and_then(|v| v.as_str()) {
                for list in state.resources.values_mut() {
                    list.retain(|r| r.id != rid);
                }

                state.set_toast(tr("app.resourceRemoved"));
            }

            true
        }
        "resourceCleanupResult" => {
            // Engine reply: `removed`, `skipped` (not the app's, or not found) and `skippedUsed`
            // (PluginControllerResources.cpp, HandleCleanupResourceLibraryRequest).
            let removed = m.get("removed").and_then(|v| v.as_u64()).unwrap_or(0);
            let used = m.get("skippedUsed").and_then(|v| v.as_u64()).unwrap_or(0);
            let mut msg = if removed == 0 {
                tr("app.nothingWasRemoved").to_string()
            } else {
                tr_args("app.removedUnusedModelSAnd", &[("removed", &removed)])
            };

            if used > 0 {
                msg.push_str(&tr_args("app.keptInUse", &[("used", &used)]));
            }

            state.ext.resource_cleanup_summary = msg.clone();
            state.set_toast(msg);
            true
        }
        "resourceUsageInfo" => {
            // Engine sends the uses as `uses: [{kind, id, name, effectType?}]`, keyed by `id`.
            let uses: Vec<(String, String)> = m
                .get("uses")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .map(|u| {
                            (
                                u.get("kind").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                                u.get("name").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            state.ext.resource_usage_id = m.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            state.ext.resource_usage_text = if uses.is_empty() {
                tr("app.notUsedByAnySaved").to_string()
            } else {
                let names: Vec<String> = uses
                    .iter()
                    .take(6)
                    .map(|(kind, name)| {
                        let n = if name.is_empty() { "(unnamed)" } else { name.as_str() };

                        if kind.is_empty() || kind == "preset" {
                            n.to_string()
                        } else {
                            format!("{n} ({kind})")
                        }
                    })
                    .collect();
                let more = if uses.len() > 6 {
                    tr_args("app.andMore", &[("count", &(uses.len() - 6))])
                } else {
                    String::new()
                };
                tr_args(
                    "app.usedBy",
                    &[("count", &uses.len()), ("names", &names.join(", ")), ("more", &more)],
                )
            };
            true
        }
        "resourceFolderListing" => {
            if let Some(path) = m.get("path").and_then(|v| v.as_str()) {
                state.ext.folder_browser_path = path.to_string();
            }

            state.ext.folder_browser_dirs = m
                .get("directories")
                .or_else(|| m.get("folders"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|d| {
                            let name = d.get("name").and_then(|x| x.as_str())?.to_string();
                            let p = d.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            Some((name, p))
                        })
                        .collect()
                })
                .unwrap_or_default();
            state.ext.folder_browser_files = m
                .get("files")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|fv| {
                            let name = fv.get("name").and_then(|x| x.as_str())?.to_string();
                            let path = fv.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let rt = fv
                                .get("resourceType")
                                .and_then(|x| x.as_str())
                                .unwrap_or("nam")
                                .to_string();
                            Some(LocalIndexEntry {
                                display_name: name.clone(),
                                name,
                                path,
                                resource_type: rt,
                                size_bytes: fv.get("sizeBytes").and_then(|x| x.as_u64()).unwrap_or(0),
                                already_in_library: fv
                                    .get("alreadyInLibrary")
                                    .and_then(|x| x.as_bool())
                                    .unwrap_or(false),
                                library_id: fv.get("libraryId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                architecture_version: fv
                                    .get("architectureVersion")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                ..Default::default()
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            true
        }
        "layoutImported" => {
            if let Some(lv) = m.get("layout").filter(|v| v.is_object()) {
                let et = m
                    .get("effectType")
                    .or_else(|| lv.get("effectType"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let lid = m
                    .get("layoutId")
                    .or_else(|| lv.get("layoutId"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                state.ext.pending_imported_layout = Some((et, lid, lv.clone()));
            }

            state.set_toast(tr("common.layoutImported"));
            true
        }
        "presetValidationResult" => {
            let valid = m.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
            let errors = m
                .get("errors")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default();
            let pretty = m
                .get("json")
                .and_then(|v| serde_json::to_string_pretty(v).ok())
                .unwrap_or_default();
            state.ext.preset_validation = Some((valid, errors, pretty));
            true
        }
        "presetCleanupResult" => {
            state.ext.preset_cleanup_report = m
                .get("report")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default();
            state.ext.preset_cleanup_cleaned = m.get("cleaned").cloned();

            if let Some(pretty) = m.get("cleaned").and_then(|v| serde_json::to_string_pretty(v).ok()) {
                state.ext.preset_validation = Some((true, Vec::new(), pretty));
            }

            if let Some(first) = state.ext.preset_cleanup_report.first() {
                state.set_toast(first.clone());
            }

            true
        }
        "presetDuplicated" => {
            let name = m.get("name").and_then(|v| v.as_str()).unwrap_or(tr("common.preset"));
            state.set_toast(tr_args("app.duplicated", &[("name", &name)]));
            true
        }
        "resourceTagFacets" => {
            state.ext.resource_tag_facets = m
                .get("tags")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| {
                            Some((
                                x.get("tag")?.as_str()?.to_string(),
                                x.get("count").and_then(|c| c.as_i64()).unwrap_or(0),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default();
            state.ext.resource_tag_merges = m
                .get("mergeSuggestions")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| {
                            let canonical = x.get("canonical")?.as_str()?.to_string();
                            let variants = x
                                .get("variants")?
                                .as_array()?
                                .iter()
                                .filter_map(|v| {
                                    Some((
                                        v.get("tag")?.as_str()?.to_string(),
                                        v.get("count").and_then(|c| c.as_i64()).unwrap_or(0),
                                    ))
                                })
                                .collect();
                            Some((canonical, variants))
                        })
                        .collect()
                })
                .unwrap_or_default();
            true
        }
        "resourceGroupDeleted" => {
            let del = m.get("deletedCount").and_then(|v| v.as_i64()).unwrap_or(0);
            let skipped = m.get("skippedInUseCount").and_then(|v| v.as_i64()).unwrap_or(0);

            if skipped > 0 {
                state.set_toast(format!("Deleted {del} unused resource(s); {skipped} in use kept"));
            } else {
                state.set_toast(tr_args("app.deletedUnusedResourceS", &[("del", &del)]));
            }

            true
        }
        "midiLearnArmed" => {
            if let Some(sid) = m.get("slotId").and_then(|v| v.as_str()) {
                state.ext.automation.midi_learn_slot_id = sid.to_string();
            }

            true
        }
        "collectionUsage" => {
            state.ext.collection_usage.clear();
            state.ext.collection_usage_checked = true;
            let mut in_use_items: usize = 0;

            for (kind, key) in [("blend", "blends"), ("composite", "composites"), ("layout", "layouts")] {
                if let Some(obj) = m.get(key).and_then(|v| v.as_object()) {
                    for (id, u) in obj {
                        let in_use = u.get("inUse").and_then(|v| v.as_bool()).unwrap_or(false);
                        let count = u.get("count").and_then(|v| v.as_i64()).unwrap_or(0);
                        let used_by = u
                            .get("usedBy")
                            .and_then(|v| v.as_array())
                            .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                            .unwrap_or_default();

                        if in_use {
                            in_use_items += 1;
                        }

                        state
                            .ext
                            .collection_usage
                            .insert(format!("{kind}:{id}"), (in_use, count, used_by));
                    }
                }
            }

            if in_use_items > 0 {
                state.set_toast(tr_args("settings.usageCheckedInUse", &[("count", &in_use_items)]));
            } else {
                state.set_toast(tr("settings.usageCheckedNone"));
            }

            true
        }
        "blendToolResult" => {
            state.ext.blend_tool_result = Some(m.clone());
            true
        }
        "layoutPreferenceResult" => {
            if let Some(arr) = m.get("rules").and_then(|v| v.as_array()) {
                state.ext.layout_preference_rules = arr.clone();
            }

            if let Some(lid) = m.get("resolvedLayoutId").and_then(|v| v.as_str()) {
                let note = m.get("sourceNote").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let kws = m
                    .get("suggestedKeywords")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                state.ext.resolved_layout_pref = Some((lid.to_string(), note, kws));
            }

            true
        }
        "toneSharingResult" => {
            state.ext.last_tone_sharing_result = Some(m.clone());
            let action = m.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let ok = m.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);

            if ok {
                match action {
                    "getConsent" => {
                        let accepted = m
                            .get("data")
                            .and_then(|d| d.get("accepted").or_else(|| d.get("consented")))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        state.ext.community_consent_accepted = Some(accepted);
                    }
                    "acceptConsent" => {
                        state.ext.community_consent_accepted = Some(true);
                        state.set_toast(tr("app.communitySharingTermsAccepted"));
                    }
                    "fetchItemDetail" => {
                        let resp_item_id = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");
                        let matches_open = state
                            .ext
                            .community_item_detail
                            .as_ref()
                            .is_some_and(|c| resp_item_id.is_empty() || c.id == resp_item_id);

                        if matches_open {
                            let data = m.get("data").unwrap_or(m);
                            // Enrich the open community item with full API metadata (bio, counts, moderation note, etc.).
                            let item_obj = data
                                .get("item")
                                .filter(|v| v.is_object())
                                .or_else(|| data.get("data").and_then(|d| d.get("item")).filter(|v| v.is_object()))
                                .or_else(|| data.is_object().then_some(data));

                            if let (Some(dst), Some(src)) = (state.ext.community_item_detail.as_mut(), item_obj) {
                                if let Some(s) = src
                                    .get("title")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.title = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("description")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.description = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("creatorDisplayName")
                                    .or_else(|| src.get("creatorName"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_name = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("creatorProfileHandle")
                                    .or_else(|| src.get("creatorHandle"))
                                    .or_else(|| src.get("profileHandle"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_handle = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("creatorAvatarUrl")
                                    .or_else(|| src.get("avatarUrl"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_avatar_url = resolve_tone_sharing_url(s);
                                }

                                if let Some(s) = src
                                    .get("creatorBio")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.creator_bio = s.to_string();
                                }

                                if let Some(n) = src
                                    .get("downloadCount")
                                    .or_else(|| src.get("downloadsCount"))
                                    .or_else(|| src.get("downloads"))
                                    .and_then(|v| v.as_i64())
                                {
                                    dst.downloads = n;
                                }

                                if let Some(n) = src
                                    .get("favoriteCount")
                                    .or_else(|| src.get("favoritesCount"))
                                    .and_then(|v| v.as_i64())
                                {
                                    dst.favorites = n;
                                }

                                if let Some(r) = src
                                    .get("averageRating")
                                    .or_else(|| src.get("rating"))
                                    .and_then(|v| v.as_f64())
                                {
                                    dst.rating = r;
                                }

                                if let Some(n) = src.get("ratingCount").and_then(|v| v.as_i64()) {
                                    dst.rating_count = n;
                                }

                                if let Some(s) = src
                                    .get("moderationStatus")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.moderation_status = s.to_string();
                                }

                                if let Some(s) = src
                                    .get("moderationNote")
                                    .and_then(|n| n.get("notes"))
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                {
                                    dst.moderation_note = s.to_string();
                                }

                                if let Some(f) = src.get("featured").and_then(|v| v.as_bool()) {
                                    dst.featured = f;
                                }

                                if let Some(arr) = src.get("tags").and_then(|v| v.as_array()) {
                                    let tags: Vec<String> =
                                        arr.iter().filter_map(|t| t.as_str().map(String::from)).collect();

                                    if !tags.is_empty() {
                                        dst.tags = tags;
                                    }
                                }
                            }

                            let detail = &mut state.ext.community_item_detail_data;
                            detail.loading = false;
                            detail.error.clear();
                            detail.resource_names.clear();
                            detail.blend_names.clear();
                            detail.bundled_resource_ids.clear();
                            detail.remote_resource_names.clear();

                            let root = data
                                .get("parsedPreset")
                                .filter(|v| v.is_object())
                                .or_else(|| m.get("preset").filter(|v| v.is_object()));

                            if let Some(root) = root {
                                if let Some(arr) = root.get("resources").and_then(|v| v.as_array()) {
                                    for entry in arr {
                                        if let Some(id) =
                                            entry.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
                                        {
                                            detail.bundled_resource_ids.insert(id.to_string());
                                            let label = entry
                                                .get("name")
                                                .and_then(|v| v.as_str())
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty())
                                                .or_else(|| {
                                                    entry
                                                        .get("source")
                                                        .and_then(|s| s.get("name"))
                                                        .and_then(|v| v.as_str())
                                                        .map(str::trim)
                                                        .filter(|s| !s.is_empty())
                                                })
                                                .or_else(|| {
                                                    entry
                                                        .get("fileName")
                                                        .and_then(|v| v.as_str())
                                                        .map(str::trim)
                                                        .filter(|s| !s.is_empty())
                                                });

                                            if let Some(lbl) = label {
                                                detail.resource_names.insert(id.to_string(), lbl.to_string());
                                            }
                                        }
                                    }
                                }

                                if let Some(arr) = root.get("remoteResources").and_then(|v| v.as_array()) {
                                    for entry in arr {
                                        if let Some(id) =
                                            entry.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
                                        {
                                            let label = entry
                                                .get("name")
                                                .and_then(|v| v.as_str())
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty())
                                                .or_else(|| {
                                                    entry
                                                        .get("title")
                                                        .and_then(|v| v.as_str())
                                                        .map(str::trim)
                                                        .filter(|s| !s.is_empty())
                                                });

                                            if let Some(lbl) = label {
                                                detail.remote_resource_names.insert(id.to_string(), lbl.to_string());
                                                detail
                                                    .resource_names
                                                    .entry(id.to_string())
                                                    .or_insert_with(|| lbl.to_string());
                                            }
                                        }
                                    }
                                }

                                if let Some(arr) = root.get("blends").and_then(|v| v.as_array()) {
                                    for entry in arr {
                                        if let (Some(id), Some(name)) = (
                                            entry.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()),
                                            entry
                                                .get("name")
                                                .and_then(|v| v.as_str())
                                                .map(str::trim)
                                                .filter(|s| !s.is_empty()),
                                        ) {
                                            detail.blend_names.insert(id.to_string(), name.to_string());
                                        }
                                    }
                                }

                                let preset_obj = root
                                    .get("preset")
                                    .filter(|v| v.is_object())
                                    .or_else(|| {
                                        root.get("presets")
                                            .and_then(|v| v.as_array())
                                            .and_then(|a| a.first())
                                            .filter(|v| v.is_object())
                                    })
                                    .unwrap_or(root);
                                detail.preset = Some(crate::protocol::parse_preset(preset_obj));
                            } else {
                                detail.preset = None;
                                detail.error = tr("presets.signalChainDataUnavailable").to_string();
                            }
                        }
                    }
                    "savePack" => {
                        state.ext.community_pack_save_busy = false;
                        state.ext.community_pack_saved_close = true;
                        let title = m
                            .get("data")
                            .and_then(|d| d.get("pack").or(Some(d)))
                            .and_then(|p| p.get("title"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");

                        if !title.is_empty() {
                            state.set_toast(tr_args("tones.savingPack", &[("title", &title)]));
                        }
                    }
                    "updateProfile" => {
                        state.ext.community_profile_save_busy = false;
                        state.ext.community_profile_saved_close = true;

                        if let Some(u) = m
                            .get("data")
                            .and_then(|d| d.get("user").or(Some(d)))
                            .and_then(|v| v.as_object())
                        {
                            let dn = u
                                .get("displayName")
                                .or_else(|| u.get("handle"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string();
                            let bio = u.get("bio").and_then(|x| x.as_str()).unwrap_or("").to_string();

                            if !dn.is_empty() {
                                state.ext.community_account_name = dn.clone();
                            }

                            if let Some(existing) = state.ext.community_user.as_mut() {
                                if !dn.is_empty() {
                                    existing.display_name = dn;
                                }

                                existing.bio = bio;
                            }
                        }

                        state.set_toast(tr("tones.updatedCreatorProfile"));
                    }
                    _ => {}
                }
            } else {
                if action == "savePack" {
                    state.ext.community_pack_save_busy = false;
                } else if action == "updateProfile" {
                    state.ext.community_profile_save_busy = false;
                } else if action == "fetchItemDetail" {
                    let resp_item_id = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");

                    if state
                        .ext
                        .community_item_detail
                        .as_ref()
                        .is_some_and(|c| resp_item_id.is_empty() || c.id == resp_item_id)
                    {
                        state.ext.community_item_detail_data.loading = false;
                        let err = m.get("error").and_then(|v| v.as_str()).unwrap_or("");
                        state.ext.community_item_detail_data.error = if err.is_empty() {
                            tr("presets.couldNotLoadSignalChain2").to_string()
                        } else {
                            tr_args("presets.couldNotLoadSignalChain", &[("message", &err)])
                        };
                    }
                }
            }

            if let Some(err) = m.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                state.set_toast(err);
            }

            true
        }
        "tone3000Result" => {
            state.ext.last_tone3000_result = Some(m.clone());

            if let Some(err) = m.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                state.set_toast(err);
            }

            true
        }
        "jamBackingResult" => {
            state.ext.last_jam_backing_result = Some(m.clone());

            if let Some(err) = m.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                state.set_toast(err);
            }

            true
        }
        "layoutExportSaved" | "blendExportSaved" | "debugSnapshotWritten" => {
            let p = m.get("path").and_then(|v| v.as_str()).unwrap_or(tr("common.saved"));
            state.set_toast(tr_args("app.saved", &[("value", &p)]));
            true
        }
        "installedPresetArchiveDeleted" => {
            if let Some(id) = m.get("packId").or_else(|| m.get("id")).and_then(|v| v.as_str()) {
                state.ext.community_items.retain(|c| c.id != id);
            }

            state.set_toast(tr("app.uninstalledCommunityPresetPack"));
            true
        }
        "toneSharingPresetArchives" => {
            let expected_req = format!(
                "ts-pub-{}-{}",
                state.ext.community_publish_gen, state.ext.community_publish.preset_id
            );
            let got_req = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");

            if !got_req.is_empty() && got_req != expected_req {
                return true;
            }

            let pub_st = &mut state.ext.community_publish;

            if let Some(err) = m.get("error").and_then(|v| v.as_str()) {
                pub_st.step = "error".to_string();
                pub_st.error = err.to_string();
            } else {
                pub_st.public_b64 = m.get("publicBase64").and_then(|v| v.as_str()).unwrap_or("").to_string();
                pub_st.private_b64 = m
                    .get("privateBase64")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                pub_st.step = "uploading".to_string();
                pub_st.error.clear();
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

            if let Some(v) = m.get("dataFolder").and_then(|v| v.as_str()) {
                state.ext.app_info.data_folder = v.to_string();
            }

            true
        }
        "audioDeviceState" => {
            state.ext.audio_device_available = m.get("available").and_then(|v| v.as_bool()).unwrap_or(false);
            state.ext.audio_device_error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();

            if let Some(st) = m.get("state").and_then(|v| v.as_object()) {
                let ad = &mut state.ext.audio_device;
                ad.known = true;
                ad.device_types = st
                    .get("deviceTypes")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                ad.device_type = st.get("deviceType").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.separate_io = st.get("separateIO").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_devices = st
                    .get("inputDevices")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                ad.output_devices = st
                    .get("outputDevices")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                ad.input_device = st.get("inputDevice").and_then(|v| v.as_str()).unwrap_or("").to_string();
                ad.output_device = st
                    .get("outputDevice")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ad.device_open = st.get("deviceOpen").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_channels = st
                    .get("inputChannels")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|c| AudioChannelOption {
                                name: c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                active: c.get("active").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ad.output_channels = st
                    .get("outputChannels")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|c| AudioChannelOption {
                                name: c.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                active: c.get("active").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ad.sample_rates = st
                    .get("sampleRates")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                    .unwrap_or_default();
                ad.buffer_sizes = st
                    .get("bufferSizes")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_i64().map(|n| n as i32)).collect())
                    .unwrap_or_default();
                ad.sample_rate = st.get("sampleRate").and_then(|v| v.as_f64()).unwrap_or(0.0);
                ad.buffer_size = st.get("bufferSize").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.sample_rate_hint = st
                    .get("sampleRateHint")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ad.buffer_size_hint = st
                    .get("bufferSizeHint")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                ad.input_latency = st.get("inputLatency").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.output_latency = st.get("outputLatency").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                ad.has_control_panel = st.get("hasControlPanel").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.can_mute_input = st.get("canMuteInput").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_muted = st.get("inputMuted").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.feedback_risk = st.get("feedbackRisk").and_then(|v| v.as_bool()).unwrap_or(false);
                ad.input_permission = st
                    .get("inputPermission")
                    .and_then(|v| v.as_str())
                    .unwrap_or("granted")
                    .to_string();
                ad.midi_inputs = st
                    .get("midiInputs")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|mi| MidiInputOption {
                                identifier: mi.get("identifier").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                name: mi.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                enabled: mi.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ad.midi_outputs = st
                    .get("midiOutputs")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|mo| MidiOutputOption {
                                identifier: mo.get("identifier").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                name: mo.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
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
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.failedToLoadPlugin"));

            if state.ext.hosted_plugin_loading_node == nid {
                state.ext.hosted_plugin_loading_node.clear();
            }

            if !nid.is_empty() {
                state.ext.hosted_plugin_errors.insert(nid.to_string(), msg.to_string());
            }

            state.set_toast(msg.to_string());
            true
        }
        "nodeResourceBrowseCancelled" => {
            let nid = m.get("nodeId").and_then(|v| v.as_str()).unwrap_or("");

            if nid.is_empty() || state.ext.hosted_plugin_loading_node == nid {
                state.ext.hosted_plugin_loading_node.clear();
            }

            true
        }
        "windowChromeState" => {
            if let Some(custom) = m.get("customCaption").and_then(|v| v.as_bool()) {
                state.ext.window_custom_caption = custom;
            }

            true
        }
        "navigateToToneSharingDeepLink" => {
            let target = m
                .get("deepLink")
                .and_then(|dl| {
                    dl.as_str().map(String::from).or_else(|| {
                        dl.get("id")
                            .or_else(|| dl.get("slug"))
                            .or_else(|| dl.get("url"))
                            .and_then(|v| v.as_str())
                            .map(String::from)
                    })
                })
                .unwrap_or_default();

            if !target.is_empty() {
                state.ext.pending_deep_link = Some(target);
            }

            true
        }
        "resourceFolderPicked" => {
            if m.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
                if let Some(path) = m.get("path").and_then(|v| v.as_str()) {
                    if !path.is_empty() && !state.ext.watch_folders.iter().any(|p| p == path) {
                        state.ext.watch_folders.push(path.to_string());
                        let lbl = std::path::Path::new(path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(path)
                            .to_string();
                        state.ext.folder_roots.push(FolderRoot {
                            // Unique even after a folder is removed ("root-<count+1>" repeated one),
                            // in the web UI's form (folderRoots.ts addFolderRoot).
                            id: {
                                let stamp = std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .map(|d| d.as_millis())
                                    .unwrap_or(0);
                                let mut n = state.ext.folder_roots.len();

                                loop {
                                    let id = format!("folder-{stamp}-{n}");

                                    if !state.ext.folder_roots.iter().any(|r| r.id == id) {
                                        break id;
                                    }

                                    n += 1;
                                }
                            },
                            label: lbl,
                            path: path.to_string(),
                            exists: std::path::Path::new(path).exists(),
                        });
                        state.ext.local_index.last_query_sig.clear();
                        state.set_toast(tr_args("app.addedFolder", &[("path", &path)]));
                    }
                }
            }

            true
        }
        "layoutLibraryLoaded" => {
            if let Some(lib_val) = m.get("layoutLibrary") {
                state.ext.layout_library = crate::layouts::parse_layout_library(lib_val);
                return true;
            }

            false
        }
        "localIndexStatus" => {
            let idx = &mut state.ext.local_index;
            idx.running = m.get("running").and_then(|v| v.as_bool()).unwrap_or(false);

            if let Some(st) = m.get("stats").and_then(|v| v.as_object()) {
                idx.total_entries = st.get("totalEntries").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                idx.present_locations = st.get("presentLocations").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                idx.offline_locations = st.get("offlineLocations").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                idx.missing_locations = st.get("missingLocations").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                idx.duplicate_entries = st.get("duplicateEntries").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            }

            if let Some(cats) = m
                .get("facets")
                .and_then(|f| f.get("categories"))
                .and_then(|v| v.as_array())
            {
                let sum: usize = cats
                    .iter()
                    .filter_map(|c| c.get("count").and_then(|v| v.as_u64()))
                    .map(|n| n as usize)
                    .sum();
                idx.all_facet_total = sum;
            }

            true
        }
        "localIndexResults" => {
            let rid = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
            let idx = &mut state.ext.local_index;

            if !idx.active_request_id.is_empty() && !rid.is_empty() && rid != idx.active_request_id {
                return false;
            }

            idx.loading = false;
            let offset = m.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            idx.query_total = m.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            idx.has_more = m.get("hasMore").and_then(|v| v.as_bool()).unwrap_or(false);
            idx.offset = offset;

            if let Some(tc) = m.get("tagCounts").and_then(|v| v.as_array()) {
                idx.tag_counts = tc
                    .iter()
                    .filter_map(|pair| {
                        let arr = pair.as_array()?;
                        Some((arr.first()?.as_str()?.to_string(), arr.get(1)?.as_u64()? as usize))
                    })
                    .collect();
            }

            let mut parsed: Vec<LocalIndexEntry> = Vec::new();

            if let Some(files) = m.get("files").and_then(|v| v.as_array()) {
                for f in files {
                    let path = f.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let display_name = f
                        .get("displayName")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(name.as_str())
                        .to_string();
                    let meta = f.get("metadata");
                    let ext_meta = f.get("externalMetadata");
                    let arch = meta
                        .and_then(|mm| mm.get("architecture"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let arch_ver = meta
                        .and_then(|mm| mm.get("architectureVersion"))
                        .and_then(|v| v.as_str())
                        .unwrap_or_else(|| {
                            let lc = arch.to_lowercase();

                            if lc.contains("a2") || lc.contains("wavenet2") {
                                "A2"
                            } else if !arch.is_empty() {
                                "A1"
                            } else {
                                ""
                            }
                        })
                        .to_string();
                    let creator = ext_meta
                        .and_then(|em| em.get("creator").or_else(|| em.get("author")))
                        .or_else(|| meta.and_then(|mm| mm.get("creator")))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let gear = ext_meta
                        .and_then(|em| em.get("gear").or_else(|| em.get("gearMake")))
                        .or_else(|| meta.and_then(|mm| mm.get("gear")))
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let tags = f
                        .get("tags")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                        .unwrap_or_default();
                    parsed.push(LocalIndexEntry {
                        name,
                        display_name,
                        path,
                        resource_type: f
                            .get("resourceType")
                            .and_then(|v| v.as_str())
                            .unwrap_or("nam")
                            .to_string(),
                        category: f.get("category").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        tags,
                        size_bytes: f.get("sizeBytes").and_then(|v| v.as_u64()).unwrap_or(0),
                        index_entry_id: f.get("indexEntryId").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        content_hash: f.get("contentHash").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        index_status: f
                            .get("indexStatus")
                            .and_then(|v| v.as_str())
                            .unwrap_or("present")
                            .to_string(),
                        already_in_library: f.get("alreadyInLibrary").and_then(|v| v.as_bool()).unwrap_or(false),
                        library_id: f.get("libraryId").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        architecture: arch,
                        architecture_version: arch_ver,
                        creator,
                        gear,
                    });
                }
            }

            if offset == 0 {
                idx.items = parsed;
            } else {
                idx.items.extend(parsed);
            }

            true
        }
        "presetArchiveSessionStarted" | "presetArchiveSessionState" => {
            apply_preset_archive_session(m, state);

            if msg_type == "presetArchiveSessionStarted" && state.ext.preset_archive_session.active {
                let name = state.ext.preset_archive_session.archive_name.clone();
                state.set_toast(tr_args("app.previewingPresetArchive", &[("name", &name)]));
            }

            true
        }
        "presetArchiveSessionEnded" => {
            state.ext.preset_archive_session = PresetArchiveSessionState::default();
            state.set_toast(tr("app.exitedPresetArchiveSession").to_string());
            true
        }
        "presetArchiveSessionFailed" => {
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.archiveSessionFailed"));
            state.set_toast(msg.to_string());
            true
        }
        "presetLevelMeasured" => {
            let pl = &mut state.ext.preset_level;
            pl.loading = false;
            pl.error.clear();
            pl.request_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            pl.preset_id = m.get("presetId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            pl.scene_id = m.get("sceneId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            pl.integrated_lufs = m.get("integratedLufs").and_then(|v| v.as_f64());
            pl.peak_dbfs = m.get("peakDbfs").and_then(|v| v.as_f64());
            pl.rms_dbfs = m.get("rmsDbfs").and_then(|v| v.as_f64());
            pl.duration_seconds = m.get("durationSeconds").and_then(|v| v.as_f64()).unwrap_or(0.0);
            true
        }
        "presetLevelMeasureFailed" => {
            let pl = &mut state.ext.preset_level;
            pl.loading = false;
            pl.error = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.levelMeasurementFailed"))
                .to_string();
            true
        }
        "presetExportSaved" | "libraryExportSaved" => {
            let path = m.get("path").and_then(|v| v.as_str()).unwrap_or(tr("common.archive"));
            state.set_toast(tr_args("app.exported", &[("path", &path)]));
            true
        }
        "presetExportFailed" | "libraryExportFailed" | "presetArchivesInstallFailed" => {
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.operationFailed"));
            state.set_toast(msg.to_string());
            true
        }
        "uiSettings" | "uiSettingsChanged" => {
            let obj = m.get("settings").or_else(|| m.get("patch")).unwrap_or(m);

            if let Some(map) = obj.as_object() {
                return apply_ui_settings_obj(map, state);
            }

            false
        }
        "signalPathTestResult" => {
            // SignalTestService sends `passed` and `elapsed` in seconds, plus the output RMS per side.
            let elapsed_s = m.get("elapsed").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let passed = m.get("passed").and_then(|v| v.as_bool()).unwrap_or(false);
            let out_rms = m
                .get("outputRMS")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_f64()).fold(0.0_f64, f64::max))
                .unwrap_or(0.0);
            let out_db = if out_rms > 0.0 { 20.0 * out_rms.log10() } else { -120.0 };
            state.ext.signal_test_passed = passed;
            state.ext.signal_test_result = if passed {
                tr_args(
                    "app.signalPathTestPassedOutput",
                    &[
                        ("outDb", &format!("{:.1}", out_db)),
                        ("seconds", &format!("{:.1}", elapsed_s)),
                    ],
                )
            } else {
                tr_args("app.signalPathTestFailedNo", &[("outDb", &format!("{:.1}", out_db))])
            };
            let msg = state.ext.signal_test_result.clone();
            state.set_toast(msg);
            true
        }
        "tone3000OAuthStatus" => {
            let o = &mut state.ext.t3k_oauth;
            let status = m
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("disconnected")
                .to_string();
            let auth_url = m
                .get("authorizeUrl")
                .or_else(|| m.get("authUrl"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let should_open = !auth_url.is_empty() && auth_url != o.auth_url;
            o.status = status;

            if let Some(u) = m.get("username").and_then(|v| v.as_str()) {
                o.username = u.to_string();
            }

            o.auth_url = auth_url.clone();
            o.error = m.get("error").and_then(|v| v.as_str()).unwrap_or("").to_string();

            if should_open {
                state.ext.pending_open_url = Some(auth_url);
            }

            if matches!(o.status.as_str(), "connected") {
                state.ext.t3k_auth_expired = false;
                state.ext.t3k_fav_refresh_attempted = false;
            } else if o.status == "expired" {
                state.ext.t3k_auth_expired = true;
                state.ext.t3k_error.clear();
                state.ext.t3k_query_cache.clear();
                state.ext.t3k_favorites_ids.clear();
            } else if o.status == "disconnected" {
                state.ext.t3k_auth_expired = false;
                state.ext.t3k_fav_refresh_attempted = false;
                state.ext.t3k_error.clear();
                state.ext.t3k_query_cache.clear();
                state.ext.t3k_favorites_ids.clear();
            }

            true
        }
        "tone3000OAuthRefreshed" => {
            let ok = m
                .get("ok")
                .or_else(|| m.get("success"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            if ok {
                state.ext.t3k_oauth.status = "connected".to_string();
                state.ext.t3k_oauth.error.clear();
                state.ext.t3k_auth_expired = false;
                state.ext.t3k_error.clear();

                if let Some(u) = m.get("username").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                    state.ext.t3k_oauth.username = u.to_string();
                }
            } else {
                state.ext.t3k_auth_expired = true;
                state.ext.t3k_fav_retry_after_refresh = false;
                state.ext.t3k_loading = false;
                state.ext.t3k_error.clear();

                if let Some(err) = m.get("error").and_then(|v| v.as_str()) {
                    state.ext.t3k_oauth.error = err.to_string();
                }
            }

            true
        }
        "tone3000AudioFilePicked" => {
            let cancelled = m.get("cancelled").and_then(|v| v.as_bool()).unwrap_or(false);

            if !cancelled {
                if let Some(p) = m.get("path").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    state.ext.t3k_audio_picked_path = Some(p.to_string());
                }
            }

            true
        }
        "previewResourceFailed" => {
            state.ext.t3k_preview_active = false;
            state.ext.t3k_preview_loading = false;
            state.ext.t3k_preview_node_id.clear();
            state.ext.t3k_preview_name.clear();
            true
        }
        "presetArchivePreviewed" => {
            let title = m
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("common.communityPreset"));
            let item = m.get("itemId").and_then(|v| v.as_str()).unwrap_or("");

            if !item.is_empty() && item != state.ext.previewing_community_item_id {
                // Loaded after Stop: put back what Stop restored, unless another preview is coming.
                if let Some((_, restore)) = state.ext.preview_cancelled.take_if(|(id, _)| id == item) {
                    if state.ext.previewing_community_item_id.is_empty() {
                        state.ext.preview_restore_now = Some(restore);
                    }
                }

                return true;
            }

            let id = if item.is_empty() {
                state.ext.previewing_community_item_id.clone()
            } else {
                item.to_string()
            };
            state.ext.previewing_community_confirmed = Some((id.clone(), title.to_string()));
            state.ext.previewing_community_title = title.to_string();

            if let Some((_, scene_id)) = state.ext.preview_play_demo_pending.take_if(|(pid, _)| pid == &id) {
                state.ext.preview_play_demo_now = Some(scene_id);
            }

            state.set_toast(tr_args("common.previewing3", &[("title", &title)]));
            true
        }
        "presetArchivesInstalled" => {
            let n = m
                .get("presetIds")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(1);
            state.set_toast(tr_args("app.installedPresetS", &[("value", &n)]));
            true
        }
        "resourceImported" => {
            let name = m.get("name").and_then(|v| v.as_str()).unwrap_or(tr("common.resource"));
            state.set_toast(tr_args("app.imported", &[("name", &name)]));
            // A missing model back in the library: rebuild the preset's slots so they pick it up.
            let rid = m
                .get("resourceId")
                .or_else(|| m.get("id"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");

            if state.ext.missing_importing.remove(rid) {
                state.ext.missing_reload_pending = true;
            }

            if !rid.is_empty() {
                let matched = state
                    .ext
                    .pending_resource_assign
                    .as_ref()
                    .is_some_and(|p| !p.request_id.is_empty() && p.request_id == req_id);

                if matched {
                    if let Some(p) = state.ext.pending_resource_assign.take() {
                        state.ext.completed_resource_assign = Some(CompletedResourceAssign {
                            node_id: p.node_id,
                            resource_type: p.resource_type,
                            resource_id: rid.to_string(),
                            resource_index: p.resource_index,
                            for_cab_match: p.for_cab_match,
                            preset_id: p.preset_id,
                        });
                    }
                }

                if let Some(pbi) = state.ext.pending_blend_import.as_mut() {
                    if pbi.expected_req_ids.remove(req_id) {
                        if !pbi.imported_model_ids.iter().any(|x| x == rid) {
                            pbi.imported_model_ids.push(rid.to_string());
                        }

                        if pbi.expected_req_ids.is_empty() {
                            pbi.ready = true;
                        }
                    }
                }
            }

            true
        }
        "resourceThumbnails" => {
            if let Some(obj) = m.get("thumbnails").and_then(|v| v.as_object()) {
                for (k, v) in obj {
                    if let Some(data_url) = v.as_str() {
                        state.ext.resource_thumbnails.insert(k.clone(), data_url.to_string());
                    }
                }
            }

            true
        }
        "error" => {
            state.loading_preset_id.clear();
            state.ext.practice_load_failed = true;
            // Shown as "message: detail", as the WebView's onError does. Any error used to stop
            // the demo display too, though the engine reports the demo's own state separately
            // (previewStopped / previewComplete), so that is left to those.
            let msg = m
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or(tr("app.anErrorOccurred"));
            let detail = m.get("detail").and_then(|v| v.as_str()).unwrap_or("");
            let full = if detail.is_empty() {
                msg.to_string()
            } else {
                format!("{msg}: {detail}")
            };

            if let Some(pid) = m
                .get("requestId")
                .and_then(|v| v.as_str())
                .and_then(|r| r.strip_prefix("inspect-"))
            {
                state.ext.inspected_preset_errors.insert(pid.to_string(), full.clone());
            }

            if state.ext.t3k_preview_active
                && (msg.to_ascii_lowercase().contains("preview") || detail.to_ascii_lowercase().contains("preview"))
            {
                state.ext.t3k_preview_active = false;
                state.ext.t3k_preview_loading = false;
                state.ext.t3k_preview_node_id.clear();
                state.ext.t3k_preview_name.clear();
            }

            state.set_toast(full);
            true
        }
        // ── Async Bridge HTTP Responses (Tone Sharing, Tone3000, Backing Tracks) ──
        "runeHttpResponse" => handle_http_response(m, state),
        _ => false,
    }
}

pub fn fx_item_key(effect_type: &str, blend_id: &str, custom_effect_id: &str) -> String {
    format!(
        "{}|{}|{}",
        effect_type.trim().to_lowercase(),
        blend_id.trim(),
        custom_effect_id.trim()
    )
}

fn parse_unique_strings(arr: &[Value], max_len: Option<usize>) -> Vec<String> {
    let mut out = Vec::new();

    for v in arr {
        if let Some(s) = v.as_str() {
            let trimmed = s.trim();

            if !trimmed.is_empty() && !out.iter().any(|x: &String| x == trimmed) {
                out.push(trimmed.to_string());

                if let Some(limit) = max_len {
                    if out.len() >= limit {
                        break;
                    }
                }
            }
        }
    }

    out
}

fn apply_ui_settings_obj(obj: &serde_json::Map<String, Value>, state: &mut ClientState) -> bool {
    let mut changed = false;
    let z = obj
        .get("native")
        .and_then(|n| n.get("zoom"))
        .or_else(|| obj.get("zoom"))
        .and_then(|x| x.as_f64());

    if let Some(zoom) = z {
        state.zoom = (zoom as f32).clamp(crate::ui_shared::ZOOM_MIN, crate::ui_shared::ZOOM_MAX);
        changed = true;
    }

    if let Some(favs) = obj.get("fxFavorites").and_then(|v| v.as_array()) {
        state.ext.fx_favorites = parse_unique_strings(favs, None);
        changed = true;
    }

    if let Some(recs) = obj.get("fxRecents").and_then(|v| v.as_array()) {
        state.ext.fx_recents = parse_unique_strings(recs, Some(12));
        changed = true;
    }

    changed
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

    if let Some(v) = metro.get("volumeDb").and_then(|v| v.as_f64()) {
        mt.volume_db = v;
    }

    if let Some(v) = metro.get("pan").and_then(|v| v.as_f64()) {
        mt.pan = v;
    }

    if let Some(v) = metro.get("clickType").and_then(|v| v.as_str()) {
        mt.click_type = v.to_string();
    }

    if let Some(v) = metro.get("timeSigNum").and_then(|v| v.as_i64()) {
        mt.time_sig_num = v as i32;
    }

    if let Some(v) = metro.get("timeSigDen").and_then(|v| v.as_i64()) {
        mt.time_sig_den = v as i32;
    }

    if let Some(v) = metro.get("grouping").and_then(|v| v.as_str()) {
        mt.grouping = v.to_string();
    }

    if let Some(v) = metro.get("subdivision").and_then(|v| v.as_str()) {
        mt.subdivision = v.to_string();
    }

    if let Some(v) = metro.get("tempoLocked").and_then(|v| v.as_bool()) {
        mt.tempo_locked = v;
    }

    if let Some(v) = metro.get("editable").and_then(|v| v.as_bool()) {
        mt.editable = v;
    }

    if let Some(v) = metro.get("source").and_then(|v| v.as_str()) {
        mt.source = v.to_string();
    }

    if let Some(subs) = metro.get("subdivisions").and_then(|v| v.as_array()) {
        let parsed: Vec<(String, i32)> = subs
            .iter()
            .filter_map(|s| {
                let id = s.get("id").and_then(|x| x.as_str())?.to_string();
                let ticks = s.get("ticksPerBeat").and_then(|x| x.as_i64()).unwrap_or(1).max(1) as i32;
                Some((id, ticks))
            })
            .collect();

        if !parsed.is_empty() {
            mt.subdivisions = parsed;
        }
    }

    if let Some(cts) = metro.get("clickTypes").and_then(|v| v.as_array()) {
        let parsed: Vec<(String, String)> = cts
            .iter()
            .filter_map(|c| {
                let id = c.get("id").and_then(|x| x.as_str())?.to_string();
                let lbl = c
                    .get("label")
                    .or_else(|| c.get("name"))
                    .and_then(|x| x.as_str())
                    .unwrap_or(&id)
                    .to_string();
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
                let preferred_take_id = rv
                    .get("preferredTakeId")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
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
                                    preset_name: tv
                                        .get("presetName")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("")
                                        .to_string(),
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
                    .or_else(|| {
                        rv.get("takeId")
                            .or_else(|| rv.get("latestTakeId"))
                            .and_then(|x| x.as_str())
                            .map(String::from)
                    })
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
                    title: rv
                        .get("title")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("app.untitledRiff"))
                        .to_string(),
                    favorite: rv.get("favorite").and_then(|x| x.as_bool()).unwrap_or(false),
                    used: rv.get("used").and_then(|x| x.as_bool()).unwrap_or(false),
                    song_title: rv
                        .get("usedSongTitle")
                        .or_else(|| rv.get("songTitle"))
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    notes: rv.get("notes").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    categories: rv
                        .get("categories")
                        .and_then(|x| x.as_array())
                        .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                        .unwrap_or_default(),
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

    if let Some(reg) = obj.get("registry").and_then(|v| v.as_array()) {
        out.registry = reg
            .iter()
            .filter_map(|rv| {
                let address = rv.get("address").and_then(|x| x.as_str())?.to_string();
                Some(AutomationRegistryItem {
                    label: rv.get("label").and_then(|x| x.as_str()).unwrap_or(&address).to_string(),
                    address,
                    unit: rv.get("unit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    min: rv.get("min").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    max: rv.get("max").and_then(|x| x.as_f64()).unwrap_or(1.0),
                    is_stepped: rv.get("isStepped").and_then(|x| x.as_bool()).unwrap_or(false),
                    is_trigger: rv.get("isTrigger").and_then(|x| x.as_bool()).unwrap_or(false),
                })
            })
            .collect();
    }

    if let Some(arr) = obj.get("slots").and_then(|v| v.as_array()) {
        out.slots = arr
            .iter()
            .filter_map(|sv| {
                let slot_id = sv
                    .get("slotId")
                    .or_else(|| sv.get("id"))
                    .and_then(|x| x.as_str())?
                    .to_string();
                let mut midi_ev = 0i32;
                let mut midi_ch = 0i32;
                let mut midi_cc = 0i32;
                let mut midi_mode = 0i32;
                let midi_desc = sv
                    .get("midiMap")
                    .and_then(|m| m.as_object())
                    .map(|m| {
                        midi_ch = m.get("channel").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        midi_cc = m.get("controller").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                        midi_mode = m.get("mode").and_then(|x| x.as_i64()).unwrap_or(0) as i32;

                        let ev = match m.get("eventType") {
                            Some(Value::String(s)) => s.as_str(),
                            Some(Value::Number(n)) => {
                                midi_ev = n.as_i64().unwrap_or(0) as i32;

                                match midi_ev {
                                    1 => "PC",
                                    2 => "NoteOn",
                                    3 => "NoteOff",
                                    4 => "PB",
                                    _ => "CC",
                                }
                            }
                            _ => "CC",
                        };

                        let ch_disp = if midi_ch < 0 {
                            tr("common.any").to_string()
                        } else {
                            format!("{}", midi_ch + 1)
                        };
                        tr_args("app.ch", &[("chDisp", &ch_disp), ("value", &ev), ("midiCc", &midi_cc)])
                    })
                    .unwrap_or_default();
                let key_map_keys: Vec<String> = sv
                    .get("keyMap")
                    .and_then(|k| k.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|k| k.get("key").and_then(|x| x.as_str()))
                            .filter(|k| !k.is_empty())
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let key_desc = sv
                    .get("keyMap")
                    .and_then(|k| k.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|k| {
                                let raw = k.get("key").and_then(|x| x.as_str())?;

                                if raw.is_empty() {
                                    return None;
                                }

                                let disp = if raw == " " { "Space" } else { raw };
                                let mode = k.get("mode").and_then(|x| x.as_i64()).unwrap_or(0);

                                let tag = match mode {
                                    1 => tr_args("app.trig", &[("disp", &disp)]),
                                    2 => tr_args("app.tog", &[("disp", &disp)]),
                                    3 => {
                                        let v = k.get("targetValue").and_then(|x| x.as_f64()).unwrap_or(0.0);
                                        format!("{disp}={v:.2}")
                                    }
                                    _ => disp.to_string(),
                                };

                                Some(tag)
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                Some(AutomationSlot {
                    slot_id,
                    label: sv
                        .get("label")
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.slot"))
                        .to_string(),
                    address: sv.get("address").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    preset_id: sv.get("presetId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    node_selector: sv
                        .get("nodeSelector")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    is_default: sv.get("isDefault").and_then(|x| x.as_bool()).unwrap_or(false),
                    midi_desc,
                    midi_event_type: midi_ev,
                    midi_channel: midi_ch,
                    midi_controller: midi_cc,
                    midi_mode,
                    key_desc,
                    key_map_keys,
                    value: sv.get("value").and_then(|x| x.as_f64()).unwrap_or(0.0),
                })
            })
            .collect();
    }
}

fn resolve_tone_sharing_url(raw: &str) -> String {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return String::new();
    }

    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        return trimmed.to_string();
    }

    if trimmed.starts_with("/v1/") {
        return format!("{}{trimmed}", app_config::LINK_SOUNDSHED_API_ORIGIN);
    }

    if trimmed.starts_with('/') {
        return format!("{TONE_SHARING_API}{trimmed}");
    }

    format!("{TONE_SHARING_API}/{trimmed}")
}

fn parse_tone3000_model(mv: &Value) -> Option<Tone3000Model> {
    let mid = mv.get("id").and_then(|x| {
        x.as_str()
            .map(String::from)
            .or_else(|| x.as_i64().map(|n| n.to_string()))
    })?;
    let arch_str = mv
        .get("architecture_version")
        .or_else(|| mv.get("architecture"))
        .and_then(|x| {
            x.as_str()
                .map(|s| match s.trim() {
                    "1" => "A1".to_string(),
                    "2" => "A2".to_string(),
                    other => other.to_string(),
                })
                .or_else(|| x.as_i64().map(|n| format!("A{n}")))
        })
        .unwrap_or_default();
    Some(Tone3000Model {
        id: mid,
        name: mv
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or(tr("common.model"))
            .to_string(),
        download_url: mv
            .get("model_url")
            .or_else(|| mv.get("url"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        size_label: mv.get("size").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        architecture: arch_str,
    })
}

fn parse_tone3000_tone(it: &Value) -> Option<Tone3000Tone> {
    let id = it.get("id").and_then(|x| {
        x.as_str()
            .map(String::from)
            .or_else(|| x.as_i64().map(|n| n.to_string()))
    })?;
    let models: Vec<Tone3000Model> = it
        .get("models")
        .and_then(|x| x.as_array())
        .map(|ma| ma.iter().filter_map(parse_tone3000_model).collect())
        .unwrap_or_default();
    let gear = it.get("gear").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let platform = it
        .get("platform")
        .or_else(|| it.get("format"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    let is_ir = platform.eq_ignore_ascii_case("ir")
        || gear.eq_ignore_ascii_case("ir")
        || gear.eq_ignore_ascii_case("cab")
        || gear.eq_ignore_ascii_case("space");
    let format = if is_ir { "ir".to_string() } else { "nam".to_string() };
    let category = it
        .get("category")
        .and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| {
            if is_ir {
                "ir".to_string()
            } else if !gear.is_empty() {
                gear.clone()
            } else {
                "amp".to_string()
            }
        });
    let a2_count = it.get("a2_models_count").and_then(|x| x.as_i64()).unwrap_or(0);
    let a1_count = it.get("a1_models_count").and_then(|x| x.as_i64()).unwrap_or(0);
    let arch = it
        .get("architecture")
        .and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| {
            if a2_count > 0 && a1_count > 0 {
                "A1/A2".to_string()
            } else if a2_count > 0 {
                "A2".to_string()
            } else if a1_count > 0 {
                "A1".to_string()
            } else {
                String::new()
            }
        });
    let models_count = it
        .get("models_count")
        .and_then(|x| x.as_u64())
        .unwrap_or(models.len() as u64) as usize;
    let irs_count = it.get("irs_count").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let tags = it
        .get("tags")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    t.as_str()
                        .or_else(|| t.get("name").and_then(|n| n.as_str()))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                })
                .collect()
        })
        .unwrap_or_default();
    let makes = it
        .get("makes")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    t.get("name")
                        .or(Some(t))
                        .and_then(|n| n.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                })
                .collect()
        })
        .unwrap_or_default();
    let user = it.get("user").and_then(|u| u.as_object());
    let creator_username = user
        .and_then(|u| u.get("username"))
        .or_else(|| it.get("creator"))
        .and_then(|x| x.as_str())
        .unwrap_or("Tone3000")
        .trim()
        .trim_start_matches('@')
        .to_string();
    let creator_name = user
        .and_then(|u| u.get("name").or_else(|| u.get("display_name")))
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| creator_username.clone());
    let creator_avatar_url = user
        .and_then(|u| u.get("avatar_url").or_else(|| u.get("avatarUrl")))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let creator_verified = user
        .and_then(|u| u.get("verified").or_else(|| u.get("is_verified")))
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    let thumbnail_url = it
        .get("images")
        .and_then(|i| i.as_array())
        .and_then(|a| a.first())
        .and_then(|s| s.as_str().or_else(|| s.get("url").and_then(|u| u.as_str())))
        .or_else(|| it.get("thumbnailUrl").and_then(|x| x.as_str()))
        .or_else(|| it.get("image_url").and_then(|x| x.as_str()))
        .unwrap_or("")
        .trim()
        .to_string();
    let url = it
        .get("url")
        .and_then(|x| x.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| format!("{}{id}", app_config::LINK_TONE3000_TONES));
    let published_at = it
        .get("created_at")
        .or_else(|| it.get("published_at"))
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    Some(Tone3000Tone {
        id,
        title: it
            .get("title")
            .or_else(|| it.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or(tr("common.tone"))
            .to_string(),
        creator: creator_username,
        creator_name,
        creator_avatar_url,
        creator_verified,
        gear,
        category,
        format,
        platform,
        downloads: it
            .get("downloads_count")
            .or_else(|| it.get("downloads"))
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
        favorites: it
            .get("favorites_count")
            .or_else(|| it.get("favorites"))
            .and_then(|x| x.as_i64())
            .unwrap_or(0),
        models_count,
        irs_count,
        thumbnail_url,
        description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        license: it.get("license").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        architecture: arch,
        published_at,
        url,
        tags,
        makes,
        models,
    })
}

fn handle_http_response(m: &Value, state: &mut ClientState) -> bool {
    let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
    let status = m.get("status").and_then(|v| v.as_i64()).unwrap_or(0);
    let err = m.get("error").and_then(|v| v.as_str()).unwrap_or("");
    let body_text = m.get("bodyText").and_then(|v| v.as_str()).unwrap_or("");

    if let Some(url) = req_id.strip_prefix("img:") {
        if status >= 200 && status < 300 {
            let b64 = m.get("bodyBase64").and_then(|v| v.as_str()).unwrap_or("");
            let bytes = decode_base64_bytes(b64);

            if !bytes.is_empty() {
                state.ext.incoming_remote_images.push((url.to_string(), Some(bytes)));
            } else {
                state.ext.incoming_remote_images.push((url.to_string(), None));
            }
        } else {
            state.ext.incoming_remote_images.push((url.to_string(), None));
        }

        return true;
    }

    if req_id.starts_with("community:") {
        if req_id != state.ext.community_request {
            return true;
        }

        state.ext.community_loading = false;

        if status < 200 || status >= 300 {
            state.ext.community_error = if !err.is_empty() {
                err.to_string()
            } else {
                tr_args("common.http", &[("status", &status)])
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
                        let item_type = it.get("type").and_then(|x| x.as_str()).unwrap_or(kind).to_string();
                        let raw_avatar = it
                            .get("creatorAvatarUrl")
                            .or_else(|| it.get("avatarUrl"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("");
                        let raw_thumb = it
                            .get("thumbnailUrl")
                            .and_then(|x| x.as_str())
                            .map(resolve_tone_sharing_url)
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| {
                                if kind == "pack"
                                    && it
                                        .get("thumbnailAssetId")
                                        .and_then(|x| x.as_str())
                                        .is_some_and(|s| !s.is_empty())
                                {
                                    format!("{TONE_SHARING_API}/packs/{id}/thumbnail")
                                } else {
                                    String::new()
                                }
                            });
                        Some(CommunityItem {
                            id: id.clone(),
                            kind: kind.to_string(),
                            item_type,
                            title: it
                                .get("title")
                                .or_else(|| it.get("name"))
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.untitled"))
                                .to_string(),
                            description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            creator_name: it
                                .get("creatorDisplayName")
                                .or_else(|| it.get("creatorName"))
                                .or_else(|| it.get("author"))
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("app.community"))
                                .to_string(),
                            creator_handle: it
                                .get("creatorProfileHandle")
                                .or_else(|| it.get("creatorHandle"))
                                .or_else(|| it.get("profileHandle"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            creator_avatar_url: resolve_tone_sharing_url(raw_avatar),
                            creator_bio: it
                                .get("creatorBio")
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string(),
                            downloads: it
                                .get("downloadCount")
                                .or_else(|| it.get("downloadsCount"))
                                .or_else(|| it.get("downloads"))
                                .and_then(|x| x.as_i64())
                                .unwrap_or(0),
                            favorites: it
                                .get("favoriteCount")
                                .or_else(|| it.get("favoritesCount"))
                                .and_then(|x| x.as_i64())
                                .unwrap_or(0),
                            rating: it
                                .get("averageRating")
                                .or_else(|| it.get("rating"))
                                .and_then(|x| x.as_f64())
                                .unwrap_or(0.0),
                            rating_count: it.get("ratingCount").and_then(|x| x.as_i64()).unwrap_or(0),
                            tags: it
                                .get("tags")
                                .and_then(|x| x.as_array())
                                .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                                .unwrap_or_default(),
                            thumbnail_url: raw_thumb,
                            archive_url: it.get("archiveUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            // A feed entry is not an install record; whether it is installed is
                            // worked out as the card is drawn (InstalledToneSharing).
                            installed: false,
                            preset_count: it
                                .get("itemCount")
                                .or_else(|| it.get("presetCount"))
                                .and_then(|x| x.as_u64())
                                .map(|n| n as usize)
                                .or_else(|| it.get("items").and_then(|x| x.as_array()).map(|a| a.len()))
                                .unwrap_or(0),
                            moderation_status: it
                                .get("moderationStatus")
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            moderation_note: it
                                .get("moderationNote")
                                .and_then(|n| n.get("notes"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string(),
                            featured: it.get("featured").and_then(|x| x.as_bool()).unwrap_or(false),
                        })
                    })
                    .collect();
                state.ext.community_has_more = state.ext.community_items.len() >= 24;
            }
        } else {
            state.ext.community_error = tr("app.anErrorOccurred").to_string();
        }

        return true;
    }

    if req_id == "ts-latest-packs" {
        if (200..300).contains(&status) {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let data = val.get("data").unwrap_or(&val);
                let arr = data
                    .get("packs")
                    .or_else(|| data.get("items"))
                    .or_else(|| val.get("packs"))
                    .and_then(|v| v.as_array())
                    .or_else(|| data.as_array());

                if let Some(packs) = arr {
                    state.ext.community_latest_packs = packs
                        .iter()
                        .filter_map(|it| {
                            let id = it.get("id").and_then(|x| x.as_str())?.to_string();
                            let raw_thumb = it
                                .get("thumbnailUrl")
                                .and_then(|x| x.as_str())
                                .map(resolve_tone_sharing_url)
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| {
                                    if it
                                        .get("thumbnailAssetId")
                                        .and_then(|x| x.as_str())
                                        .is_some_and(|s| !s.is_empty())
                                    {
                                        format!("{TONE_SHARING_API}/packs/{id}/thumbnail")
                                    } else {
                                        String::new()
                                    }
                                });
                            let raw_avatar = it
                                .get("creatorAvatarUrl")
                                .or_else(|| it.get("avatarUrl"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("");
                            Some(CommunityItem {
                                id,
                                kind: "pack".to_string(),
                                item_type: "pack".to_string(),
                                title: it
                                    .get("title")
                                    .or_else(|| it.get("name"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or(tr("common.untitled"))
                                    .to_string(),
                                description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                creator_name: it
                                    .get("creatorDisplayName")
                                    .or_else(|| it.get("creatorName"))
                                    .or_else(|| it.get("author"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or(tr("app.community"))
                                    .to_string(),
                                creator_handle: it
                                    .get("creatorProfileHandle")
                                    .or_else(|| it.get("creatorHandle"))
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                creator_avatar_url: resolve_tone_sharing_url(raw_avatar),
                                creator_bio: String::new(),
                                downloads: it
                                    .get("downloadCount")
                                    .or_else(|| it.get("downloads"))
                                    .and_then(|x| x.as_i64())
                                    .unwrap_or(0),
                                favorites: it.get("favoriteCount").and_then(|x| x.as_i64()).unwrap_or(0),
                                rating: it.get("averageRating").and_then(|x| x.as_f64()).unwrap_or(0.0),
                                rating_count: it.get("ratingCount").and_then(|x| x.as_i64()).unwrap_or(0),
                                tags: it
                                    .get("tags")
                                    .and_then(|x| x.as_array())
                                    .map(|a| a.iter().filter_map(|t| t.as_str().map(String::from)).collect())
                                    .unwrap_or_default(),
                                thumbnail_url: raw_thumb,
                                archive_url: it.get("archiveUrl").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                                installed: false,
                                preset_count: it
                                    .get("itemCount")
                                    .or_else(|| it.get("presetCount"))
                                    .and_then(|x| x.as_u64())
                                    .map(|n| n as usize)
                                    .or_else(|| it.get("items").and_then(|x| x.as_array()).map(|a| a.len()))
                                    .unwrap_or(0),
                                moderation_status: it
                                    .get("moderationStatus")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .to_string(),
                                moderation_note: String::new(),
                                featured: it.get("featured").and_then(|x| x.as_bool()).unwrap_or(false),
                            })
                        })
                        .collect();
                }
            }
        }

        return true;
    }

    if req_id == "ts-my-packs" {
        if status >= 200 && status < 300 {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let data = val.get("data").unwrap_or(&val);
                let arr = data
                    .get("packs")
                    .or_else(|| data.get("items"))
                    .or_else(|| val.get("packs"))
                    .and_then(|v| v.as_array())
                    .or_else(|| data.as_array());

                if let Some(packs) = arr {
                    state.ext.community_my_packs = packs
                        .iter()
                        .filter_map(|p| {
                            let id = p.get("id").and_then(|x| x.as_str())?.to_string();
                            let title = p
                                .get("title")
                                .or_else(|| p.get("name"))
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.untitled"))
                                .to_string();
                            Some((id, title))
                        })
                        .collect();
                }
            }
        }

        return true;
    }

    if req_id == "t3k-discover:trending" {
        state.ext.t3k_discover_loading = false;

        if status < 200 || status >= 300 {
            state.ext.t3k_discover_error = if !err.is_empty() {
                err.to_string()
            } else {
                tr_args("common.http", &[("status", &status)])
            };
            return true;
        }

        state.ext.t3k_discover_error.clear();

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let arr = val
                .get("data")
                .or_else(|| val.get("tones"))
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(items) = arr {
                state.ext.t3k_discover_tones = items.iter().filter_map(parse_tone3000_tone).collect();
                state.ext.t3k_discover_fetched_at = Some(std::time::Instant::now());
            }
        } else {
            state.ext.t3k_discover_error = tr("app.anErrorOccurred").to_string();
        }

        return true;
    }

    if req_id == "t3k-discover:creators" {
        if status < 200 || status >= 300 {
            state.ext.t3k_creators_failed = true;
            return true;
        }

        state.ext.t3k_creators_failed = false;

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let arr = val
                .get("data")
                .or_else(|| val.get("users"))
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(users) = arr {
                state.ext.t3k_discover_creators = users
                    .iter()
                    .filter_map(|u| {
                        let username = u
                            .get("username")
                            .and_then(|x| x.as_str())?
                            .trim()
                            .trim_start_matches('@')
                            .to_string();

                        if username.is_empty() {
                            return None;
                        }

                        let name = u
                            .get("name")
                            .or_else(|| u.get("display_name"))
                            .and_then(|x| x.as_str())
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| username.clone());
                        Some(Tone3000Creator {
                            username,
                            name,
                            avatar_url: u
                                .get("avatar_url")
                                .or_else(|| u.get("avatarUrl"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string(),
                            bio: u.get("bio").and_then(|x| x.as_str()).unwrap_or("").trim().to_string(),
                            verified: u
                                .get("verified")
                                .or_else(|| u.get("is_verified"))
                                .and_then(|x| x.as_bool())
                                .unwrap_or(false),
                            tones_count: u.get("tones_count").and_then(|x| x.as_i64()).unwrap_or(0),
                            downloads_count: u.get("downloads_count").and_then(|x| x.as_i64()).unwrap_or(0),
                        })
                    })
                    .collect();
            }
        }

        return true;
    }

    if let Some(tid) = req_id.strip_prefix("t3k-row:creator:") {
        if status >= 200 && status < 300 && state.ext.t3k_creator_more_for == tid {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let arr = val
                    .get("data")
                    .or_else(|| val.get("tones"))
                    .or_else(|| val.get("results"))
                    .and_then(|v| v.as_array())
                    .or_else(|| val.as_array());

                if let Some(items) = arr {
                    state.ext.t3k_creator_more_tones = items
                        .iter()
                        .filter_map(parse_tone3000_tone)
                        .filter(|t| t.id != tid)
                        .take(12)
                        .collect();
                }
            }
        }

        return true;
    }

    if let Some(tid) = req_id.strip_prefix("t3k-row:similar:") {
        if status >= 200 && status < 300 && state.ext.t3k_similar_for == tid {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let arr = val
                    .get("data")
                    .or_else(|| val.get("tones"))
                    .or_else(|| val.get("results"))
                    .and_then(|v| v.as_array())
                    .or_else(|| val.as_array());

                if let Some(items) = arr {
                    state.ext.t3k_similar_tones = items
                        .iter()
                        .filter_map(parse_tone3000_tone)
                        .filter(|t| t.id != tid)
                        .take(12)
                        .collect();
                }
            }
        }

        return true;
    }

    if let Some(rest) = req_id.strip_prefix("t3k-similar-model:") {
        let seq_ok = rest
            .split_once(':')
            .and_then(|(s, _)| s.parse::<u64>().ok())
            .is_none_or(|seq| seq == state.ext.t3k_audio_req_seq);

        if !seq_ok {
            return true;
        }

        state.ext.t3k_audio_loading = false;

        if status < 200 || status >= 300 {
            state.ext.t3k_audio_error = if status == 404 {
                tr("common.thisModelDoesNotHave").to_string()
            } else if status == 429 {
                tr("common.tooManySimilaritySearchesRight").to_string()
            } else if !err.is_empty() {
                err.to_string()
            } else {
                tr_args("common.similarModelSearchFailed", &[("status", &status)])
            };
            state.ext.t3k_audio_status.clear();
            return true;
        }

        state.ext.t3k_audio_error.clear();

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let arr = val
                .get("data")
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(items) = arr {
                state.ext.t3k_audio_results = items
                    .iter()
                    .filter_map(|entry| {
                        let model = parse_tone3000_model(entry.get("model")?)?;
                        let tone = parse_tone3000_tone(entry.get("tone")?)?;
                        let score = entry
                            .get("similarity")
                            .or_else(|| entry.get("score"))
                            .and_then(|x| x.as_f64())
                            .unwrap_or(0.0);
                        Some(Tone3000SimilarModel {
                            model_id: model.id,
                            model_name: model.name,
                            download_url: model.download_url,
                            size_label: model.size_label,
                            architecture: model.architecture,
                            tone,
                            score,
                        })
                    })
                    .collect();
                state.ext.t3k_audio_status = tr_args(
                    "tone3000.foundSimilarA2Captures",
                    &[("count", &state.ext.t3k_audio_results.len())],
                );
            }
        } else {
            state.ext.t3k_audio_error = tr("app.anErrorOccurred").to_string();
        }

        return true;
    }

    if let Some(rest) = req_id.strip_prefix("t3k-fav-toggle:") {
        // "put:<id>" or "del:<id>": what the request did, not a flip of what the list shows now.
        let (adding, tid) = match rest.split_once(':') {
            Some(("put", id)) => (true, id),
            Some(("del", id)) => (false, id),
            _ => return true,
        };

        state.ext.t3k_favorites_pending.remove(tid);

        if status >= 200 && status < 300 {
            if adding {
                state.ext.t3k_favorites_ids.insert(tid.to_string());
                state.set_toast(tr("app.addedToTone3000Favourites").to_string());
            } else {
                state.ext.t3k_favorites_ids.remove(tid);
                state.set_toast(tr("app.removedFromTone3000Favourites").to_string());
            }

            state
                .ext
                .t3k_query_cache
                .retain(|k, _| !k.starts_with("t3k:favorites:"));
        } else if status == 401 {
            state.ext.t3k_auth_expired = true;
            state.set_toast(tr("tone3000.tone3000SessionExpiredSignIn").to_string());
        } else {
            state.set_toast(tr_args("app.couldNotUpdateTone3000Favourite", &[("status", &status)]));
        }

        return true;
    }

    if let Some(raw_tone_id) = req_id.strip_prefix("t3k-models:") {
        let tone_id = raw_tone_id.split(':').next().unwrap_or(raw_tone_id);
        let tone_id_s = tone_id.to_string();

        if let Some(rem) = state.ext.t3k_models_pending.get_mut(&tone_id_s) {
            *rem = rem.saturating_sub(1);

            if *rem == 0 {
                state.ext.t3k_models_pending.remove(&tone_id_s);

                if state.ext.t3k_models_loading_for == tone_id_s {
                    state.ext.t3k_models_loading_for.clear();
                }
            }
        } else if state.ext.t3k_models_loading_for == tone_id_s {
            state.ext.t3k_models_loading_for.clear();
        }

        let mut found_models: Vec<Tone3000Model> = Vec::new();

        if status >= 200 && status < 300 {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let arr = val
                    .get("data")
                    .or_else(|| val.get("models"))
                    .and_then(|v| v.as_array())
                    .or_else(|| val.as_array());

                if let Some(ma) = arr {
                    let parsed: Vec<Tone3000Model> = ma.iter().filter_map(parse_tone3000_model).collect();
                    found_models = parsed.clone();

                    if let Some(sel) = &mut state.ext.t3k_selected_tone {
                        if sel.id == tone_id {
                            for m in &parsed {
                                if !sel.models.iter().any(|e| e.id == m.id) {
                                    sel.models.push(m.clone());
                                }
                            }

                            if !sel.models.is_empty() {
                                state.ext.t3k_models_arrived_for = Some(tone_id_s.clone());
                            }
                        }
                    }

                    for list in [&mut state.ext.t3k_tones, &mut state.ext.t3k_discover_tones] {
                        if let Some(t) = list.iter_mut().find(|t| t.id == tone_id) {
                            for m in &parsed {
                                if !t.models.iter().any(|e| e.id == m.id) {
                                    t.models.push(m.clone());
                                }
                            }
                        }
                    }
                }
            }
        }

        // Missing models being downloaded again: each is found in its tone's A1 or A2 list.
        if state.ext.missing_downloads.iter().any(|m| m.tone_id == tone_id_s) {
            let mut still = Vec::new();

            for m in std::mem::take(&mut state.ext.missing_downloads) {
                match found_models
                    .iter()
                    .find(|fm| m.tone_id == tone_id_s && fm.id == m.model_id && !fm.download_url.is_empty())
                {
                    Some(fm) => state.ext.missing_imports_ready.push((m, fm.download_url.clone())),
                    None => still.push(m),
                }
            }

            state.ext.missing_downloads = still;
            let replies = state.ext.missing_replies.entry(tone_id_s.clone()).or_insert(0);
            *replies += 1;

            if *replies >= 2 {
                state.ext.missing_replies.remove(&tone_id_s);
                let lost: Vec<String> = state
                    .ext
                    .missing_downloads
                    .iter()
                    .filter(|m| m.tone_id == tone_id_s)
                    .map(|m| m.name.clone())
                    .collect();
                state.ext.missing_downloads.retain(|m| m.tone_id != tone_id_s);

                if !lost.is_empty() {
                    state.set_toast(tr_args("app.couldNotDownload", &[("lost", &lost.join(", "))]));
                }
            }
        }

        return true;
    }

    if req_id.starts_with("t3k:") {
        // A reply to a search, page or tab since left is cached, but only the latest is shown.
        let latest = req_id == state.ext.t3k_request;

        if latest {
            state.ext.t3k_loading = false;
        }

        if status < 200 || status >= 300 {
            if latest {
                if req_id.starts_with("t3k:favorites:") && status == 401 {
                    if !state.ext.t3k_fav_refresh_attempted {
                        state.ext.t3k_fav_refresh_attempted = true;
                        state.ext.t3k_fav_needs_refresh = true;
                        state.ext.t3k_fav_retry_after_refresh = true;
                        state.ext.t3k_loading = true;
                        state.ext.t3k_error.clear();
                    } else {
                        state.ext.t3k_auth_expired = true;
                        state.ext.t3k_loading = false;
                        state.ext.t3k_error.clear();
                        state.ext.t3k_tones.clear();
                    }
                } else {
                    state.ext.t3k_error = if !err.is_empty() {
                        err.to_string()
                    } else {
                        tr_args("common.http", &[("status", &status)])
                    };
                }
            }

            return true;
        }

        if req_id.starts_with("t3k:favorites:") {
            state.ext.t3k_auth_expired = false;
            state.ext.t3k_fav_refresh_attempted = false;
        }

        if latest {
            state.ext.t3k_error.clear();
        }

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            let total_pages = if let Some(tp) = val
                .get("total_pages")
                .or_else(|| val.get("totalPages"))
                .and_then(|v| v.as_i64())
            {
                Some((tp as i32).max(1))
            } else {
                val.get("total")
                    .or_else(|| val.get("total_count"))
                    .and_then(|v| v.as_i64())
                    .map(|tot| ((tot + 24) / 25).max(1) as i32)
            };

            if latest && let Some(tp) = total_pages {
                state.ext.t3k_total_pages = tp;
            }

            let arr = val
                .get("data")
                .or_else(|| val.get("tones"))
                .or_else(|| val.get("results"))
                .and_then(|v| v.as_array())
                .or_else(|| val.as_array());

            if let Some(items) = arr {
                let tones: Vec<Tone3000Tone> = items.iter().filter_map(parse_tone3000_tone).collect();

                if req_id.starts_with("t3k:favorites:") {
                    for t in &tones {
                        state.ext.t3k_favorites_ids.insert(t.id.clone());
                    }
                }

                let pages = if latest {
                    state.ext.t3k_total_pages
                } else {
                    total_pages.unwrap_or(1)
                };
                state
                    .ext
                    .t3k_query_cache
                    .insert(req_id.to_string(), (std::time::Instant::now(), tones.clone(), pages));

                if state.ext.t3k_query_cache.len() > 64 {
                    if let Some(oldest_k) = state
                        .ext
                        .t3k_query_cache
                        .iter()
                        .min_by_key(|(_, (ts, _, _))| *ts)
                        .map(|(k, _)| k.clone())
                    {
                        state.ext.t3k_query_cache.remove(&oldest_k);
                    }
                }

                if latest {
                    state.ext.t3k_tones = tones;
                }
            }
        } else if latest {
            state.ext.t3k_error = tr("app.anErrorOccurred").to_string();
        }

        return true;
    }

    if req_id.starts_with("backing:") {
        state.ext.backing_loading = false;

        if status < 200 || status >= 300 {
            let api_err = serde_json::from_str::<Value>(body_text).ok().and_then(|v| {
                v.get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|s| s.as_str())
                    .map(String::from)
            });
            state.ext.backing_error = api_err.unwrap_or_else(|| {
                if !err.is_empty() {
                    err.to_string()
                } else {
                    tr_args("common.http", &[("status", &status)])
                }
            });
            return true;
        }

        state.ext.backing_error.clear();

        if let Ok(val) = serde_json::from_str::<Value>(body_text) {
            if let Some(items) = val.get("items").and_then(|v| v.as_array()) {
                state.ext.backing_tracks = items
                    .iter()
                    .filter_map(|it| {
                        let vid = it
                            .get("id")
                            .and_then(|i| i.get("videoId").or(Some(i)))
                            .and_then(|x| x.as_str())?
                            .to_string();
                        let snip = it.get("snippet");
                        let raw_title = snip
                            .and_then(|s| s.get("title"))
                            .or_else(|| it.get("title"))
                            .and_then(|x| x.as_str())
                            .unwrap_or(tr("common.backingTrack"));
                        let raw_chan = snip
                            .and_then(|s| s.get("channelTitle"))
                            .or_else(|| it.get("channel"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("");
                        let thumbs = snip.and_then(|s| s.get("thumbnails"));
                        let thumb = thumbs
                            .and_then(|t| t.get("high").or_else(|| t.get("medium")).or_else(|| t.get("default")))
                            .and_then(|m| m.get("url"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string();
                        Some(BackingTrackVideo {
                            video_id: vid,
                            title: decode_html_entities(raw_title),
                            channel: decode_html_entities(raw_chan),
                            thumbnail_url: thumb,
                        })
                    })
                    .collect();
                let query = req_id.strip_prefix("backing:search:").unwrap_or("");
                let cached_items: Vec<Value> = state
                    .ext
                    .backing_tracks
                    .iter()
                    .map(|v| {
                        json!({
                            "videoId": v.video_id,
                            "title": v.title,
                            "channel": v.channel,
                            "thumbnailUrl": v.thumbnail_url,
                        })
                    })
                    .collect();
                state.ext.backing_search_cache_pending = Some(json!({
                    "query": query,
                    "items": cached_items,
                }));
            }
        } else {
            state.ext.backing_error = tr("app.anErrorOccurred").to_string();
        }

        return true;
    }

    if req_id == "ts-auth:me" {
        state.ext.community_auth_busy = false;

        if status >= 200 && status < 300 {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let user_v = val.get("data").and_then(|d| d.get("user")).or_else(|| val.get("user"));

                if let Some(u) = user_v.and_then(|v| v.as_object()) {
                    let dn = u
                        .get("displayName")
                        .or_else(|| u.get("handle"))
                        .or_else(|| u.get("email"))
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.creator"))
                        .to_string();
                    state.ext.community_account_name = dn.clone();
                    state.ext.community_user = Some(ToneSharingUser {
                        id: u.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        email: u.get("email").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        display_name: dn,
                        handle: u.get("handle").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        bio: u.get("bio").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    });
                } else {
                    state.ext.community_user = None;
                    state.ext.community_account_name.clear();
                }
            }
        } else if status == 401 || status == 403 {
            state.ext.community_user = None;
            state.ext.community_account_name.clear();
            state.ext.community_consent_accepted = None;
            state.ext.community_my_packs.clear();
            state.ext.community_session_expired = true;
        }

        return true;
    }

    if req_id == "ts-auth:start" {
        state.ext.community_auth_busy = false;

        if status >= 200 && status < 300 {
            state.ext.community_auth_step = "code".to_string();
            state.ext.community_auth_error.clear();
            state.set_toast(tr("app.verificationCodeSentToYour").to_string());
        } else {
            let api_err = serde_json::from_str::<Value>(body_text)
                .ok()
                .and_then(|v| {
                    v.get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|s| s.as_str())
                        .map(String::from)
                })
                .unwrap_or_else(|| {
                    if !err.is_empty() {
                        err.to_string()
                    } else {
                        tr_args("common.http", &[("status", &status)])
                    }
                });
            state.ext.community_auth_error = api_err;
        }

        return true;
    }

    if req_id == "ts-auth:verify" {
        state.ext.community_auth_busy = false;

        if status >= 200 && status < 300 {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let d = val.get("data").unwrap_or(&val);

                if let Some(u) = d.get("user").and_then(|v| v.as_object()) {
                    let dn = u
                        .get("displayName")
                        .or_else(|| u.get("handle"))
                        .or_else(|| u.get("email"))
                        .and_then(|x| x.as_str())
                        .unwrap_or(tr("common.creator"))
                        .to_string();
                    state.ext.community_account_name = dn.clone();
                    state.ext.community_user = Some(ToneSharingUser {
                        id: u.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        email: u.get("email").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        display_name: dn,
                        handle: u.get("handle").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        bio: u.get("bio").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    });
                }
            }

            state.ext.community_auth_step = "done".to_string();
            state.ext.community_auth_error.clear();
            state.ext.community_auth_just_verified = true;
            state.set_toast(tr("app.signedInToToneSharing").to_string());
        } else {
            let api_err = serde_json::from_str::<Value>(body_text)
                .ok()
                .and_then(|v| {
                    v.get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|s| s.as_str())
                        .map(String::from)
                })
                .unwrap_or_else(|| {
                    if !err.is_empty() {
                        err.to_string()
                    } else {
                        tr_args("common.http", &[("status", &status)])
                    }
                });
            state.ext.community_auth_error = api_err;
        }

        return true;
    }

    if let Some(pack_id) = req_id.strip_prefix("ts-pack-detail:") {
        if let Some(pd) = &mut state.ext.community_pack_detail {
            if pd.id == pack_id {
                pd.loading = false;

                if status >= 200 && status < 300 {
                    pd.error.clear();

                    if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                        let d = val.get("data").unwrap_or(&val);

                        if let Some(pack) = d.get("pack").and_then(|v| v.as_object()) {
                            if let Some(t) = pack.get("title").and_then(|x| x.as_str()) {
                                pd.title = t.to_string();
                            }

                            if let Some(desc) = pack.get("description").and_then(|x| x.as_str()) {
                                pd.description = desc.to_string();
                            }

                            if let Some(cr) = pack
                                .get("creatorDisplayName")
                                .or_else(|| pack.get("creatorName"))
                                .and_then(|x| x.as_str())
                            {
                                pd.creator_name = cr.to_string();
                            }
                        }

                        if let Some(items) = d.get("items").and_then(|v| v.as_array()) {
                            pd.items = items
                                .iter()
                                .filter_map(|it| {
                                    let iid = it
                                        .get("itemId")
                                        .or_else(|| it.get("id"))
                                        .and_then(|x| x.as_str())?
                                        .to_string();
                                    Some(CommunityPackItem {
                                        item_id: iid,
                                        title: it
                                            .get("title")
                                            .and_then(|x| x.as_str())
                                            .unwrap_or(tr("common.preset"))
                                            .to_string(),
                                        kind: it.get("type").and_then(|x| x.as_str()).unwrap_or("preset").to_string(),
                                        sort_order: it.get("sortOrder").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                                        description: it
                                            .get("description")
                                            .and_then(|x| x.as_str())
                                            .unwrap_or("")
                                            .to_string(),
                                        tags: it
                                            .get("tags")
                                            .and_then(|x| x.as_array())
                                            .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                                            .unwrap_or_default(),
                                    })
                                })
                                .collect();
                            pd.items.sort_by_key(|x| x.sort_order);
                        }
                    } else {
                        pd.error = tr("app.anErrorOccurred").to_string();
                    }
                } else {
                    pd.error = if !err.is_empty() {
                        err.to_string()
                    } else {
                        tr_args("common.http", &[("status", &status)])
                    };
                }
            }
        }

        return true;
    }

    if req_id == "t3k-health" {
        if status >= 200 && status < 300 {
            state.ext.t3k_health_status = tr_args("app.proxyHealthyHttp", &[("status", &status)]);
        } else {
            state.ext.t3k_health_status = tr_args(
                "app.proxyError",
                &[(
                    "err",
                    &(if !err.is_empty() {
                        err.to_string()
                    } else {
                        tr_args("common.http", &[("status", &status)])
                    }),
                )],
            );
        }

        state.set_toast(state.ext.t3k_health_status.clone());
        return true;
    }

    if req_id.starts_with("ts-del-item:") {
        if status >= 200 && status < 300 {
            if let Some(id) = req_id.strip_prefix("ts-del-item:") {
                state.ext.community_items.retain(|i| i.id != id);
            }

            state.set_toast(tr("app.deletedSharedPreset").to_string());
        } else {
            state.set_toast(tr_args("app.deleteFailedHttp", &[("status", &status)]));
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

        self.send(
            "setSignalPathNodeChannelMode",
            json!({ "nodeId": node_id, "channelMode": mode }),
        );
    }

    pub fn set_node_config(&self, state: &mut ClientState, node_id: &str, key: &str, value: &str) {
        if let Some(p) = &mut state.active_preset {
            if let Some(n) = p.graph.find_node_mut(node_id) {
                n.config.insert(key.to_string(), value.to_string());
            }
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

    pub fn save_effect_preset(&self, effect_type: &str, name: &str, node_id: &str) {
        self.send(
            "saveEffectPreset",
            json!({ "effectType": effect_type, "name": name, "nodeId": node_id }),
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
        // Nano Q keeps its zoom in native.zoom; the top-level zoom is the WebView's own page zoom.
        self.patch_ui_settings(json!({ "native": { "zoom": z } }));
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

    pub fn query_local_index(
        &self,
        state: &mut ClientState,
        scope: &str,
        folder_path: &str,
        query: &str,
        resource_type: &str,
        library_filter: &str,
        favorites: bool,
        sort: &str,
        tags: &[String],
        offset: usize,
        limit: usize,
    ) {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let req_id = format!("lidx-{id}");
        state.ext.local_index.active_request_id = req_id.clone();
        state.ext.local_index.loading = true;

        let engine_sort = match sort {
            "newest" => "modified",
            other => other,
        };

        let mut payload = json!({
            "requestId": req_id,
            "scope": scope,
            "folderPath": folder_path,
            "query": query,
            "resourceType": resource_type,
            "library": library_filter,
            "favorites": favorites,
            "sort": engine_sort,
            // Filtered by the engine across the whole index, not page by page here.
            "tags": tags,
            "offset": offset,
            "limit": limit,
        });

        if engine_sort == "modified" {
            payload["sortDescending"] = json!(true);
        }

        self.send("queryLocalIndex", payload);
    }

    pub fn clear_ui_background_image(&self, state: &mut ClientState) {
        state.ext.visualizer_bg_image.clear();
        state
            .ext
            .app_settings
            .remove(app_config::UI_VISUALIZER_BACKGROUND_IMAGE);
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

    pub fn save_composite_preset(&self, name: &str, description: &str) {
        self.save_composite_preset_with_id(name, description, "");
    }

    pub fn save_composite_preset_with_id(&self, name: &str, description: &str, id: &str) {
        let mut payload = json!({ "name": name, "description": description });

        if !id.is_empty() {
            payload["id"] = json!(id);
        }

        self.send("saveCompositePreset", payload);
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
        designed_peak_dbfs: Option<f64>,
        cleaned_preset: Option<&Value>,
    ) {
        let mut payload = json!({
            "presetId": preset_id,
            "name": name,
            "category": if category.is_empty() { "User" } else { category },
            "description": description,
            "tags": tags,
            "folderId": folder_id,
            "saveMode": save_mode,
            "includeGlobalSignalChain": false,
            "requireNewPresetId": save_mode == "save-as",
        });

        if save_mode == "save-as" && !preset_id.is_empty() {
            payload["sourcePresetId"] = json!(preset_id);
        }

        if let Some(pk) = designed_peak_dbfs {
            if pk.is_finite() {
                payload["designedPeakInputDbfs"] = json!((pk * 10.0).round() / 10.0);
            }
        }

        if let Some(cleaned) = cleaned_preset {
            payload["preset"] = cleaned.clone();
        }

        self.send("savePreset", payload);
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

    fn scale_guide_request(sg: &ScaleGuideState) -> Value {
        let mut req = json!({
            "mode": sg.mode,
            "key": sg.key_pitch_class(),
            "scale": sg.scale,
            "chord": sg.chord,
            "step": sg.progression_step,
            "tuning": sg.tuning,
            "capo": sg.capo,
            "position": sg.position,
            "arpeggioStyle": sg.arpeggio_style,
            "arpeggioStrings": sg.arpeggio_strings,
            "arpeggioSlides": sg.arpeggio_slides,
            "frets": 24,
        });

        let has_progression = if let Some(uid) = sg.progression.strip_prefix("u:") {
            if let Some((_, uname, uchords)) = sg.user_progressions.iter().find(|(id, _, _)| id == uid) {
                if !uchords.is_empty() {
                    req["progressionChords"] = json!(uchords);
                    req["progressionName"] = json!(uname);
                    let clamped_step = (sg.progression_step as usize).min(uchords.len().saturating_sub(1));
                    req["step"] = json!(clamped_step);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else if !sg.progression.is_empty() {
            let built_in = sg.progression.strip_prefix("b:").unwrap_or(&sg.progression);
            req["progression"] = json!(built_in);
            true
        } else {
            false
        };

        if has_progression && sg.mode == "arpeggio" {
            req["anchorStep"] = json!(sg.progression_anchor_step.max(0));
        }

        req
    }

    pub fn scale_guide_view(&self, sg: &ScaleGuideState) {
        let req = Self::scale_guide_request(sg);
        self.scale_guide_asked.replace(req.clone());
        self.send("scaleGuide", json!({ "action": "view", "request": req }));
    }

    /// Asks for the view unless the last one asked for is the same: the engine works it out from
    /// the request alone, so the answer is still good.
    pub fn scale_guide_view_if_changed(&self, sg: &ScaleGuideState) {
        if *self.scale_guide_asked.borrow() != Self::scale_guide_request(sg) {
            self.scale_guide_view(sg);
        }
    }

    pub fn scale_guide_play(&self, sg: &ScaleGuideState) {
        let req = Self::scale_guide_request(sg);

        if sg.mode == "chord" && !sg.current_chord_frets.is_empty() && sg.progression.is_empty() {
            self.send(
                "scaleGuide",
                json!({
                    "action": "playChord",
                    "volume": sg.play_volume,
                    "frets": sg.current_chord_frets,
                    "request": req
                }),
            );
        } else {
            let action = if sg.mode == "scale" && sg.progression.is_empty() && sg.position == 0 {
                "playScale"
            } else {
                "play"
            };
            self.send(
                "scaleGuide",
                json!({ "action": action, "volume": sg.play_volume, "request": req }),
            );
        }
    }

    pub fn scale_guide_play_bar(&self, sg: &ScaleGuideState, bar: usize) {
        let req = Self::scale_guide_request(sg);
        self.send(
            "scaleGuide",
            json!({ "action": "play", "volume": sg.play_volume, "bar": bar, "request": req }),
        );
    }

    pub fn scale_guide_play_chord_frets(&self, sg: &ScaleGuideState, frets: &[i32]) {
        let req = Self::scale_guide_request(sg);
        self.send(
            "scaleGuide",
            json!({ "action": "playChord", "volume": sg.play_volume, "frets": frets, "request": req }),
        );
    }

    pub fn scale_guide_set_volume(&self, volume: f64) {
        self.send(
            "scaleGuide",
            json!({ "action": "setVolume", "volume": volume.clamp(0.0, 1.0) }),
        );
    }

    pub fn save_scale_guide_settings(&self, state: &mut ClientState) {
        let sg = &state.ext.scale_guide;
        let prog_val = if sg.progression.is_empty() {
            String::new()
        } else if sg.progression.starts_with("u:") || sg.progression.starts_with("b:") {
            sg.progression.clone()
        } else {
            format!("b:{}", sg.progression)
        };
        let payload = json!({
            "mode": sg.mode,
            "key": sg.key_pitch_class(),
            "scale": sg.scale,
            "chord": sg.chord,
            "progression": prog_val,
            "tuning": sg.tuning,
            "labels": sg.labels_setting(),
            "position": sg.position,
            "capo": sg.capo,
            "leftHanded": sg.left_handed,
            "listenEverywhere": sg.listen_all_positions,
            "arpeggioStyle": sg.arpeggio_style,
            "arpeggioStrings": sg.arpeggio_strings,
            "arpeggioSlides": sg.arpeggio_slides,
            "playVolume": (sg.play_volume * 100.0).round() as i32,
        });
        self.set_app_setting(state, app_config::SCALE_GUIDE_VIEW, payload);
    }

    pub fn refresh_tone3000_oauth(&self) {
        self.send("refreshTone3000OAuth", json!({}));
    }

    // ── Practice Tool EQ / Loops / Links Persistence ─────────────────────
    pub fn send_practice_eq(&self, pt: &PracticeToolState) {
        self.send(
            "setPracticeToolEq",
            json!({
                "enabled": pt.eq_enabled,
                "params": {
                    "lowGain": pt.eq_bands_db[0],
                    "lowFreq": pt.eq_freqs[0],
                    "lowQ": pt.eq_qs[0],
                    "lowShape": pt.eq_low_shape,
                    "lowMidGain": pt.eq_bands_db[1],
                    "lowMidFreq": pt.eq_freqs[1],
                    "lowMidQ": pt.eq_qs[1],
                    "highMidGain": pt.eq_bands_db[2],
                    "highMidFreq": pt.eq_freqs[2],
                    "highMidQ": pt.eq_qs[2],
                    "highGain": pt.eq_bands_db[3],
                    "highFreq": pt.eq_freqs[3],
                    "highQ": pt.eq_qs[3],
                    "highShape": pt.eq_high_shape,
                }
            }),
        );
    }

    pub fn save_practice_loops(&self, state: &mut ClientState) {
        let p = &state.ext.practice;

        if p.file_path.is_empty() {
            return;
        }

        let loop_key = format!("{}|{:.2}", p.file_path.trim().to_lowercase(), p.duration_sec);
        let mut map = state
            .ext
            .app_settings
            .get(app_config::PRACTICE_TOOL_LOOPS)
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let arr: Vec<Value> = p
            .saved_loops
            .iter()
            .map(|l| {
                let mut v = json!({
                    "id": l.id,
                    "name": l.name,
                    "startSec": l.start_sec,
                    "endSec": l.end_sec,
                });

                if let Some(st) = &l.settings {
                    v["settings"] = st.to_json();
                }

                v
            })
            .collect();
        map.insert(loop_key, Value::Array(arr));
        self.set_app_setting(state, app_config::PRACTICE_TOOL_LOOPS, Value::Object(map));
    }

    // ── Setlist Pad Count & Effects Mode Persistence ─────────────────────
    pub fn set_pad_count(&self, state: &mut ClientState, count: usize) {
        let c = match count {
            4 | 6 | 8 => count,
            _ => 8,
        };

        state.ext.setlists.pad_count = c;
        self.set_app_setting(state, app_config::PERFORMANCE_PADS_PAD_COUNT, json!(c));
    }

    pub fn set_pad_mode(&self, state: &mut ClientState, effects_mode: bool) {
        state.ext.setlists.effects_mode = effects_mode;
        self.set_app_setting(
            state,
            app_config::PERFORMANCE_PADS_MODE,
            json!(if effects_mode { "effects" } else { "setlist" }),
        );
    }

    pub fn save_effect_pad_assignments(&self, state: &mut ClientState) {
        let mut obj = serde_json::Map::new();

        for (pid, list) in &state.ext.setlists.effect_assignments {
            let mut sorted = list.clone();
            sorted.sort_by_key(|a| a.pad_index);
            let arr: Vec<Value> = sorted
                .into_iter()
                .map(|a| {
                    json!({
                        "padIndex": a.pad_index,
                        "nodeId": a.node_id,
                        "effectType": a.effect_type,
                        "label": a.label,
                    })
                })
                .collect();
            obj.insert(pid.clone(), Value::Array(arr));
        }

        self.set_app_setting(state, app_config::PERFORMANCE_PADS_ASSIGNMENTS, Value::Object(obj));
    }

    // ── Preset Details, Tone Sharing Auth/Publish/Pack & Tone3000 ────────
    pub fn get_preset_by_id(&self, preset_id: &str) {
        if !preset_id.is_empty() {
            self.send(
                "getPresetById",
                json!({ "presetId": preset_id, "requestId": format!("inspect-{preset_id}") }),
            );
        }
    }

    pub fn cancel_preview_resource(&self, node_id: &str, resource_index: i32) {
        self.send(
            "cancelPreviewResource",
            json!({ "nodeId": node_id, "resourceIndex": resource_index, "restoreOriginal": true }),
        );
    }

    pub fn check_tone3000_health(&self) {
        self.http_get("t3k-health", &format!("{TONE3000_API}/health"), "{}", false);
    }

    fn ts_headers(state: &ClientState, json_ct: bool) -> String {
        let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");
        let mut m = serde_json::Map::new();

        if !sid.is_empty() {
            m.insert("x-session-id".into(), json!(sid));
        }

        if json_ct {
            m.insert("Content-Type".into(), json!("application/json"));
        }

        Value::Object(m).to_string()
    }

    pub fn ts_auth_me(&self, state: &mut ClientState) {
        let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

        if sid.is_empty() {
            state.ext.community_user = None;
            state.ext.community_account_name.clear();
            return;
        }

        state.ext.community_auth_busy = true;
        let hdrs = Self::ts_headers(state, false);
        self.http_get("ts-auth:me", &format!("{TONE_SHARING_API}/auth/me"), &hdrs, false);
    }

    pub fn ts_auth_start(&self, state: &mut ClientState, email: &str) {
        state.ext.community_auth_busy = true;
        state.ext.community_auth_error.clear();
        let body = json!({ "email": email.trim() }).to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-auth:start",
            "POST",
            &format!("{TONE_SHARING_API}/auth/start"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn ts_auth_verify(&self, state: &mut ClientState, email: &str, code: &str) {
        state.ext.community_auth_busy = true;
        state.ext.community_auth_error.clear();
        let body = json!({ "email": email.trim(), "code": code.trim() }).to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-auth:verify",
            "POST",
            &format!("{TONE_SHARING_API}/auth/verify"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn ts_auth_logout(&self, state: &mut ClientState) {
        let hdrs = Self::ts_headers(state, false);
        self.http_request(
            "ts-auth:logout",
            "POST",
            &format!("{TONE_SHARING_API}/auth/logout"),
            &hdrs,
            &[],
            false,
        );
        self.set_app_setting(state, app_config::TONE_SHARING_SESSION_ID, Value::Null);
        state.ext.community_user = None;
        state.ext.community_account_name.clear();
        state.ext.community_consent_accepted = None;
        state.ext.community_my_packs.clear();

        if state.ext.community_request.starts_with("community:mine:") {
            state.ext.community_items.clear();
        }

        state.set_toast(tr("app.signedOutOfToneSharing").to_string());
    }

    pub fn ts_fetch_my_packs(&self, state: &ClientState) {
        if state
            .ext
            .setting_str(app_config::TONE_SHARING_SESSION_ID, "")
            .is_empty()
        {
            return;
        }

        let hdrs = Self::ts_headers(state, false);
        self.http_get(
            "ts-my-packs",
            &format!("{TONE_SHARING_API}/packs/me/list?page=1&pageSize=100"),
            &hdrs,
            false,
        );
    }

    pub fn ts_fetch_pack_detail(&self, state: &mut ClientState, item: &CommunityItem) {
        state.ext.community_pack_detail = Some(CommunityPackDetail {
            id: item.id.clone(),
            title: item.title.clone(),
            description: item.description.clone(),
            creator_name: item.creator_name.clone(),
            items: Vec::new(),
            loading: true,
            error: String::new(),
        });
        let hdrs = Self::ts_headers(state, false);
        self.http_get(
            &format!("ts-pack-detail:{}", item.id),
            &format!("{TONE_SHARING_API}/packs/{}", item.id),
            &hdrs,
            false,
        );
    }

    pub fn ts_delete_item(&self, state: &ClientState, item_id: &str) {
        let hdrs = Self::ts_headers(state, false);
        self.http_request(
            &format!("ts-del-item:{item_id}"),
            "DELETE",
            &format!("{TONE_SHARING_API}/items/{item_id}"),
            &hdrs,
            &[],
            false,
        );
    }

    pub fn ts_begin_publish(
        &self,
        state: &mut ClientState,
        preset_id: &str,
        title: &str,
        description: &str,
        tags: Vec<String>,
        pack_id: &str,
    ) {
        state.ext.community_publish_gen = state.ext.community_publish_gen.wrapping_add(1);
        let pub_gen = state.ext.community_publish_gen;
        state.ext.community_publish = ToneSharingPublishState {
            pack_id: pack_id.to_string(),
            preset_id: preset_id.to_string(),
            title: title.to_string(),
            description: description.to_string(),
            tags,
            step: "building".to_string(),
            error: String::new(),
            public_b64: String::new(),
            private_b64: String::new(),
            public_asset_id: String::new(),
            private_asset_id: String::new(),
            published_item_id: String::new(),
        };
        self.send(
            "buildToneSharingPresetArchives",
            json!({ "requestId": format!("ts-pub-{pub_gen}-{preset_id}"), "presetId": preset_id }),
        );
    }

    pub fn start_tone_sharing_publish_uploads(&self, state: &mut ClientState) {
        let pub_bytes = decode_base64_bytes(&state.ext.community_publish.public_b64);

        if pub_bytes.is_empty() {
            state.ext.community_publish.step = "error".to_string();
            state.ext.community_publish.error = tr("app.emptyArchiveGenerated").to_string();
            return;
        }

        let body = json!({
            "kind": "item_payload",
            "mimeType": "application/zip",
            "byteSize": pub_bytes.len(),
        })
        .to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-pub:init-pub",
            "POST",
            &format!("{TONE_SHARING_API}/uploads/init"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn advance_tone_sharing_http_flow(&self, m: &Value, state: &mut ClientState) {
        let req_id = m.get("requestId").and_then(|v| v.as_str()).unwrap_or("");
        let status = m.get("status").and_then(|v| v.as_i64()).unwrap_or(0);
        let body_text = m.get("bodyText").and_then(|v| v.as_str()).unwrap_or("");

        // Persist sessionId returned inside JSON body of /auth/verify
        if req_id == "ts-auth:verify" && status >= 200 && status < 300 {
            if let Ok(val) = serde_json::from_str::<Value>(body_text) {
                let sid = val
                    .get("data")
                    .and_then(|d| d.get("sessionId"))
                    .or_else(|| val.get("sessionId"))
                    .and_then(|s| s.as_str());

                if let Some(s) = sid.filter(|s| !s.is_empty()) {
                    self.set_app_setting(state, app_config::TONE_SHARING_SESSION_ID, json!(s));
                }
            }

            return;
        }

        // Tone3000 Tone2Vec audio-clip similarity 3-step pipeline:
        // 1) POST /uploads -> 2) PUT WAV to presigned URL -> 3) POST /embeddings -> 4) POST /models/similar
        if let Some(rest) = req_id.strip_prefix("t3k-audio-upload:") {
            let seq = rest.parse::<u64>().unwrap_or(0);

            if seq != state.ext.t3k_audio_req_seq {
                return;
            }

            if status < 200 || status >= 300 {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_pending_wav.clear();
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = if status == 429 {
                    tr("tone3000.tooManyAudioSearchesRight").to_string()
                } else {
                    tr_args("tone3000.audioUploadRequestFailed", &[("status", &status)])
                };
                return;
            }

            let val: Value = serde_json::from_str(body_text).unwrap_or(Value::Null);
            let upload_id = val.get("upload_id").and_then(|v| v.as_str()).unwrap_or("");
            let put_url = val.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let put_method = val.get("method").and_then(|v| v.as_str()).unwrap_or("PUT");
            let safe_url = put_url.starts_with("https://")
                || put_url.starts_with("http://localhost")
                || put_url.starts_with("http://127.0.0.1");

            if upload_id.is_empty() || !safe_url {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_pending_wav.clear();
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr("tone3000.tone3000ReturnedAnInvalidUpload").to_string();
                return;
            }

            let mut hdr_map = serde_json::Map::new();

            if let Some(hobj) = val.get("headers").and_then(|v| v.as_object()) {
                for (k, v) in hobj {
                    if let Some(sv) = v.as_str() {
                        hdr_map.insert(k.clone(), json!(sv));
                    }
                }
            }

            let wav_bytes = std::mem::take(&mut state.ext.t3k_audio_pending_wav);
            self.http_request(
                &format!("t3k-audio-put:{seq}:{upload_id}"),
                put_method,
                put_url,
                &Value::Object(hdr_map).to_string(),
                &wav_bytes,
                false,
            );
            return;
        }

        if let Some(rest) = req_id.strip_prefix("t3k-audio-put:") {
            let Some((seq_s, upload_id)) = rest.split_once(':') else {
                return;
            };

            if seq_s.parse::<u64>().unwrap_or(0) != state.ext.t3k_audio_req_seq {
                return;
            }

            if status < 200 || status >= 300 {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr_args("tone3000.audioUploadFailedPleaseTry", &[("status", &status)]);
                return;
            }

            let body = json!({ "upload_id": upload_id }).to_string();
            let (url, hdrs) = Self::t3k_hybrid_post_target(state, "/embeddings");
            self.http_request(
                &format!("t3k-audio-embed:{seq_s}"),
                "POST",
                &url,
                &hdrs,
                body.as_bytes(),
                false,
            );
            return;
        }

        if let Some(rest) = req_id.strip_prefix("t3k-audio-embed:") {
            let seq = rest.parse::<u64>().unwrap_or(0);

            if seq != state.ext.t3k_audio_req_seq {
                return;
            }

            if status < 200 || status >= 300 {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr_args("common.similarModelSearchFailed", &[("status", &status)]);
                return;
            }

            let val: Value = serde_json::from_str(body_text).unwrap_or(Value::Null);
            let embedding = val
                .get("embedding")
                .or_else(|| val.get("data").and_then(|d| d.get("embedding")))
                .cloned();

            let Some(emb) = embedding.filter(|v| v.is_array()) else {
                state.ext.t3k_audio_loading = false;
                state.ext.t3k_audio_status.clear();
                state.ext.t3k_audio_error = tr("app.anErrorOccurred").to_string();
                return;
            };

            let mut payload = json!({ "embedding": emb, "limit": 20 });
            let gear = state.ext.t3k_audio_gear.as_str();

            if gear != "all" && !gear.is_empty() {
                let api_g = match gear {
                    "full-rig" => "amp-cab",
                    "preamp" => "outboard",
                    g => g,
                };

                payload["gear"] = json!([api_g]);
            }

            if state.ext.t3k_audio_verified_only {
                payload["verified_only"] = json!(true);
            }

            let body = payload.to_string();
            let (url, hdrs) = Self::t3k_hybrid_post_target(state, "/models/similar");
            self.http_request(
                &format!("t3k-similar-model:{seq}:clip"),
                "POST",
                &url,
                &hdrs,
                body.as_bytes(),
                false,
            );
            return;
        }

        if !req_id.starts_with("ts-pub:") {
            return;
        }

        if status < 200 || status >= 300 {
            let api_err = serde_json::from_str::<Value>(body_text)
                .ok()
                .and_then(|v| {
                    v.get("error")
                        .and_then(|e| e.get("message"))
                        .and_then(|s| s.as_str())
                        .map(String::from)
                })
                .unwrap_or_else(|| tr_args("app.publishFailedAtHttp", &[("reqId", &req_id), ("status", &status)]));

            if req_id.starts_with("ts-pub:pack-") {
                // The preset is published; only adding it to the pack failed.
                state.set_toast(tr_args(
                    "toneSharing.thePackUpdateFailed",
                    &[
                        ("outcome", &tr("toneSharing.presetPublished")),
                        ("message", &api_err),
                        ("shareNote", &""),
                    ],
                ));
                return;
            }

            state.ext.community_publish.step = "error".to_string();
            state.ext.community_publish.error = api_err;
            return;
        }

        let val: Value = serde_json::from_str(body_text).unwrap_or(Value::Null);
        let d = val.get("data").unwrap_or(&val);

        match req_id {
            "ts-pub:init-pub" => {
                if let Some(uid) = d.get("uploadId").and_then(|x| x.as_str()) {
                    let bytes = decode_base64_bytes(&state.ext.community_publish.public_b64);
                    let mut hm = serde_json::Map::new();
                    let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

                    if !sid.is_empty() {
                        hm.insert("x-session-id".into(), json!(sid));
                    }

                    hm.insert("Content-Type".into(), json!("application/zip"));
                    self.http_request(
                        &format!("ts-pub:put-pub:{uid}"),
                        "PUT",
                        &format!("{TONE_SHARING_API}/uploads/{uid}"),
                        &Value::Object(hm).to_string(),
                        &bytes,
                        false,
                    );
                } else {
                    state.ext.community_publish.step = "error".to_string();
                    state.ext.community_publish.error = tr("app.anErrorOccurred").to_string();
                }
            }
            _ if req_id.starts_with("ts-pub:put-pub:") => {
                let uid = req_id.trim_start_matches("ts-pub:put-pub:");
                let body = json!({ "uploadId": uid }).to_string();
                let hdrs = Self::ts_headers(state, true);
                self.http_request(
                    "ts-pub:done-pub",
                    "POST",
                    &format!("{TONE_SHARING_API}/uploads/complete"),
                    &hdrs,
                    body.as_bytes(),
                    false,
                );
            }
            "ts-pub:done-pub" => {
                let aid = d.get("assetId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                state.ext.community_publish.public_asset_id = aid.clone();
                let priv_bytes = decode_base64_bytes(&state.ext.community_publish.private_b64);

                if priv_bytes.is_empty() {
                    state.ext.community_publish.private_asset_id = aid;
                    self.ts_submit_publish_item(state);
                } else {
                    let body =
                        json!({ "kind": "item_payload", "mimeType": "application/zip", "byteSize": priv_bytes.len() })
                            .to_string();
                    let hdrs = Self::ts_headers(state, true);
                    self.http_request(
                        "ts-pub:init-priv",
                        "POST",
                        &format!("{TONE_SHARING_API}/uploads/init"),
                        &hdrs,
                        body.as_bytes(),
                        false,
                    );
                }
            }
            "ts-pub:init-priv" => {
                if let Some(uid) = d.get("uploadId").and_then(|x| x.as_str()) {
                    let bytes = decode_base64_bytes(&state.ext.community_publish.private_b64);
                    let mut hm = serde_json::Map::new();
                    let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");

                    if !sid.is_empty() {
                        hm.insert("x-session-id".into(), json!(sid));
                    }

                    hm.insert("Content-Type".into(), json!("application/zip"));
                    self.http_request(
                        &format!("ts-pub:put-priv:{uid}"),
                        "PUT",
                        &format!("{TONE_SHARING_API}/uploads/{uid}"),
                        &Value::Object(hm).to_string(),
                        &bytes,
                        false,
                    );
                } else {
                    state.ext.community_publish.step = "error".to_string();
                    state.ext.community_publish.error = tr("app.anErrorOccurred").to_string();
                }
            }
            _ if req_id.starts_with("ts-pub:put-priv:") => {
                let uid = req_id.trim_start_matches("ts-pub:put-priv:");
                let body = json!({ "uploadId": uid }).to_string();
                let hdrs = Self::ts_headers(state, true);
                self.http_request(
                    "ts-pub:done-priv",
                    "POST",
                    &format!("{TONE_SHARING_API}/uploads/complete"),
                    &hdrs,
                    body.as_bytes(),
                    false,
                );
            }
            "ts-pub:done-priv" => {
                state.ext.community_publish.private_asset_id =
                    d.get("assetId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                self.ts_submit_publish_item(state);
            }
            "ts-pub:create" => {
                if let Some(item_id) = d.get("item").and_then(|i| i.get("id")).and_then(|x| x.as_str()) {
                    state.ext.community_publish.published_item_id = item_id.to_string();
                    state.ext.community_publish.step = "publishing".to_string();
                    let hdrs = Self::ts_headers(state, true);
                    self.http_request(
                        "ts-pub:publish",
                        "POST",
                        &format!("{TONE_SHARING_API}/items/{item_id}/publish"),
                        &hdrs,
                        b"{}",
                        false,
                    );
                } else {
                    state.ext.community_publish.step = "error".to_string();
                    state.ext.community_publish.error = tr("app.anErrorOccurred").to_string();
                }
            }
            "ts-pub:publish" => {
                state.ext.community_publish.step = "done".to_string();
                state.ext.community_publish.error.clear();
                let pack_id = state.ext.community_publish.pack_id.clone();

                if pack_id.is_empty() {
                    state.set_toast(tr_args(
                        "app.publishedToToneSharing",
                        &[("title", &state.ext.community_publish.title)],
                    ));
                } else {
                    // Into the pack chosen in the dialog: its items as they are, plus this one, as the
                    // web UI's addItemToExistingPack.
                    let hdrs = Self::ts_headers(state, false);
                    self.http_get(
                        &format!("ts-pub:pack-get:{pack_id}"),
                        &format!("{TONE_SHARING_API}/packs/{pack_id}"),
                        &hdrs,
                        false,
                    );
                }
            }
            _ if req_id.starts_with("ts-pub:pack-get:") => {
                let pack_id = req_id.trim_start_matches("ts-pub:pack-get:");
                let mut ids: Vec<String> = d
                    .get("items")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|it| {
                                it.get("itemId")
                                    .or_else(|| it.get("id"))
                                    .and_then(|x| x.as_str())
                                    .map(String::from)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let item_id = state.ext.community_publish.published_item_id.clone();

                if !ids.contains(&item_id) {
                    ids.push(item_id);
                }

                let hdrs = Self::ts_headers(state, true);
                let body = json!({ "itemIds": ids }).to_string();
                self.http_request(
                    &format!("ts-pub:pack-add:{pack_id}"),
                    "POST",
                    &format!("{TONE_SHARING_API}/packs/{pack_id}/items"),
                    &hdrs,
                    body.as_bytes(),
                    false,
                );
            }
            _ if req_id.starts_with("ts-pub:pack-add:") => {
                state.set_toast(tr_args(
                    "toneSharing.addedToThePack",
                    &[("outcome", &tr("toneSharing.presetPublished")), ("shareNote", &"")],
                ));
            }
            _ => {}
        }
    }

    fn ts_submit_publish_item(&self, state: &mut ClientState) {
        let p = &state.ext.community_publish;
        let body = json!({
            "type": "preset",
            "title": p.title,
            "description": p.description,
            "tags": p.tags,
            "payloadAssetId": p.public_asset_id,
            "privatePayloadAssetId": p.private_asset_id,
            "sourcePresetId": p.preset_id,
        })
        .to_string();
        let hdrs = Self::ts_headers(state, true);
        self.http_request(
            "ts-pub:create",
            "POST",
            &format!("{TONE_SHARING_API}/items"),
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    // ── Collections: Blends, Composites, Custom WASM, Layout Designer ────
    pub fn save_blend_definition(&self, blend: &BlendDefinition) {
        let mappings: Vec<Value> = blend
            .model_mappings
            .iter()
            .map(|m| {
                json!({
                    "id": m.resource_id,
                    "name": m.name,
                    "parameterId": m.parameter_id,
                    "parameterValue": m.parameter_value,
                    "parameters": m.parameters,
                    "levelTrimDb": m.level_trim_db,
                })
            })
            .collect();
        let models: Vec<String> = if !blend.models.is_empty() {
            blend.models.clone()
        } else {
            blend
                .model_mappings
                .iter()
                .map(|m| m.resource_id.clone())
                .filter(|s| !s.is_empty())
                .collect()
        };
        let mut parameters = blend.parameters.clone();

        if parameters.is_empty() {
            for m in &blend.model_mappings {
                for k in m.parameters.keys() {
                    if !parameters.contains(k) {
                        parameters.push(k.clone());
                    }
                }

                if !m.parameter_id.is_empty() && !parameters.contains(&m.parameter_id) {
                    parameters.push(m.parameter_id.clone());
                }
            }
        }

        let blend_mode = if blend.mode.is_empty() {
            "interpolate"
        } else {
            blend.mode.as_str()
        };
        let mut obj = json!({
            "id": blend.id,
            "name": blend.name,
            "blendMode": blend_mode,
            "mode": blend_mode,
            "axis": blend.axis,
            "parameters": parameters,
            "models": models,
            "modelMappings": mappings,
        });

        if !blend.category.is_empty() {
            obj["category"] = json!(blend.category);
        }

        if !blend.tone_group_id.is_empty() {
            obj["toneGroupId"] = json!(blend.tone_group_id);
        }

        if !blend.tone_group_title.is_empty() {
            obj["toneGroupTitle"] = json!(blend.tone_group_title);
        }

        self.send("saveBlendDefinition", json!({ "blend": obj }));
    }

    pub fn delete_blend_definition(&self, blend_id: &str) {
        self.send("deleteBlendDefinition", json!({ "blendId": blend_id }));
    }

    pub fn new_composite(&self, name: &str, category: &str) {
        self.send("newComposite", json!({ "name": name, "category": category }));
    }

    pub fn open_composite_for_edit(&self, composite_id: &str) {
        self.send("openCompositeForEdit", json!({ "compositeId": composite_id }));
    }

    pub fn clone_composite(&self, composite_id: &str) {
        self.send("cloneComposite", json!({ "compositeId": composite_id }));
    }

    pub fn delete_composite_definition(&self, id: &str) {
        self.send("deleteCompositeDefinition", json!({ "id": id }));
    }

    // ── Thin-UI shared backend actions (UiBackendService & UiBackendBlendLayoutService) ──
    pub fn validate_preset(&self, preset: Option<Value>) {
        let payload = match preset {
            Some(p) => json!({ "preset": p }),
            None => json!({}),
        };

        self.send("validatePreset", payload);
    }

    pub fn cleanup_preset(&self, preset: Option<Value>) {
        let payload = match preset {
            Some(p) => json!({ "preset": p }),
            None => json!({}),
        };

        self.send("cleanupPreset", payload);
    }

    pub fn duplicate_preset(&self, preset_id: &str, name: Option<&str>, folder_id: Option<&str>) {
        let mut p = json!({ "presetId": preset_id });

        if let Some(n) = name {
            p["name"] = json!(n);
        }

        if let Some(f) = folder_id {
            p["folderId"] = json!(f);
        }

        self.send("duplicatePreset", p);
    }

    pub fn get_resource_tag_facets(&self, resource_type: &str) {
        self.send("getResourceTagFacets", json!({ "resourceType": resource_type }));
    }

    pub fn move_preset_folder(&self, folder_id: &str, new_parent_id: &str) {
        self.send(
            "movePresetFolder",
            json!({ "folderId": folder_id, "parentId": new_parent_id }),
        );
    }

    pub fn get_resource_thumbnails(&self, resource_ids: &[String]) {
        self.send("getResourceThumbnails", json!({ "resourceIds": resource_ids }));
    }

    pub fn save_resource_thumbnail(&self, resource_id: &str, data_url: &str) {
        self.send(
            "saveResourceThumbnail",
            json!({ "resourceId": resource_id, "dataUrl": data_url }),
        );
    }

    pub fn update_library_resource_category(&self, resource_type: &str, resource_id: &str, category: &str) {
        self.send(
            "batchUpdateLibraryResources",
            json!({
                "updates": [{
                    "resourceType": resource_type,
                    "resourceId": resource_id,
                    "category": category,
                }],
            }),
        );
    }

    pub fn ts_update_profile(&self, display_name: &str, bio: &str) {
        self.tone_sharing_action(json!({
            "action": "updateProfile",
            "profile": {
                "displayName": display_name,
                "bio": bio,
            },
        }));
    }

    pub fn ts_save_pack(&self, pack_id: &str, title: &str, description: &str) {
        self.ts_save_pack_with_status(pack_id, title, description, false);
    }

    pub fn ts_save_pack_with_status(&self, pack_id: &str, title: &str, description: &str, publish: bool) {
        self.tone_sharing_action(json!({
            "action": if publish { "publishPack" } else { "savePack" },
            "packId": pack_id,
            "pack": {
                "title": title,
                "description": description,
                "status": if publish { "published" } else { "draft" },
            },
        }));
    }

    pub fn delete_resource_group(&self, tone_id: &str, resource_ids: &[String]) {
        self.send(
            "deleteResourceGroup",
            json!({ "toneId": tone_id, "resourceIds": resource_ids }),
        );
    }

    pub fn arm_control_midi_learn(
        &self,
        address: &str,
        scope: &str,
        node_id: Option<&str>,
        label: &str,
        mode: Option<i32>,
    ) {
        let mut p = json!({ "address": address, "scope": scope, "label": label });

        if let Some(nid) = node_id {
            p["nodeId"] = json!(nid);
        }

        if let Some(m) = mode {
            p["mode"] = json!(m);
        }

        self.send("armControlMidiLearn", p);
    }

    pub fn clear_control_midi_learn(&self, address: &str, scope: &str, node_id: Option<&str>) {
        let mut p = json!({ "address": address, "scope": scope });

        if let Some(nid) = node_id {
            p["nodeId"] = json!(nid);
        }

        self.send("clearControlMidiLearn", p);
    }

    pub fn practice_project_action(&self, payload: Value) {
        self.send("practiceProjectAction", payload);
    }

    pub fn scale_guide_progression_action(&self, payload: Value) {
        self.send("scaleGuideProgressionAction", payload);
    }

    pub fn get_collection_usage(&self) {
        self.send("getCollectionUsage", json!({}));
    }

    pub fn blend_tool_action(&self, payload: Value) {
        self.send("blendToolAction", payload);
    }

    pub fn layout_preference_action(&self, payload: Value) {
        self.send("layoutPreferenceAction", payload);
    }

    pub fn patch_effect_layout(&self, effect_type: &str, layout_id: &str, blend_id: Option<&str>, layout_patch: Value) {
        let mut p = json!({ "effectType": effect_type, "layoutId": layout_id, "layout": layout_patch });

        if let Some(b) = blend_id {
            if !b.is_empty() {
                p["blendId"] = json!(b);
            }
        }

        self.send("patchEffectLayout", p);
    }

    // ── Thin-UI shared remote backend actions (ToneSharing / Tone3000 / Jam Backing) ──
    pub fn tone_sharing_action(&self, payload: Value) {
        self.send("toneSharingAction", payload);
    }

    pub fn tone3000_action(&self, payload: Value) {
        self.send("tone3000Action", payload);
    }

    pub fn jam_backing_action(&self, payload: Value) {
        self.send("jamBackingAction", payload);
    }

    pub fn save_active_as_composite(
        &self,
        save_as_new: bool,
        id: &str,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
        exposed_params: &[CompositeExposedParam],
        exposed_resources: &[CompositeExposedResource],
    ) {
        let ep: Vec<Value> = exposed_params
            .iter()
            .map(|p| {
                let mut o = json!({
                    "paramId": p.param_id,
                    "displayName": p.display_name,
                    "nodeId": p.node_id,
                    "nodeParamKey": p.node_param_key,
                    "unit": p.unit,
                    "curve": if p.curve.is_empty() { "linear" } else { p.curve.as_str() },
                });

                if let Some(v) = p.min_value {
                    o["minValue"] = json!(v);
                }

                if let Some(v) = p.max_value {
                    o["maxValue"] = json!(v);
                }

                if let Some(v) = p.default_value {
                    o["defaultValue"] = json!(v);
                }

                o
            })
            .collect();
        let er: Vec<Value> = exposed_resources
            .iter()
            .map(|r| {
                json!({
                    "resourceId": r.resource_id,
                    "displayName": r.display_name,
                    "nodeId": r.node_id,
                    "resourceType": r.resource_type,
                    "resourceIndex": r.resource_index,
                    "allowBrowseFile": r.allow_browse_file,
                })
            })
            .collect();
        let mut payload = json!({
            "saveAsNew": save_as_new,
            "name": name,
            "effectCategory": category,
            "category": category,
            "description": description,
            "tags": tags,
            "exposedParams": ep,
            "exposedResources": er,
        });

        if !id.is_empty() && !save_as_new {
            payload["id"] = json!(id);
        }

        self.send("saveActiveAsComposite", payload);
    }

    pub fn update_active_composite_spec(
        &self,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
        exposed_params: &[CompositeExposedParam],
        exposed_resources: &[CompositeExposedResource],
    ) {
        let ep: Vec<Value> = exposed_params
            .iter()
            .map(|p| {
                let mut o = json!({
                    "paramId": p.param_id,
                    "displayName": p.display_name,
                    "nodeId": p.node_id,
                    "nodeParamKey": p.node_param_key,
                    "unit": p.unit,
                    "curve": if p.curve.is_empty() { "linear" } else { p.curve.as_str() },
                });

                if let Some(v) = p.min_value {
                    o["minValue"] = json!(v);
                }

                if let Some(v) = p.max_value {
                    o["maxValue"] = json!(v);
                }

                if let Some(v) = p.default_value {
                    o["defaultValue"] = json!(v);
                }

                o
            })
            .collect();
        let er: Vec<Value> = exposed_resources
            .iter()
            .map(|r| {
                json!({
                    "resourceId": r.resource_id,
                    "displayName": r.display_name,
                    "nodeId": r.node_id,
                    "resourceType": r.resource_type,
                    "resourceIndex": r.resource_index,
                    "allowBrowseFile": r.allow_browse_file,
                })
            })
            .collect();
        self.send(
            "updateActiveCompositeSpec",
            json!({
                "name": name,
                "effectCategory": category,
                "category": category,
                "description": description,
                "tags": tags,
                "exposedParams": ep,
                "exposedResources": er,
            }),
        );
    }

    pub fn cancel_composite_edit(&self) {
        self.send("cancelCompositeEdit", json!({}));
    }

    pub fn save_current_custom_effect(
        &self,
        node_id: &str,
        name: &str,
        category: &str,
        description: &str,
        tags: &[String],
    ) {
        self.send(
            "saveCurrentCustomEffect",
            json!({
                "nodeId": node_id,
                "applyToNode": true,
                "entry": {
                    "name": name,
                    "category": category,
                    "description": description,
                    "tags": tags,
                }
            }),
        );
    }

    pub fn delete_custom_effect_entry(&self, id: &str) {
        self.send("deleteCustomEffectEntry", json!({ "id": id }));
    }

    pub fn save_effect_layout(&self, effect_type: &str, blend_id: &str, layout_id: &str, layout_json: Value) {
        let mut p = json!({
            "effectType": effect_type,
            "layoutId": layout_id,
            "layout": layout_json,
        });

        if !blend_id.is_empty() {
            p["blendId"] = json!(blend_id);
        }

        self.send("saveEffectLayout", p);
    }

    pub fn delete_effect_layout(&self, effect_type: &str, layout_id: &str) {
        self.send(
            "deleteLayout",
            json!({ "effectType": effect_type, "layoutId": layout_id }),
        );
    }

    pub fn export_effect_layout(&self, file_name: &str, layout_json: Value) {
        self.send(
            "exportEffectLayout",
            json!({ "fileName": file_name, "layout": layout_json }),
        );
    }

    pub fn import_effect_layout(&self, layout_id: &str) {
        self.send("importEffectLayout", json!({ "layoutId": layout_id }));
    }

    pub fn browse_layout_image(&self, layout_id: &str, purpose: &str) {
        self.send(
            "browseLayoutImage",
            json!({ "layoutId": layout_id, "purpose": purpose }),
        );
    }

    pub fn set_layout_image_category(&self, image_id: &str, category: &str) {
        self.send(
            "setLayoutImageCategory",
            json!({ "imageId": image_id, "category": category }),
        );
    }

    pub fn set_layout_image_credit(&self, image_id: &str, license: &str, credit: &str) {
        self.send(
            "setLayoutImageCredit",
            json!({ "imageId": image_id, "license": license, "credit": credit }),
        );
    }

    pub fn save_blend_archive(&self, file_name: &str, zip_bytes: &[u8]) {
        self.send(
            "saveBlendArchive",
            json!({
                "fileName": file_name,
                "data": encode_base64(zip_bytes),
            }),
        );
    }

    pub fn import_generated_custom_effect(&self, node_id: &str) {
        self.send("importGeneratedCustomEffect", json!({ "nodeId": node_id }));
    }

    pub fn export_generated_custom_effect_bundle(&self, file_name: &str, zip_bytes: &[u8]) {
        self.send(
            "exportGeneratedCustomEffectBundle",
            json!({
                "fileName": file_name,
                "data": encode_base64(zip_bytes),
            }),
        );
    }

    pub fn scale_guide_play_note(&self, midi: i32, volume: f64) {
        self.send(
            "scaleGuide",
            json!({ "action": "playNote", "midi": midi, "volume": volume }),
        );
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
        // Each request has its own id, so only the list last asked for lands (`community_request`).
        state.ext.community_request = format!("community:{section}:{}", next_request_seq());

        if section == "installed" {
            state.ext.community_loading = false;
            state.ext.community_error.clear();
            let mut items = Vec::new();

            if let Some(arr) = state
                .ext
                .app_settings
                .get(app_config::TONE_SHARING_INSTALLED_PACKS)
                .and_then(|v| v.as_array())
            {
                for it in arr {
                    if let Some(id) = it.get("id").and_then(|x| x.as_str()) {
                        items.push(CommunityItem {
                            id: id.to_string(),
                            kind: it.get("kind").and_then(|x| x.as_str()).unwrap_or("pack").to_string(),
                            item_type: it.get("kind").and_then(|x| x.as_str()).unwrap_or("pack").to_string(),
                            title: it
                                .get("title")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("app.installedPack"))
                                .to_string(),
                            description: it.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            creator_name: it
                                .get("creatorDisplayName")
                                .or_else(|| it.get("creatorName"))
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.installed"))
                                .to_string(),
                            creator_handle: String::new(),
                            creator_avatar_url: String::new(),
                            creator_bio: String::new(),
                            downloads: 0,
                            favorites: 0,
                            rating: 0.0,
                            rating_count: 0,
                            tags: Vec::new(),
                            thumbnail_url: String::new(),
                            archive_url: String::new(),
                            installed: true,
                            preset_count: it
                                .get("presetIds")
                                .and_then(|a| a.as_array())
                                .map(|a| a.len())
                                .unwrap_or(1),
                            moderation_status: String::new(),
                            moderation_note: String::new(),
                            featured: false,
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
            let sid = state.ext.setting_str(app_config::TONE_SHARING_SESSION_ID, "");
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

        if !state.ext.community_tag_filter.trim().is_empty() {
            url.push_str(&format!("&tag={}", url_encode(state.ext.community_tag_filter.trim())));
        }

        self.http_get(&state.ext.community_request, &url, &hdrs, false);

        if section == "items"
            && query.trim().is_empty()
            && state.ext.community_tag_filter.trim().is_empty()
            && state.ext.community_latest_packs.is_empty()
        {
            let packs_url = format!("{TONE_SHARING_API}/packs?page=1&pageSize=12");
            self.http_get("ts-latest-packs", &packs_url, "{}", false);
        }
    }

    pub fn fetch_tone3000_discover(&self, state: &mut ClientState, force: bool) {
        let fresh = !force
            && !state.ext.t3k_discover_tones.is_empty()
            && state
                .ext
                .t3k_discover_fetched_at
                .is_some_and(|t| t.elapsed().as_secs() < 3600);

        if fresh {
            return;
        }

        state.ext.t3k_discover_loading = true;
        state.ext.t3k_discover_error.clear();
        state.ext.t3k_creators_failed = false;
        let trending_url = format!("{TONE3000_API}/tones/trending");
        let creators_url = format!("{TONE3000_API}/users?sort=downloads&page=1&page_size=10");
        self.http_get("t3k-discover:trending", &trending_url, "{}", false);
        self.http_get("t3k-discover:creators", &creators_url, "{}", false);
    }

    pub fn fetch_tone3000(&self, state: &mut ClientState, mode: &str, query: &str, sort: &str, category: &str) {
        self.fetch_tone3000_with_creator(state, mode, query, sort, category, "");
    }

    pub fn fetch_tone3000_with_creator(
        &self,
        state: &mut ClientState,
        mode: &str,
        query: &str,
        sort: &str,
        category: &str,
        creator: &str,
    ) {
        let page = state.ext.t3k_page.max(1);
        let arch = state.ext.t3k_arch.clone();
        let creator_clean = creator.trim().trim_start_matches('@');
        let cache_key = format!("t3k:{mode}:{query}:{sort}:{category}:{arch}:{creator_clean}:{page}");
        state.ext.t3k_request = cache_key.clone();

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
            let token = state.ext.setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "");

            if token.is_empty() || state.ext.t3k_auth_expired {
                state.ext.t3k_loading = false;
                state.ext.t3k_error.clear();
                state.ext.t3k_tones.clear();
                return;
            }

            let url = format!("{TONE3000_OFFICIAL_API}/tones/favorited?page={page}&page_size=25");
            let hdrs = json!({ "Authorization": format!("Bearer {token}") }).to_string();
            self.http_get(&cache_key, &url, &hdrs, false);
            return;
        }

        let api_gear = match category {
            "full-rig" => "amp-cab",
            "cab-ir" => "cab",
            "room-ir" => "space",
            "ir" => "cab",
            c => c,
        };

        let url = if mode == "discover"
            && query.trim().is_empty()
            && arch.is_empty()
            && creator_clean.is_empty()
            && page == 1
        {
            if !api_gear.is_empty() && api_gear != "all" {
                format!("{TONE3000_API}/tones/trending?gear={}", url_encode(api_gear))
            } else {
                format!("{TONE3000_API}/tones/trending")
            }
        } else {
            let api_sort = match sort {
                "popular" => "downloads-all-time",
                "downloads-weekly" | "name-az" => "trending",
                "relevance" => "best-match",
                s => s,
            };

            let mut u = format!("{TONE3000_API}/tones/search?page={page}&page_size=25&sort={api_sort}");

            if !query.trim().is_empty() {
                u.push_str(&format!("&query={}", url_encode(query.trim())));
            }

            if !creator_clean.is_empty() {
                u.push_str(&format!("&creators={}", url_encode(creator_clean)));
            } else if !api_gear.is_empty() && api_gear != "all" {
                u.push_str(&format!("&gear={}", url_encode(api_gear)));
            }

            if !arch.is_empty() {
                u.push_str(&format!("&architecture={}", url_encode(&arch)));
            }

            u
        };
        self.http_get(&cache_key, &url, "{}", false);
    }

    pub fn fetch_tone3000_tone_rows(&self, state: &mut ClientState, tone: &Tone3000Tone) {
        let tid = tone.id.clone();
        state.ext.t3k_creator_more_tones.clear();
        state.ext.t3k_creator_more_for = tid.clone();
        let creator = tone.creator.trim().trim_start_matches('@');

        if !creator.is_empty() && !creator.eq_ignore_ascii_case("Tone3000") {
            let url = format!(
                "{TONE3000_API}/tones/search?page=1&page_size=12&sort=downloads-all-time&creators={}",
                url_encode(creator)
            );
            self.http_get(&format!("t3k-row:creator:{tid}"), &url, "{}", false);
        }

        state.ext.t3k_similar_tones.clear();
        state.ext.t3k_similar_for = tid.clone();
        state.ext.t3k_similar_label.clear();
        state.ext.t3k_similar_query.clear();
        let seed_query = tone
            .makes
            .first()
            .cloned()
            .or_else(|| tone.tags.first().cloned())
            .unwrap_or_default();

        if !seed_query.trim().is_empty() {
            state.ext.t3k_similar_label = seed_query.clone();
            state.ext.t3k_similar_query = seed_query.clone();
            let mut url = format!(
                "{TONE3000_API}/tones/search?page=1&page_size=12&sort=downloads-all-time&query={}",
                url_encode(seed_query.trim())
            );

            if !tone.gear.is_empty() {
                url.push_str(&format!("&gear={}", url_encode(&tone.gear)));
            }

            self.http_get(&format!("t3k-row:similar:{tid}"), &url, "{}", false);
        }
    }

    fn t3k_hybrid_post_target(state: &ClientState, suffix: &str) -> (String, String) {
        let token = state.ext.setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "");

        if !token.is_empty() {
            (
                format!("{TONE3000_OFFICIAL_API}{suffix}"),
                json!({ "Content-Type": "application/json", "Authorization": format!("Bearer {token}") }).to_string(),
            )
        } else {
            (
                format!("{TONE3000_API}{suffix}"),
                json!({ "Content-Type": "application/json" }).to_string(),
            )
        }
    }

    pub fn fetch_tone3000_similar_model(&self, state: &mut ClientState, tone: &Tone3000Tone, model: &Tone3000Model) {
        state.ext.t3k_audio_req_seq = state.ext.t3k_audio_req_seq.wrapping_add(1);
        let seq = state.ext.t3k_audio_req_seq;
        state.ext.t3k_audio_pending_wav.clear();
        state.ext.t3k_audio_loading = true;
        state.ext.t3k_audio_error.clear();
        state.ext.t3k_audio_results.clear();
        state.ext.t3k_audio_seed_model = Some((tone.clone(), model.clone()));
        state.ext.t3k_audio_source_label = format!("{} — {}", tone.title, model.name);
        state.ext.t3k_audio_status = tr("app.searchingTone2vecForSimilarA2").to_string();

        let mut payload = json!({
            "model_id": model.id.parse::<i64>().map(Value::from).unwrap_or_else(|_| Value::String(model.id.clone())),
            "limit": 20,
        });
        let gear = state.ext.t3k_audio_gear.as_str();

        if gear != "all" && !gear.is_empty() {
            let api_g = match gear {
                "full-rig" => "amp-cab",
                "preamp" => "outboard",
                g => g,
            };

            payload["gear"] = json!([api_g]);
        }

        if state.ext.t3k_audio_verified_only {
            payload["verified_only"] = json!(true);
        }

        let body = payload.to_string();
        let (url, hdrs) = Self::t3k_hybrid_post_target(state, "/models/similar");
        self.http_request(
            &format!("t3k-similar-model:{seq}:{}", model.id),
            "POST",
            &url,
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    /// Slices a local WAV file to `[start_sec, end_sec]` (max 15 s) and kicks off Tone3000's
    /// Tone2Vec audio similarity pipeline (`/uploads` -> `PUT` -> `/embeddings` -> `/models/similar`).
    pub fn fetch_tone3000_similar_audio_clip(&self, state: &mut ClientState, path: &str, start_sec: f64, end_sec: f64) {
        let trimmed_path = path.trim();

        let meta = match std::fs::metadata(trimmed_path) {
            Ok(m) => m,
            Err(_) => {
                state.ext.t3k_audio_error = tr("tone3000.audioFileNotFoundEnter").to_string();
                return;
            }
        };

        if meta.len() > 64 * 1024 * 1024 {
            state.ext.t3k_audio_error = tr("tones.audioSnippetIsEmpty").to_string();
            return;
        }

        let raw = match std::fs::read(trimmed_path) {
            Ok(b) => b,
            Err(_) => {
                state.ext.t3k_audio_error = tr("tone3000.audioFileNotFoundEnter").to_string();
                return;
            }
        };

        let wav_bytes = match trim_wav_snippet(&raw, start_sec, end_sec) {
            Ok(b) => b,
            Err(msg) => {
                state.ext.t3k_audio_error = msg;
                return;
            }
        };

        let file_name = std::path::Path::new(trimmed_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("snippet");
        let clean_stem: String = file_name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(64)
            .collect();
        let upload_name = format!("{}.wav", if clean_stem.is_empty() { "snippet" } else { &clean_stem });

        state.ext.t3k_audio_req_seq = state.ext.t3k_audio_req_seq.wrapping_add(1);
        let seq = state.ext.t3k_audio_req_seq;
        state.ext.t3k_audio_loading = true;
        state.ext.t3k_audio_error.clear();
        state.ext.t3k_audio_results.clear();
        state.ext.t3k_audio_seed_model = None;
        state.ext.t3k_audio_source_label = format!("{upload_name} ({start_sec:.1}s–{end_sec:.1}s)");
        state.ext.t3k_audio_status = tr("app.searchingTone2vecForSimilarA2").to_string();
        state.ext.t3k_audio_pending_wav = wav_bytes.clone();

        let body = json!({
            "kind": "audio",
            "filename": upload_name,
            "size_bytes": wav_bytes.len(),
        })
        .to_string();
        let (url, hdrs) = Self::t3k_hybrid_post_target(state, "/uploads");
        self.http_request(
            &format!("t3k-audio-upload:{seq}"),
            "POST",
            &url,
            &hdrs,
            body.as_bytes(),
            false,
        );
    }

    pub fn toggle_tone3000_favorite(&self, state: &mut ClientState, tone_id: &str) {
        let token = state.ext.setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "");

        if token.is_empty() {
            state.set_toast(tr("app.signInWithTone3000In").to_string());
            return;
        }

        if !state.ext.t3k_favorites_pending.insert(tone_id.to_string()) {
            return;
        }

        let currently_fav = state.ext.t3k_favorites_ids.contains(tone_id);
        let (method, op) = if currently_fav {
            ("DELETE", "del")
        } else {
            ("PUT", "put")
        };
        let url = format!("{TONE3000_OFFICIAL_API}/tones/{}/favorite", url_encode(tone_id));
        let hdrs = json!({ "Authorization": format!("Bearer {token}") }).to_string();
        self.http_request(
            &format!("t3k-fav-toggle:{op}:{tone_id}"),
            method,
            &url,
            &hdrs,
            &[],
            false,
        );
    }

    pub fn fetch_tone3000_models(&self, tone_id: &str) {
        let url1 = format!(
            "{TONE3000_API}/models?tone_id={}&page=1&page_size=100",
            url_encode(tone_id)
        );
        let url2 = format!(
            "{TONE3000_API}/models?tone_id={}&page=1&page_size=100&architecture=2",
            url_encode(tone_id)
        );
        self.http_get(&format!("t3k-models:{tone_id}:a1"), &url1, "{}", false);
        self.http_get(&format!("t3k-models:{tone_id}:a2"), &url2, "{}", false);
    }

    pub fn fetch_backing_tracks(&self, state: &mut ClientState, query: &str) {
        let api_key = state.ext.setting_str(app_config::JAM_YOUTUBE_API_KEY, "");

        if api_key.trim().is_empty() {
            state.ext.backing_loading = false;
            state.ext.backing_error = tr("app.setYourYoutubeDataApi").to_string();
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
            tr_args("common.backingTrack2", &[("trimmed", &trimmed)])
        };
        let url = format!(
            "{}?part=snippet&type=video&videoEmbeddable=true&videoSyndicated=true&maxResults=16&q={}&key={}",
            app_config::LINK_YOUTUBE_SEARCH_API,
            url_encode(&normalized),
            url_encode(api_key.trim())
        );
        self.http_get(&format!("backing:search:{trimmed}"), &url, "{}", false);
    }
}

/// Decode named, decimal (`&#NNN;`), and hexadecimal (`&#xHHH;`) HTML entities.
pub fn decode_html_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = raw[i + 1..].find(';') {
                if semi_rel <= 12 {
                    let ent = &raw[i + 1..i + 1 + semi_rel];

                    let decoded = match ent {
                        "amp" => Some("&".to_string()),
                        "quot" => Some("\"".to_string()),
                        "apos" => Some("'".to_string()),
                        "lt" => Some("<".to_string()),
                        "gt" => Some(">".to_string()),
                        "nbsp" => Some(" ".to_string()),
                        _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                            .map(|c| c.to_string()),
                        _ if ent.starts_with('#') => ent[1..]
                            .parse::<u32>()
                            .ok()
                            .and_then(char::from_u32)
                            .map(|c| c.to_string()),
                        _ => None,
                    };

                    if let Some(s) = decoded {
                        out.push_str(&s);
                        i += 2 + semi_rel;
                        continue;
                    }
                }
            }
        }

        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn sync_settings_to_ext(settings: &serde_json::Map<String, Value>, state: &mut ClientState) {
    if let Some(pc) = settings
        .get(app_config::PERFORMANCE_PADS_PAD_COUNT)
        .and_then(|v| v.as_u64())
    {
        if matches!(pc, 4 | 6 | 8) {
            state.ext.setlists.pad_count = pc as usize;
        }
    }

    if let Some(pm) = settings.get(app_config::PERFORMANCE_PADS_MODE).and_then(|v| v.as_str()) {
        state.ext.setlists.effects_mode = pm == "effects" && state.ext.feature_enabled("effectsPerformancePads");
    }

    if let Some(assign) = settings
        .get(app_config::PERFORMANCE_PADS_ASSIGNMENTS)
        .and_then(|v| v.as_object())
    {
        let mut parsed = std::collections::HashMap::new();

        for (pid, arr_v) in assign {
            if let Some(arr) = arr_v.as_array() {
                let mut list: Vec<EffectPadAssignment> = arr
                    .iter()
                    .filter_map(|av| {
                        Some(EffectPadAssignment {
                            pad_index: av.get("padIndex").and_then(|x| x.as_u64())? as usize,
                            node_id: av.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            effect_type: av.get("effectType").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            label: av.get("label").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                        })
                    })
                    .collect();
                list.sort_by_key(|a| a.pad_index);
                parsed.insert(pid.clone(), list);
            }
        }

        state.ext.setlists.effect_assignments = parsed;
    }

    if let Some(b) = settings
        .get(app_config::RIFF_LIBRARY_USE_PRESET_ON_PLAYBACK)
        .and_then(|v| v.as_bool())
    {
        state.ext.riffs.use_preset_on_playback = b;
    }

    if let Some(st) = settings
        .get(app_config::PRACTICE_TOOL_TAB_STAVES)
        .and_then(|v| v.as_str())
    {
        if !st.is_empty() {
            state.ext.practice.tab_staves = st.to_string();
        }
    }

    if let Some(bg) = settings
        .get(app_config::UI_VISUALIZER_BACKGROUND_IMAGE)
        .and_then(|v| v.as_str())
    {
        if bg.is_empty() || is_valid_ui_background_url(bg) {
            state.ext.visualizer_bg_image = bg.to_string();
        }
    } else if settings
        .get(app_config::UI_VISUALIZER_BACKGROUND_IMAGE)
        .is_some_and(|v| v.is_null())
    {
        state.ext.visualizer_bg_image.clear();
    }

    if let Some(tok) = settings
        .get(app_config::TONE3000_OAUTH_ACCESS_TOKEN)
        .and_then(|v| v.as_str())
    {
        if !tok.is_empty() && (state.ext.t3k_oauth.status.is_empty() || state.ext.t3k_oauth.status == "disconnected") {
            state.ext.t3k_oauth.status = "connected".to_string();
        } else if tok.is_empty() && state.ext.t3k_oauth.status == "connected" {
            state.ext.t3k_oauth.status = "disconnected".to_string();
            state.ext.t3k_oauth.username.clear();
        }
    }

    if let Some(u) = settings
        .get(app_config::TONE3000_OAUTH_USERNAME)
        .and_then(|v| v.as_str())
    {
        if !u.is_empty() {
            state.ext.t3k_oauth.username = u.to_string();
        }
    }

    if let Some(arr) = settings
        .get(app_config::SCALE_GUIDE_PROGRESSIONS)
        .and_then(|v| v.as_array())
    {
        state.ext.scale_guide.user_progressions = arr
            .iter()
            .filter_map(|entry| {
                let id = entry.get("id").and_then(|x| x.as_str())?.trim().to_string();

                if id.is_empty() {
                    return None;
                }

                let name = entry
                    .get("name")
                    .and_then(|x| x.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(tr("common.myProgression"))
                    .to_string();
                let chords: Vec<String> = entry
                    .get("chords")
                    .or_else(|| entry.get("bars"))
                    .and_then(|x| x.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|c| c.as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();

                if chords.is_empty() {
                    return None;
                }

                Some((id, name, chords))
            })
            .collect();
    }

    if let Some(fade) = settings
        .get(app_config::UI_VISUALIZER_BACKGROUND_FADE)
        .and_then(|v| v.as_f64())
    {
        // Stored as a whole percent 0-90, as the WebView and Nano Q keep it (visualizerBackground.ts).
        // Older Rune builds stored a fraction; one that is not whole still reads as that.
        let pct = if fade > 0.9 || fade.fract() == 0.0 {
            fade
        } else {
            fade * 100.0
        };
        state.ext.visualizer_bg_fade = (pct.round().clamp(0.0, 90.0)) / 100.0;
    }

    if let Some(sgv) = settings.get(app_config::SCALE_GUIDE_VIEW).and_then(|v| v.as_object()) {
        let sg = &mut state.ext.scale_guide;

        if let Some(m) = sgv.get("mode").and_then(|v| v.as_str()) {
            sg.mode = m.to_string();
        }

        // A pitch class 0-11, as the WebView and the engine use it; older Rune builds stored a name.
        if let Some(pc) = sgv.get("key").and_then(|v| v.as_i64()) {
            sg.set_key_pitch_class(pc as i32);
        } else if let Some(pc) = sgv.get("key").and_then(|v| v.as_str()).and_then(key_label_pitch_class) {
            sg.set_key_pitch_class(pc);
        }

        if let Some(sc) = sgv.get("scaleId").or_else(|| sgv.get("scale")).and_then(|v| v.as_str()) {
            sg.scale = sc.to_string();
        }

        if let Some(ch) = sgv.get("chordId").or_else(|| sgv.get("chord")).and_then(|v| v.as_str()) {
            sg.chord = ch.to_string();
        }

        if let Some(pr) = sgv
            .get("progressionId")
            .or_else(|| sgv.get("progression"))
            .and_then(|v| v.as_str())
        {
            sg.progression = if let Some(id) = pr.strip_prefix("b:") {
                id.to_string()
            } else {
                pr.to_string()
            };
        }

        if let Some(tu) = sgv
            .get("tuningId")
            .or_else(|| sgv.get("tuning"))
            .and_then(|v| v.as_str())
        {
            sg.tuning = tu.to_string();
        }

        if let Some(cp) = sgv.get("capo").and_then(|v| v.as_i64()) {
            sg.capo = cp as i32;
        }

        if let Some(lb) = sgv.get("labels").and_then(|v| v.as_str()) {
            sg.set_labels_setting(lb);
        }

        if let Some(pos) = sgv.get("position").and_then(|v| v.as_i64()) {
            sg.position = pos.clamp(0, 99) as i32;

            if sg.progression_run.is_none() {
                sg.view_position = sg.position;
            }
        }

        if let Some(vol) = sgv.get("playVolume").and_then(|v| v.as_f64()) {
            sg.play_volume = (vol / 100.0).clamp(0.0, 1.0);
        }

        if let Some(lh) = sgv.get("leftHanded").and_then(|v| v.as_bool()) {
            sg.left_handed = lh;
        }

        if let Some(le) = sgv.get("listenEverywhere").and_then(|v| v.as_bool()) {
            sg.listen_all_positions = le;
        }

        if let Some(as_) = sgv.get("arpeggioStyle").and_then(|v| v.as_str()) {
            sg.arpeggio_style = as_.to_string();
        }

        if let Some(astr) = sgv.get("arpeggioStrings").and_then(|v| v.as_i64()) {
            sg.arpeggio_strings = astr as i32;
        }

        if let Some(asl) = sgv.get("arpeggioSlides").and_then(|v| v.as_bool()) {
            sg.arpeggio_slides = asl;
        }
    }
}

fn parse_blend_library(
    arr: &[Value],
    resources: &std::collections::HashMap<String, Vec<crate::model::LibraryResource>>,
) -> Vec<BlendDefinition> {
    let nam_list = resources.get("nam");
    arr.iter()
        .filter_map(|bv| {
            let id = bv.get("id").and_then(|x| x.as_str())?.to_string();
            let mappings = bv
                .get("modelMappings")
                .and_then(|x| x.as_array())
                .map(|ma| {
                    ma.iter()
                        .enumerate()
                        .map(|(index, mv)| {
                            let mut params = std::collections::BTreeMap::new();

                            if let Some(po) = mv.get("parameters").and_then(|x| x.as_object()) {
                                for (k, pv) in po {
                                    if let Some(f) = pv.as_f64() {
                                        params.insert(k.clone(), f);
                                    }
                                }
                            }

                            let rid = mv
                                .get("id")
                                .or_else(|| mv.get("resourceId"))
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string();
                            let name = mv
                                .get("name")
                                .and_then(|x| x.as_str())
                                .filter(|s| !s.is_empty())
                                .map(String::from)
                                .or_else(|| {
                                    nam_list.and_then(|list| list.iter().find(|r| r.id == rid).map(|r| r.name.clone()))
                                })
                                .unwrap_or_else(|| {
                                    if rid.is_empty() {
                                        tr("common.model").to_string()
                                    } else {
                                        rid.clone()
                                    }
                                });
                            let parameter_id = mv.get("parameterId").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let parameter_value = crate::blend_mix::sweep_position(
                                mv.get("parameterValue").and_then(|x| x.as_f64()),
                                &parameter_id,
                                &params,
                                index,
                                ma.len(),
                            );
                            BlendModelMapping {
                                resource_id: rid,
                                name,
                                parameter_id,
                                parameter_value,
                                parameters: params,
                                level_trim_db: mv.get("levelTrimDb").and_then(|x| x.as_f64()).unwrap_or(0.0),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let parameters = bv
                .get("parameters")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default();
            let models = bv
                .get("models")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default();
            Some(BlendDefinition {
                id,
                name: bv
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or(tr("common.blend"))
                    .to_string(),
                category: bv.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                mode: bv
                    .get("blendMode")
                    .or_else(|| bv.get("mode"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("interpolate")
                    .to_string(),
                axis: bv.get("axis").and_then(|x| x.as_str()).unwrap_or("params").to_string(),
                factory: bv.get("factory").and_then(|x| x.as_bool()).unwrap_or(false),
                parameters,
                models,
                tone_group_id: bv.get("toneGroupId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                tone_group_title: bv
                    .get("toneGroupTitle")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                model_mappings: mappings,
            })
        })
        .collect()
}

fn parse_composite_library(arr: &[Value]) -> Vec<CompositeDefinition> {
    arr.iter()
        .filter_map(|cv| {
            let id = cv.get("id").and_then(|x| x.as_str())?.to_string();
            let exposed_params = cv
                .get("exposedParams")
                .and_then(|x| x.as_array())
                .map(|pa| {
                    pa.iter()
                        .map(|pv| CompositeExposedParam {
                            param_id: pv.get("paramId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            display_name: pv
                                .get("displayName")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("app.param"))
                                .to_string(),
                            node_id: pv.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            node_param_key: pv
                                .get("nodeParamKey")
                                .and_then(|x| x.as_str())
                                .unwrap_or("")
                                .to_string(),
                            min_value: pv.get("minValue").and_then(|x| x.as_f64()),
                            max_value: pv.get("maxValue").and_then(|x| x.as_f64()),
                            default_value: pv.get("defaultValue").and_then(|x| x.as_f64()),
                            unit: pv.get("unit").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            curve: pv.get("curve").and_then(|x| x.as_str()).unwrap_or("linear").to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let exposed_resources = cv
                .get("exposedResources")
                .and_then(|x| x.as_array())
                .map(|ra| {
                    ra.iter()
                        .map(|rv| CompositeExposedResource {
                            resource_id: rv.get("resourceId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            display_name: rv
                                .get("displayName")
                                .and_then(|x| x.as_str())
                                .unwrap_or(tr("common.resource"))
                                .to_string(),
                            node_id: rv.get("nodeId").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                            resource_type: rv
                                .get("resourceType")
                                .and_then(|x| x.as_str())
                                .unwrap_or("nam")
                                .to_string(),
                            resource_index: rv.get("resourceIndex").and_then(|x| x.as_i64()).unwrap_or(0) as i32,
                            allow_browse_file: rv.get("allowBrowseFile").and_then(|x| x.as_bool()).unwrap_or(true),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let inner_nodes = cv
                .get("innerGraph")
                .and_then(|g| g.get("nodes"))
                .and_then(|n| n.as_array());
            let node_count = inner_nodes.map(|a| a.len()).unwrap_or(0);
            let child_composite_ids = inner_nodes
                .map(|nodes| {
                    nodes
                        .iter()
                        .filter_map(|n| n.get("type").and_then(|t| t.as_str()))
                        .filter_map(|t| t.strip_prefix("composite:"))
                        .map(|cid| cid.to_string())
                        .collect()
                })
                .unwrap_or_default();
            Some(CompositeDefinition {
                id,
                name: cv
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or(tr("common.composite3"))
                    .to_string(),
                category: cv
                    .get("category")
                    .and_then(|x| x.as_str())
                    .unwrap_or("channel")
                    .to_string(),
                description: cv.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                author: cv.get("author").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                tags: cv
                    .get("tags")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                    .unwrap_or_default(),
                exposed_params,
                exposed_resources,
                node_count,
                child_composite_ids,
            })
        })
        .collect()
}

fn parse_custom_effect_library(arr: &[Value]) -> Vec<CustomEffectEntry> {
    arr.iter()
        .filter_map(|ev| {
            let id = ev.get("id").and_then(|x| x.as_str())?.to_string();
            Some(CustomEffectEntry {
                id,
                name: ev
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or(tr("common.customEffect"))
                    .to_string(),
                category: ev
                    .get("category")
                    .and_then(|x| x.as_str())
                    .unwrap_or("utility")
                    .to_string(),
                description: ev.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                origin: ev.get("origin").and_then(|x| x.as_str()).unwrap_or("local").to_string(),
                wasm_resource_id: ev
                    .get("moduleResourceId")
                    .or_else(|| ev.get("wasmResourceId"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                module_resource_type: ev
                    .get("moduleResourceType")
                    .and_then(|x| x.as_str())
                    .unwrap_or("wasm")
                    .to_string(),
                base_effect_type: ev
                    .get("baseEffectType")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                default_params: ev
                    .get("defaultParams")
                    .and_then(|x| x.as_object())
                    .map(|o| {
                        o.iter()
                            .filter(|(_, v)| v.is_number())
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect()
                    })
                    .unwrap_or_default(),
                tags: ev
                    .get("tags")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
                    .unwrap_or_default(),
                descriptor_summary: ev
                    .get("descriptorSummary")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect()
}

/// Validates `ui-backgrounds/<16-hex>.<png|jpg|gif|webp>` (matches WebView `visualizerBackground.ts`).
pub fn is_valid_ui_background_url(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("ui-backgrounds/") else {
        return false;
    };
    let Some((stem, ext)) = rest.split_once('.') else {
        return false;
    };
    stem.len() == 16
        && stem.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        && matches!(ext, "png" | "jpg" | "gif" | "webp")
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

fn apply_preset_archive_session(v: &Value, state: &mut ClientState) {
    let active = v.get("active").and_then(|x| x.as_bool()).unwrap_or(false);

    if !active {
        state.ext.preset_archive_session = PresetArchiveSessionState::default();
        return;
    }

    state.ext.preset_archive_session = PresetArchiveSessionState {
        active: true,
        archive_name: v
            .get("archiveName")
            .and_then(|x| x.as_str())
            .unwrap_or(tr("app.archiveSession"))
            .to_string(),
        archive_key: v.get("archiveKey").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        preset_count: v.get("presetCount").and_then(|x| x.as_u64()).unwrap_or(0) as usize,
    };
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;

    for &b in data {
        crc ^= b as u32;

        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }

    !crc
}

/// Reads a `.namz` ZIP archive (`blend.json` + `resources/<fileName>`) supporting Stored (0) and Deflate (8).
pub fn read_namz_archive(bytes: &[u8]) -> Option<(Value, std::collections::HashMap<String, Vec<u8>>)> {
    use std::io::Read;

    if bytes.len() < 22 {
        return None;
    }

    // Find End of Central Directory record (PK\x05\x06) scanning backwards from the end.
    let min_eocd = bytes.len().saturating_sub(65_557);
    let mut eocd_pos = None;
    let mut i = bytes.len() - 22;

    loop {
        if &bytes[i..i + 4] == b"PK\x05\x06" {
            eocd_pos = Some(i);
            break;
        }

        if i == min_eocd {
            break;
        }

        i -= 1;
    }

    let eocd = eocd_pos?;
    let cd_entries = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_offset =
        u32::from_le_bytes([bytes[eocd + 16], bytes[eocd + 17], bytes[eocd + 18], bytes[eocd + 19]]) as usize;

    let mut blend_json: Option<Value> = None;
    let mut resources: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
    let mut pos = cd_offset;

    for _ in 0..cd_entries {
        if pos + 46 > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            break;
        }

        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let comp_size =
            u32::from_le_bytes([bytes[pos + 20], bytes[pos + 21], bytes[pos + 22], bytes[pos + 23]]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let lfh_offset =
            u32::from_le_bytes([bytes[pos + 42], bytes[pos + 43], bytes[pos + 44], bytes[pos + 45]]) as usize;

        if pos
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .is_none_or(|end| end > bytes.len())
        {
            break;
        }

        let name = String::from_utf8_lossy(&bytes[pos + 46..pos + 46 + name_len]).into_owned();
        let Some(next_pos) = pos
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .and_then(|v| v.checked_add(extra_len))
            .and_then(|v| v.checked_add(comment_len))
        else {
            break;
        };
        pos = next_pos;

        let Some(lfh_hdr_end) = lfh_offset.checked_add(30) else {
            continue;
        };

        if name.ends_with('/') || lfh_hdr_end > bytes.len() || &bytes[lfh_offset..lfh_offset + 4] != b"PK\x03\x04" {
            continue;
        }

        let lfh_name_len = u16::from_le_bytes([bytes[lfh_offset + 26], bytes[lfh_offset + 27]]) as usize;
        let lfh_extra_len = u16::from_le_bytes([bytes[lfh_offset + 28], bytes[lfh_offset + 29]]) as usize;
        let Some(data_start) = lfh_hdr_end
            .checked_add(lfh_name_len)
            .and_then(|v| v.checked_add(lfh_extra_len))
        else {
            continue;
        };
        let Some(data_end) = data_start.checked_add(comp_size) else {
            continue;
        };

        if data_end > bytes.len() {
            continue;
        }

        const MAX_NAMZ_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
        let raw = &bytes[data_start..data_end];

        let decoded = match method {
            0 => {
                if raw.len() as u64 > MAX_NAMZ_ENTRY_BYTES {
                    continue;
                }

                raw.to_vec()
            }
            8 => {
                let dec = flate2::read::DeflateDecoder::new(raw);
                let mut limited = dec.take(MAX_NAMZ_ENTRY_BYTES + 1);
                let mut out = Vec::new();

                if limited.read_to_end(&mut out).is_err() || (out.len() as u64) > MAX_NAMZ_ENTRY_BYTES {
                    continue;
                }

                out
            }
            _ => continue,
        };

        if name == "blend.json" {
            if let Ok(v) = serde_json::from_slice::<Value>(&decoded) {
                blend_json = Some(v);
            }
        } else {
            let key = name.strip_prefix("resources/").unwrap_or(&name).to_string();
            resources.insert(key, decoded);
        }
    }

    Some((blend_json?, resources))
}

/// Writes a `.namz` ZIP archive from `(entry_name, uncompressed_bytes)` entries (Deflate method 8).
pub fn write_namz_archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    let mut cd = Vec::new();

    for (name, data) in entries {
        let lfh_offset = out.len() as u32;
        let crc = crc32_ieee(data);
        let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        let comp = if enc.write_all(data).is_ok() {
            enc.finish().unwrap_or_else(|_| data.to_vec())
        } else {
            data.to_vec()
        };
        let (method, payload): (u16, &[u8]) = if comp.len() < data.len() { (8, &comp) } else { (0, data) };
        let name_b = name.as_bytes();
        // Local File Header
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_b);
        out.extend_from_slice(payload);

        // Central Directory Header
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&20u16.to_le_bytes()); // version made by
        cd.extend_from_slice(&20u16.to_le_bytes()); // version needed
        cd.extend_from_slice(&0u16.to_le_bytes()); // flags
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
        cd.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // extra
        cd.extend_from_slice(&0u16.to_le_bytes()); // comment
        cd.extend_from_slice(&0u16.to_le_bytes()); // disk
        cd.extend_from_slice(&0u16.to_le_bytes()); // int attrs
        cd.extend_from_slice(&0u32.to_le_bytes()); // ext attrs
        cd.extend_from_slice(&lfh_offset.to_le_bytes());
        cd.extend_from_slice(name_b);
    }

    let cd_offset = out.len() as u32;
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);
    // End of Central Directory
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Parses a RIFF/WAVE file (PCM 8/16/24/32-bit or IEEE float 32-bit), mixes down to mono
/// 16-bit PCM, slices `[start_sec, end_sec]` capped at 15 s (minimum 2 s), and returns a
/// compact 44-byte-header WAV suitable for Tone2Vec audio similarity upload.
fn trim_wav_snippet(raw: &[u8], start_sec: f64, end_sec: f64) -> Result<Vec<u8>, String> {
    if raw.len() < 44 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WAVE" {
        return Err(tr("tone3000.audioClipOnlyWav").to_string());
    }

    let mut pos = 12usize;
    let mut audio_fmt = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= raw.len() {
        let id = &raw[pos..pos + 4];
        let size = u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]) as usize;
        pos += 8;
        let end = pos.saturating_add(size).min(raw.len());

        if id == b"fmt " && end >= pos + 16 {
            audio_fmt = u16::from_le_bytes([raw[pos], raw[pos + 1]]);
            channels = u16::from_le_bytes([raw[pos + 2], raw[pos + 3]]);
            sample_rate = u32::from_le_bytes([raw[pos + 4], raw[pos + 5], raw[pos + 6], raw[pos + 7]]);
            bits_per_sample = u16::from_le_bytes([raw[pos + 14], raw[pos + 15]]);

            if audio_fmt == 0xFFFE && end >= pos + 26 {
                audio_fmt = u16::from_le_bytes([raw[pos + 24], raw[pos + 25]]);
            }
        } else if id == b"data" {
            data_slice = Some(&raw[pos..end]);
        }

        pos = end + (size & 1);
    }

    let Some(data) = data_slice else {
        return Err(tr("tone3000.audioClipWavNoData").to_string());
    };

    if channels == 0 || sample_rate == 0 {
        return Err(tr("tone3000.audioClipWavInvalidHeader").to_string());
    }

    let bytes_per_sample = (bits_per_sample as usize) / 8;

    if bytes_per_sample == 0 || !matches!((audio_fmt, bits_per_sample), (1, 8 | 16 | 24 | 32) | (3, 32)) {
        return Err(tr_args(
            "tone3000.audioClipWavUnsupported",
            &[("format", &audio_fmt), ("bits", &bits_per_sample)],
        ));
    }

    let frame_bytes = bytes_per_sample * (channels as usize);
    let total_frames = data.len() / frame_bytes;

    if total_frames == 0 {
        return Err(tr("tone3000.audioClipWavNoFrames").to_string());
    }

    let start_clamped = if start_sec.is_finite() { start_sec.max(0.0) } else { 0.0 };
    let end_clamped = if end_sec.is_finite() && end_sec > start_clamped {
        end_sec.min(start_clamped + 15.0)
    } else {
        start_clamped + 15.0
    };
    let start_frame = ((start_clamped * sample_rate as f64).round() as usize).min(total_frames);
    let end_frame = ((end_clamped * sample_rate as f64).round() as usize).min(total_frames);
    let slice_frames = end_frame.saturating_sub(start_frame);

    if (slice_frames as f64) < (sample_rate as f64) * 2.0 {
        return Err(tr("tone3000.audioClipMinDuration").to_string());
    }

    let mut mono_pcm = Vec::with_capacity(slice_frames * 2);
    let inv_ch = 1.0f32 / (channels as f32);

    for f in start_frame..end_frame {
        let base = f * frame_bytes;
        let mut acc = 0.0f32;

        for c in 0..(channels as usize) {
            let off = base + c * bytes_per_sample;

            let s = match (audio_fmt, bits_per_sample) {
                (1, 8) => (data[off] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([data[off], data[off + 1]]) as f32 / 32768.0,
                (1, 24) => {
                    let sign = if data[off + 2] & 0x80 != 0 { 0xFF } else { 0x00 };
                    let v = i32::from_le_bytes([data[off], data[off + 1], data[off + 2], sign]);
                    v as f32 / 8_388_608.0
                }
                (1, 32) => {
                    i32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]) as f32
                        / 2_147_483_648.0
                }
                (3, 32) => f32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]),
                _ => 0.0,
            };

            acc += if s.is_finite() { s } else { 0.0 };
        }

        let sample = (acc * inv_ch).clamp(-1.0, 1.0);
        let q = (sample * 32767.0).round() as i16;
        mono_pcm.extend_from_slice(&q.to_le_bytes());
    }

    let data_len = mono_pcm.len() as u32;
    let riff_len = 36u32.saturating_add(data_len);
    let byte_rate = sample_rate.saturating_mul(2);
    let mut out = Vec::with_capacity(44 + mono_pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&mono_pcm);
    Ok(out)
}

#[cfg(test)]
mod phase1_wire_tests {
    use super::*;

    #[test]
    fn ui_background_url_validation_matches_webview() {
        assert!(is_valid_ui_background_url("ui-backgrounds/0123456789abcdef.png"));
        assert!(is_valid_ui_background_url("ui-backgrounds/abcdef0123456789.webp"));
        assert!(!is_valid_ui_background_url("ui-backgrounds/../secret.png"));
        assert!(!is_valid_ui_background_url("ui-backgrounds/short.png"));
        assert!(!is_valid_ui_background_url("ui-backgrounds/0123456789ABCDEF.png"));
        assert!(!is_valid_ui_background_url("images/other.png"));
    }

    #[test]
    fn looper_wire_keys_parse_engine_schema() {
        let mut st = ClientState::default();
        apply_extended_message(
            "looperState",
            &json!({
                "state": "armed",
                "armWaitingSec": 2.5,
                "tempoBpm": 118.0,
                "tempoLocked": true,
                "notice": "retoneFailed",
                "noticeDetail": "no active preset"
            }),
            &mut st,
        );
        assert!((st.ext.looper.armed_waiting_sec - 2.5).abs() < 1e-6);
        assert!((st.ext.looper.tempo_bpm - 118.0).abs() < 1e-6);
        assert_eq!(st.ext.looper.notice_detail, "no active preset");
        assert_eq!(
            st.toast.as_deref().unwrap_or_default(),
            "That preset cannot be rendered offline. — no active preset"
        );
        assert!(st.ext.looper.known && st.ext.looper.adding_riff_progress.is_none());

        apply_extended_message(
            "looperState",
            &json!({
                "state": "playing",
                "settings": { "enabled": true, "bars": 8 },
                "addingRiffs": [{ "takeId": "t1", "progress": 0.45 }]
            }),
            &mut st,
        );
        assert!(st.ext.looper.enabled);
        assert_eq!(st.ext.looper.adding_riff_progress, Some(0.45));
        // The length set for the next loop is not the length of a free one playing.
        assert_eq!((st.ext.looper.bars, st.ext.looper.loop_bars), (8, 0));

        apply_extended_message(
            "looperLayers",
            &json!({
                "layers": [{
                    "id": "L1",
                    "title": "Rhythm",
                    "wetSource": "reamp",
                    "retone": { "progress": 0.65 }
                }]
            }),
            &mut st,
        );
        assert_eq!(st.ext.looper.layers.len(), 1);
        assert!(st.ext.looper.layers[0].is_reamped);
        assert!((st.ext.looper.layers[0].retone_progress.unwrap_or_default() - 0.65).abs() < 1e-6);

        apply_extended_message(
            "looperWaveforms",
            &json!({ "live": { "peaks": [0.1, 0.5, 0.9] } }),
            &mut st,
        );
        assert_eq!(st.ext.looper.live_peaks.len(), 3);
    }

    #[test]
    fn tone3000_oauth_opens_authorize_url_and_hydrates_from_settings() {
        let mut st = ClientState::default();
        apply_extended_message(
            "tone3000OAuthStatus",
            &json!({
                "status": "pending",
                "authorizeUrl": "https://tone3000.com/oauth/authorize?state=abc"
            }),
            &mut st,
        );
        assert_eq!(
            st.ext.pending_open_url.as_deref(),
            Some("https://tone3000.com/oauth/authorize?state=abc")
        );

        let mut st2 = ClientState::default();
        let mut settings = serde_json::Map::new();
        settings.insert("tone3000.oauthAccessToken".into(), json!("tok_123"));
        settings.insert("tone3000.oauthUsername".into(), json!("guitarist"));
        sync_settings_to_ext(&settings, &mut st2);
        assert_eq!(st2.ext.t3k_oauth.status, "connected");
        assert_eq!(st2.ext.t3k_oauth.username, "guitarist");
    }

    #[test]
    fn midi_log_and_capture_use_1_based_channels() {
        let mut st = ClientState::default();
        apply_extended_message(
            "midiLog",
            &json!({ "midiType": "CC", "channel": 0, "data1": 7, "data2": 127 }),
            &mut st,
        );
        assert_eq!(st.ext.automation.midi_log.last().map(|e| e.channel), Some(1));

        apply_extended_message(
            "midiLearnCapture",
            &json!({ "channel": 0, "eventType": "NoteOn", "controller": 60 }),
            &mut st,
        );
        assert!(st.toast.as_ref().is_some_and(|m| m.contains("Ch 1 NoteOn 60")));
    }

    #[test]
    fn scale_guide_user_progressions_round_trip() {
        let mut st = ClientState::default();
        let mut settings = serde_json::Map::new();
        settings.insert(
            "scaleGuide.progressions".into(),
            json!([{ "id": "p1", "name": "Pop", "chords": ["I", "V", "vi", "IV"] }]),
        );
        settings.insert(
            "scaleGuide.view".into(),
            json!({ "progression": "u:p1", "listenEverywhere": true }),
        );
        sync_settings_to_ext(&settings, &mut st);
        assert_eq!(st.ext.scale_guide.progression, "u:p1");
        assert!(st.ext.scale_guide.listen_all_positions);
        let req = ProtocolClient::scale_guide_request(&st.ext.scale_guide);
        assert_eq!(req["progressionName"], json!("Pop"));
        assert_eq!(req["progressionChords"], json!(["I", "V", "vi", "IV"]));
        assert!(req.get("progression").is_none());
    }

    #[test]
    fn namz_archive_round_trips_blend_and_resources() {
        let blend_doc = json!({
            "formatVersion": 1,
            "blend": { "id": "b1", "name": "Dual Recto Sweep", "models": ["m1"] },
            "resources": [{ "id": "m1", "fileName": "amp.nam", "name": "Amp" }]
        });
        let blend_bytes = serde_json::to_vec(&blend_doc).unwrap();
        let model_bytes = b"{\"version\":\"0.5.4\",\"weights\":[1,2,3]}".repeat(8);
        let zip_bytes = write_namz_archive(&[("blend.json", &blend_bytes), ("resources/amp.nam", &model_bytes)]);
        let (parsed_doc, resources) = read_namz_archive(&zip_bytes).expect("valid namz");
        assert_eq!(parsed_doc["blend"]["name"], json!("Dual Recto Sweep"));
        assert_eq!(
            resources.get("amp.nam").map(|v| v.as_slice()),
            Some(model_bytes.as_slice())
        );
    }

    #[test]
    fn preset_level_and_archive_session_messages_update_state() {
        let mut st = ClientState::default();
        apply_extended_message(
            "presetLevelMeasured",
            &json!({
                "requestId": "req-1",
                "presetId": "p1",
                "sceneId": "s1",
                "integratedLufs": -17.8,
                "peakDbfs": -1.2,
                "rmsDbfs": -19.4,
                "durationSeconds": 12.5
            }),
            &mut st,
        );
        assert!(!st.ext.preset_level.loading);
        assert_eq!(st.ext.preset_level.integrated_lufs, Some(-17.8));
        assert_eq!(st.ext.preset_level.peak_dbfs, Some(-1.2));

        apply_extended_message(
            "presetArchiveSessionStarted",
            &json!({ "active": true, "archiveName": "Metal Pack", "presetCount": 14 }),
            &mut st,
        );
        assert!(st.ext.preset_archive_session.active);
        assert_eq!(st.ext.preset_archive_session.archive_name, "Metal Pack");
        assert_eq!(st.ext.preset_archive_session.preset_count, 14);

        apply_extended_message("presetArchiveSessionEnded", &json!({}), &mut st);
        assert!(!st.ext.preset_archive_session.active);
    }

    #[test]
    fn html_entities_decode_named_decimal_and_hex() {
        assert_eq!(
            decode_html_entities("Rock &amp; Roll &#8217;70s &#x27;Blues&#x27; &quot;Jam&quot; &lt;A&gt;"),
            "Rock & Roll ’70s 'Blues' \"Jam\" <A>"
        );
        assert_eq!(decode_html_entities("Untouched &unknown; &"), "Untouched &unknown; &");
    }

    #[test]
    fn trim_wav_snippet_mixes_stereo_and_slices_range() {
        // Build a 4-second stereo 16-bit PCM WAV at 8000 Hz.
        let sr = 8000u32;
        let frames = (sr * 4) as usize;
        let mut pcm = Vec::with_capacity(frames * 4);

        for i in 0..frames {
            let l = ((i % 100) as i16) * 100;
            let r = l;
            pcm.extend_from_slice(&l.to_le_bytes());
            pcm.extend_from_slice(&r.to_le_bytes());
        }

        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36u32 + pcm.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&sr.to_le_bytes());
        wav.extend_from_slice(&(sr * 4).to_le_bytes());
        wav.extend_from_slice(&4u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
        wav.extend_from_slice(&pcm);

        let trimmed = trim_wav_snippet(&wav, 0.5, 3.0).expect("valid 2.5s mono slice");
        assert_eq!(&trimmed[0..4], b"RIFF");
        assert_eq!(&trimmed[8..12], b"WAVE");
        assert_eq!(u16::from_le_bytes([trimmed[22], trimmed[23]]), 1);
        let expected_data_bytes = (2.5 * sr as f64) as usize * 2;
        assert_eq!(trimmed.len(), 44 + expected_data_bytes);

        // Under 2s fails cleanly.
        assert!(trim_wav_snippet(&wav, 0.0, 1.0).is_err());
    }

    #[test]
    fn tone3000_audio_pick_preview_failure_and_401_auth_expiry() {
        let mut st = ClientState::default();

        // 1. Audio file picker reply populates handoff path
        assert!(apply_extended_message(
            "tone3000AudioFilePicked",
            &json!({ "requestId": "t3k-audio", "cancelled": false, "path": "C:/clips/riff.wav" }),
            &mut st,
        ));
        assert_eq!(st.ext.t3k_audio_picked_path.as_deref(), Some("C:/clips/riff.wav"));

        // 2. Preview failure clears both active and loading states
        st.ext.t3k_preview_active = true;
        st.ext.t3k_preview_loading = true;
        st.ext.t3k_preview_node_id = "n1".to_string();
        st.ext.t3k_preview_name = "Amp A".to_string();
        assert!(apply_extended_message(
            "previewResourceFailed",
            &json!({ "nodeId": "n1", "resourceType": "nam", "error": "timeout" }),
            &mut st,
        ));
        assert!(!st.ext.t3k_preview_active);
        assert!(!st.ext.t3k_preview_loading);
        assert!(st.ext.t3k_preview_name.is_empty());

        // 3. Favourites 401 first attempts refresh, second marks auth expired with no error string
        st.ext.t3k_request = "t3k:favorites::popular:all:::1".to_string();
        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({ "requestId": "t3k:favorites::popular:all:::1", "status": 401, "bodyText": "" }),
            &mut st,
        ));
        assert!(st.ext.t3k_fav_needs_refresh);
        assert!(st.ext.t3k_error.is_empty());
        assert!(!st.ext.t3k_auth_expired);

        assert!(apply_extended_message(
            "runeHttpResponse",
            &json!({ "requestId": "t3k:favorites::popular:all:::1", "status": 401, "bodyText": "" }),
            &mut st,
        ));
        assert!(st.ext.t3k_auth_expired);
        assert!(st.ext.t3k_error.is_empty());
    }

    #[test]
    fn scale_guide_view_parses_run_shapes_and_heard_details() {
        let mut st = ClientState::default();
        assert!(apply_extended_message(
            "scaleGuideView",
            &json!({
                "view": {
                    "mode": "scale",
                    "position": 1,
                    "flats": false,
                    "tones": [
                        { "name": "E", "interval": "R", "degree": 1, "pitchClass": 4, "root": true },
                        { "name": "G", "interval": "♭3", "degree": 2, "pitchClass": 7, "root": false }
                    ],
                    "run": {
                        "name": "Position 1",
                        "start": "R",
                        "fretFrom": 0,
                        "fretTo": 3,
                        "notes": [
                            { "string": 0, "fret": 0, "tone": 0, "name": "E", "interval": "R", "root": true, "finger": 0 }
                        ],
                        "steps": [
                            { "note": 0, "stroke": "down" }
                        ]
                    },
                    "shapes": [
                        {
                            "frets": [0, 2, 2, 0, 0, 0],
                            "fingers": [0, 2, 3, 0, 0, 0],
                            "barres": [{ "fret": 2, "fromString": 1, "toString": 2, "finger": 1 }],
                            "position": 1,
                            "caged": "E"
                        }
                    ]
                }
            }),
            &mut st,
        ));
        assert_eq!(st.ext.scale_guide.tones.len(), 2);
        assert_eq!(st.ext.scale_guide.run.as_ref().unwrap().steps.len(), 1);
        assert_eq!(st.ext.scale_guide.shapes.len(), 1);
        assert_eq!(st.ext.scale_guide.shapes[0].barres.len(), 1);

        assert!(apply_extended_message(
            "tunerUpdate",
            &json!({
                "detected": true,
                "noteName": "F#/Gb",
                "octave": 3,
                "frequency": 185.0,
                "centOffset": 0.0,
                "confidence": 0.95,
                "levelDb": -20.0,
                "heard": {
                    "key": { "name": "E minor", "tonic": 4, "minor": true, "scale": "minpent", "scaleName": "E Minor Pentatonic", "alternative": "G major" },
                    "chord": { "name": "Em", "root": 4, "id": "m", "ringing": true },
                    "recent": [{ "name": "Em", "root": 4, "id": "m" }]
                }
            }),
            &mut st,
        ));
        assert_eq!(st.ext.scale_guide.heard_key, "E minor");
        assert_eq!(st.ext.scale_guide.heard_key_tonic, Some(4));
        assert_eq!(st.ext.scale_guide.heard_key_scale, "minpent");
        assert_eq!(st.ext.scale_guide.heard_chord, "Em");
        assert!(st.ext.scale_guide.heard_chord_ringing);
        assert_eq!(st.ext.scale_guide.last_heard_note.as_ref().map(|x| x.0), Some(6));
    }

    #[test]
    fn scale_guide_arpeggio_progression_preserves_anchor_and_tracks_view_position() {
        let mut st = ClientState::default();
        st.ext.scale_guide.mode = "arpeggio".to_string();
        st.ext.scale_guide.progression = "b:I-V-vi-IV".to_string();
        st.ext.scale_guide.progression_step = 1;
        st.ext.scale_guide.progression_anchor_step = 0;
        st.ext.scale_guide.position = 1;

        assert!(apply_extended_message(
            "scaleGuideView",
            &json!({
                "view": {
                    "mode": "arpeggio",
                    "position": 3,
                    "arpeggio": {
                        "runs": [
                            { "name": "Run 1", "start": "R", "fretFrom": 3 },
                            { "name": "Run 2", "start": "3", "fretFrom": 5 },
                            { "name": "Run 3", "start": "5", "fretFrom": 7 }
                        ]
                    },
                    "progression": {
                        "step": 1,
                        "anchorStep": 0,
                        "anchorPosition": 1,
                        "chords": [
                            { "name": "C", "numeral": "I", "rootPitchClass": 0, "position": 1 },
                            { "name": "G", "numeral": "V", "rootPitchClass": 7, "position": 3 }
                        ]
                    }
                }
            }),
            &mut st,
        ));

        let sg = &st.ext.scale_guide;
        assert_eq!(sg.progression_step, 1);
        assert_eq!(sg.progression_anchor_step, 0);
        assert_eq!(sg.position, 1);
        assert_eq!(sg.view_position, 3);

        let req = ProtocolClient::scale_guide_request(sg);
        assert_eq!(req["step"], json!(1));
        assert_eq!(req["anchorStep"], json!(0));
        assert_eq!(req["position"], json!(1));

        st.ext.scale_guide.play_last_chord = Some(1);
        assert!(apply_extended_message(
            "scaleGuidePlayback",
            &json!({
                "delayMs": 0.0,
                "notes": [{ "string": 0, "fret": 3, "startMs": 0.0, "lengthMs": 200.0, "step": 0, "chord": 0 }]
            }),
            &mut st,
        ));
        assert_eq!(st.ext.scale_guide.play_last_chord, None);
    }

    #[test]
    fn practice_tool_tab_loaded_and_webview_events_update_state() {
        let mut st = ClientState::default();
        st.ext.practice.duration_sec = 90.0;

        assert!(apply_extended_message(
            "practiceToolTabLoaded",
            &json!({
                "id": "tab-1",
                "fileName": "solo.gp5",
                "data": "SGVsbG8="
            }),
            &mut st,
        ));
        assert_eq!(st.ext.practice.tab_id, "tab-1");
        assert_eq!(st.ext.practice.tab_file_name, "solo.gp5");
        assert_eq!(st.ext.practice.tab_data_base64, "SGVsbG8=");
        assert_eq!(st.ext.practice.tab_generation, 1);

        assert!(apply_extended_message(
            "runePracticeTabEvent",
            &json!({
                "event": "tracks",
                "tracks": ["Lead Guitar", "Rhythm Guitar"]
            }),
            &mut st,
        ));
        assert_eq!(st.ext.practice.tab_tracks, vec!["Lead Guitar", "Rhythm Guitar"]);

        assert!(apply_extended_message(
            "runePracticeTabEvent",
            &json!({ "event": "seek", "ms": 15250.0 }),
            &mut st,
        ));
        assert_eq!(st.ext.practice.pending_tab_seek_sec, Some(15.25));
        assert!((st.ext.practice.position_sec - 15.25).abs() < 1e-6);

        assert!(apply_extended_message(
            "runePracticeTabEvent",
            &json!({ "event": "unavailable" }),
            &mut st,
        ));
        assert!(st.ext.practice.tab_webview_unavailable);
    }
}

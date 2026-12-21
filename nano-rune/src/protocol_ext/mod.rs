mod archive;
mod cmd_chain;
mod cmd_collections;
mod cmd_remote;
mod cmd_tone_sharing;
mod cmd_tools;
mod http;
mod http_t3k;
mod msg_collections;
mod msg_jam_tools;
mod msg_remote;
mod msg_scale_guide;
mod msg_system;
mod msg_telemetry;
mod msg_tools;
mod parsers;
mod parsers_remote;
mod settings_sync;
#[cfg(test)]
mod tests;

use archive::*;
pub use archive::{read_namz_archive, write_namz_archive};
use http::handle_http_response;
pub use parsers::fx_item_key;
use parsers::*;
use parsers_remote::*;
use settings_sync::*;
pub use settings_sync::{decode_html_entities, is_valid_ui_background_url};

use crate::app_config;
use crate::i18n::{tr, tr_args, tr_text};
use crate::model::*;
use crate::model_ext::*;
use crate::protocol::{JsonExt, ProtocolClient};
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
            .as_chunks::<4>()
            .0
            .iter()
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
                } else if let Some(p) = x.get("path").and_then(|v| v.as_str())
                    && !p.is_empty()
                {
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

            state.ext.folder_roots = parsed_roots;
            state.ext.watch_folders = paths;
        }

        if let Some(sel) = settings
            .get(app_config::DEMO_AUDIO_SELECTED_ID)
            .and_then(|v| v.as_str())
            && !sel.trim().is_empty()
        {
            state.active_demo_clip_id = sel.to_string();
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

    if msg_type == "runeHttpResponse" {
        return handle_http_response(m, state);
    }

    msg_telemetry::apply(msg_type, m, state)
        .or_else(|| msg_tools::apply(msg_type, m, state))
        .or_else(|| msg_jam_tools::apply(msg_type, m, state))
        .or_else(|| msg_scale_guide::apply(msg_type, m, state))
        .or_else(|| msg_collections::apply(msg_type, m, state))
        .or_else(|| msg_remote::apply(msg_type, m, state))
        .or_else(|| msg_system::apply(msg_type, m, state))
        .unwrap_or(false)
}

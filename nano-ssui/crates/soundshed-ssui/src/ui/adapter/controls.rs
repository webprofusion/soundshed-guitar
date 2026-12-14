//! Continuous (f32) and indexed (usize) action dispatchers, plus TextInput, Dropdown, and Segmented adapters.

use super::{ActionArg, UiViewModel};
use crate::app_state::{AppState, DropdownItem};
use crate::custom::widgets::{dropdown, segmented, ssui_text_input};
use crate::model::{DensityMode, value_from_norm};
use crate::theme::Theme;
use rune::El;
use serde_json::json;

pub fn dispatch_action_f32(s: &mut AppState, name: &str, args: &[ActionArg], val: f32) {
    let a0_str = args.first().map(|a| a.as_str()).unwrap_or("");
    let a0_usize = args.first().map(|a| a.as_i64()).unwrap_or(0).max(0) as usize;
    match name {
        "SetInputGainNorm" => {
            let db = ((val as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
            s.client.global_chain.input_gain_db = db;
            s.proto.set_global_chain_param("input.gain", json!(db));
        }
        "SetInputGainDb" => {
            let db = (val as f64).clamp(-12.0, 12.0);
            s.client.global_chain.input_gain_db = db;
            s.proto.set_global_chain_param("input.gain", json!(db));
        }
        "SetGateThresholdNorm" => {
            let db = ((val as f64) * 80.0 - 80.0).clamp(-80.0, 0.0);
            s.client.global_chain.gate_threshold_db = db;
            s.proto.set_global_chain_param("gate.threshold", json!(db));
        }
        "SetGateAttackNorm" => {
            let ms = (0.1 + (val as f64) * 49.9).clamp(0.1, 50.0);
            s.client.global_chain.gate_attack_ms = ms;
            s.proto.set_global_chain_param("gate.attackMs", json!(ms));
        }
        "SetGateHoldNorm" => {
            let ms = ((val as f64) * 500.0).clamp(0.0, 500.0);
            s.client.global_chain.gate_hold_ms = ms;
            s.proto.set_global_chain_param("gate.holdMs", json!(ms));
        }
        "SetGateReleaseNorm" => {
            let ms = (10.0 + (val as f64) * 990.0).clamp(10.0, 1000.0);
            s.client.global_chain.gate_release_ms = ms;
            s.proto.set_global_chain_param("gate.releaseMs", json!(ms));
        }
        "SetGateSwellNorm" => {
            let ms = (10.0 + (val as f64) * 990.0).clamp(10.0, 1000.0);
            s.gate_swell_ms = ms;
            s.proto.set_global_chain_param("gate.swellMs", json!(ms));
        }
        "SetGlobalEqFreq" => {
            if a0_usize < 4 {
                let hz = (20.0_f64.ln() + (val.clamp(0.0, 1.0) as f64) * (20000.0_f64.ln() - 20.0_f64.ln())).exp();
                s.client.global_chain.eq_bands[a0_usize].freq_hz = hz;
                s.proto.set_global_chain_param(&format!("eq.band{a0_usize}.freq"), json!(hz));
            }
        }
        "SetGlobalEqGain" => {
            if a0_usize < 4 {
                let db = ((val.clamp(0.0, 1.0) as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                s.client.global_chain.eq_bands[a0_usize].gain_db = db;
                s.proto.set_global_chain_param(&format!("eq.band{a0_usize}.gain"), json!(db));
            }
        }
        "SetGlobalEqQ" => {
            if a0_usize < 4 {
                let q = (0.3 + (val.clamp(0.0, 1.0) as f64) * 9.7).clamp(0.3, 10.0);
                s.client.global_chain.eq_bands[a0_usize].q = q;
                s.proto.set_global_chain_param(&format!("eq.band{a0_usize}.q"), json!(q));
            }
        }
        "SetMasterGainNorm" => {
            let db = ((val as f64) * 36.0 - 24.0).clamp(-24.0, 12.0);
            s.client.global_chain.output_gain_db = db;
            s.proto.set_global_chain_param("output.gain", json!(db));
        }
        "SetMixerRigLevel" => {
            let mix = (val as f64).clamp(0.0, 1.0);
            s.proto.send("setMixerSlot", json!({ "presetId": a0_str, "mix": mix }));
        }
        "SetMixerRigPan" => {
            let pan = ((val as f64) * 2.0 - 1.0).clamp(-1.0, 1.0);
            s.proto.send("setMixerSlot", json!({ "presetId": a0_str, "pan": pan }));
        }
        "SetEffectMixerLevel" => {
            let nid = s.selected_node_id.clone();
            let lv = (val as f64 * 2.0).clamp(0.0, 2.0);
            s.proto.set_node_param(&mut s.client, &nid, &format!("channel{a0_str}Level"), lv);
        }
        "SetEffectMixerPan" => {
            let nid = s.selected_node_id.clone();
            let pan = ((val as f64) * 2.0 - 1.0).clamp(-1.0, 1.0);
            s.proto.set_node_param(&mut s.client, &nid, &format!("channel{a0_str}Pan"), pan);
        }
        "SetNodeParamNorm" => {
            let nid = s.selected_node_id.clone();
            if let Some(pi) = s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&nid))
                .and_then(|n| s.client.find_effect_type(&n.node_type))
                .and_then(|ei| ei.find_param(a0_str))
                .cloned()
            {
                let v = value_from_norm(&pi, val as f64);
                s.proto.set_node_param(&mut s.client, &nid, &pi.key, v);
                s.request_response_if_needed();
            }
        }
        "SetIrBlendNorm" => {
            let nid = s.selected_node_id.clone();
            s.proto.set_node_param(&mut s.client, &nid, "irBlend", val.clamp(0.0, 1.0) as f64);
            s.request_response_if_needed();
        }
        "SetIrRadialNorm" => {
            let nid = s.selected_node_id.clone();
            s.proto.set_node_param(&mut s.client, &nid, "micRadial", val.clamp(0.0, 1.0) as f64);
        }
        "SetIrProximityNorm" => {
            let nid = s.selected_node_id.clone();
            s.proto.set_node_param(&mut s.client, &nid, "micProximity", val.clamp(0.0, 1.0) as f64);
        }
        "SetNodeGateSwell" => {
            let nid = s.selected_node_id.clone();
            let ms = (10.0 + (val as f64) * 990.0).clamp(10.0, 1000.0);
            s.proto.set_node_param(&mut s.client, &nid, "swellMs", ms);
        }
        "SetLooperLayerVolume" => {
            let lv = (val.clamp(0.0, 1.0) as f64) * 1.5;
            s.proto.send("setLooperLayer", json!({ "layerId": a0_str, "level": lv }));
        }
        "SetScaleVolume" => {
            s.client.ext.scale_guide.play_volume = val as f64;
            s.proto.save_scale_guide_settings(&mut s.client);
        }
        "SetPracticeSpeed" => {
            let spd = (0.5 + (val as f64) * 1.0).clamp(0.5, 1.5);
            s.client.ext.practice.speed = spd;
            s.proto.practice_cmd("setPracticeToolSpeed", json!({ "speed": spd }));
        }
        "SetPracticeStemGain" => {
            let next = ((val as f64) * 2.0).clamp(0.0, 2.0);
            if let Some(st) = s.client.ext.practice.stems.iter_mut().find(|x| x.name.eq_ignore_ascii_case(a0_str)) {
                st.gain = next;
            }
            s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": a0_str, "gain": next }));
        }
        "SetMetroVolume" => {
            let db = -36.0 + (val.clamp(0.0, 1.0) as f64) * 36.0;
            s.client.ext.metronome.volume_db = db;
            s.proto.send_metronome(&s.client.ext.metronome);
        }
        "SetMetroPan" => {
            s.client.ext.metronome.pan = ((val as f64) * 2.0 - 1.0).clamp(-1.0, 1.0);
            s.proto.send("setMetronome", json!({ "pan": s.client.ext.metronome.pan }));
        }
        _ => {}
    }
}

pub fn dispatch_action_usize(s: &mut AppState, name: &str, args: &[ActionArg], idx: usize) {
    let a0_str = args.first().map(|a| a.as_str()).unwrap_or("");
    let a0_usize = args.first().map(|a| a.as_i64()).unwrap_or(0).max(0) as usize;
    match name {
        "SetZoomIndex" => {
            let zooms: [f32; 8] = [0.75, 0.90, 1.0, 1.10, 1.25, 1.50, 1.75, 2.0];
            if let Some(&z) = zooms.get(idx) {
                s.proto.set_ui_zoom(&mut s.client, z);
            }
        }
        "SetDensityIndex" => {
            let modes = [(DensityMode::Auto, "auto"), (DensityMode::Full, "full"), (DensityMode::Compact, "compact")];
            if let Some(&(m, key)) = modes.get(idx) {
                s.client.density = m;
                s.proto.set_app_setting(&mut s.client, "ui.density", json!(key));
            }
        }
        "SetAppUiIndex" => {
            if idx == 0 {
                s.theme_flyout_open = false;
            }
            s.proto.set_app_setting(&mut s.client, "ui.nativeEditor", json!(idx == 1));
        }
        "SetLocaleIndex" => {
            let locales = ["en", "es"];
            if let Some(&loc) = locales.get(idx) {
                s.proto.set_app_setting(&mut s.client, "ui.locale", json!(loc));
            }
        }
        "SetDemoSrIndex" => {
            let rates: [u32; 7] = [0, 44100, 48000, 88200, 96000, 176400, 192000];
            if let Some(&sr) = rates.get(idx) {
                s.client.demo_render_sample_rate = sr as _;
                s.proto.set_app_setting(&mut s.client, "demoAudio.renderSampleRate", json!(sr));
            }
        }
        "SetGlobalEqShape" => {
            if a0_usize == 0 {
                s.client.global_chain.eq_low_shape = idx as i32;
                s.proto.set_global_chain_param("eq.lowShape", json!(idx));
            } else if a0_usize == 3 {
                s.client.global_chain.eq_high_shape = idx as i32;
                s.proto.set_global_chain_param("eq.highShape", json!(idx));
            }
        }
        "SetGateModeIndex" => {
            s.gate_mode_idx = idx.min(2);
            s.proto.set_global_chain_param("gate.mode", json!(s.gate_mode_idx));
        }
        "SetSaveFolderIndex" => {
            if idx == 0 {
                s.save_preset_folder_id.clear();
            } else if let Some(f) = s.client.ext.preset_folders.get(idx - 1) {
                s.save_preset_folder_id = f.id.clone();
            }
        }
        "SetPresetSortIndex" => s.preset_chooser_sort = idx,
        "SetLocalPresetSortIndex" => s.tones_local_sort_rating = idx == 1,
        "SetEffectChannelMode" => {
            let modes = ["follow", "mono", "monoL", "monoR"];
            if let Some(&m) = modes.get(idx) {
                let nid = s.selected_node_id.clone();
                s.proto.send("setNodeChannelMode", json!({ "nodeId": nid, "channelMode": m }));
            }
        }
        "SetNodeParamEnum" => {
            let nid = s.selected_node_id.clone();
            s.proto.set_node_param(&mut s.client, &nid, a0_str, idx as f64);
        }
        "SetIrAlignMode" => {
            let nid = s.selected_node_id.clone();
            s.proto.set_node_param(&mut s.client, &nid, "irAlignMode", idx as f64);
        }
        "SetNodeGateMode" => {
            let nid = s.selected_node_id.clone();
            s.proto.set_node_param(&mut s.client, &nid, "mode", idx as f64);
        }
        "SetMetroTimeSigIndex" => {
            let sigs: [(i32, i32, &str); 22] = [
                (2, 4, ""), (3, 4, ""), (4, 4, ""), (5, 4, "3+2"), (5, 4, "2+3"),
                (6, 4, "3+3"), (7, 4, "4+3"), (3, 8, ""), (5, 8, "3+2"), (5, 8, "2+3"),
                (6, 8, "3+3"), (7, 8, "2+2+3"), (7, 8, "3+2+2"), (7, 8, "2+3+2"),
                (9, 8, "3+3+3"), (9, 8, "2+2+2+3"), (10, 8, "3+3+2+2"),
                (11, 8, "3+3+3+2"), (12, 8, "3+3+3+3"), (2, 2, ""), (3, 2, ""), (4, 2, ""),
            ];
            if let Some(&(num, den, grp)) = sigs.get(idx) {
                s.client.ext.metronome.time_sig_num = num;
                s.client.ext.metronome.time_sig_den = den;
                s.client.ext.metronome.grouping = grp.to_string();
                let mut pat = vec!["L".to_string(); num as usize];
                if !pat.is_empty() {
                    pat[0] = "H".to_string();
                }
                s.client.ext.metronome.beat_pattern = pat;
                s.proto.send_metronome(&s.client.ext.metronome);
            }
        }
        "SetMetroSoundIndex" => {
            if let Some((k, _)) = s.client.ext.metronome.click_types.get(idx) {
                s.client.ext.metronome.click_type = k.clone();
                s.proto.send_metronome(&s.client.ext.metronome);
            }
        }
        "SetMetroSubdivIndex" => {
            let subs = ["1/4", "1/8", "1/8T", "1/16", "1/16T", "Swing"];
            if let Some(&sub) = subs.get(idx) {
                s.client.ext.metronome.subdivision = sub.to_string();
                s.proto.send_metronome(&s.client.ext.metronome);
            }
        }
        "SetMidiPcChannel" => {
            let ch = (idx as i64) - 1; // 0=Off(-1), 1=Omni(0), 2..=17 -> Ch 1..=16
            s.proto.set_app_setting(&mut s.client, "midi.programChangeChannel", json!(ch));
        }
        "SetLooperStartMode" => {
            let m = if idx == 1 { "armed" } else { "press" };
            s.client.ext.looper.start_mode = m.to_string();
            s.proto.set_looper(json!({ "startMode": m }));
        }
        "SetLooperLengthMode" => {
            let m = if idx == 1 { "bars" } else { "free" };
            s.client.ext.looper.length_mode = m.to_string();
            s.proto.set_looper(json!({ "lengthMode": m }));
        }
        "SetLooperAfterMode" => {
            let m = if idx == 1 { "overdub" } else { "play" };
            s.client.ext.looper.after_record = m.to_string();
            s.proto.set_looper(json!({ "afterRecord": m }));
        }
        "SetCommunityTagIndex" => {
            let tags = ["", "clean", "crunch", "metal", "ambient", "lead", "blues", "bass"];
            if let Some(&tg) = tags.get(idx) {
                s.tones_community_tag = tg.to_string();
                s.proto.send("getCommunityFeed", json!({ "section": s.tones_community_section, "tag": tg }));
            }
        }
        "SetCommunitySortIndex" => {
            let sorts = ["popular", "recent", "featured"];
            if let Some(&so) = sorts.get(idx) {
                s.tones_community_sort = so.to_string();
                s.proto.send("getCommunityFeed", json!({ "section": s.tones_community_section, "sort": so }));
            }
        }
        "SetT3kGearIndex" => {
            let gears = ["", "amp", "pedal", "ir", "full-rig"];
            if let Some(&g) = gears.get(idx) {
                s.tones_t3k_category = g.to_string();
            }
        }
        "SetT3kSortIndex" => {
            let sorts = ["popular", "trending", "newest", "best"];
            if let Some(&so) = sorts.get(idx) {
                s.tones_t3k_sort = so.to_string();
            }
        }
        "SetLibKindIndex" => {
            let kinds = ["all", "nam", "ir", "aidax"];
            if let Some(&k) = kinds.get(idx) {
                s.tones_lib_kind = k.to_string();
            }
        }
        "SetLibArchIndex" => {
            let arches = ["any", "A2", "A1"];
            if let Some(&a) = arches.get(idx) {
                s.tones_lib_arch = a.to_string();
            }
        }
        "SetLibSortIndex" => {
            let sorts = ["name", "modified", "size"];
            if let Some(&so) = sorts.get(idx) {
                s.tones_lib_sort = so.to_string();
            }
        }
        "SetPadCountIndex" => {
            let counts = [4usize, 6, 8];
            if let Some(&cnt) = counts.get(idx) {
                s.client.ext.setlists.pad_count = cnt;
                s.proto.set_app_setting(&mut s.client, "performancePads.padCount", json!(cnt));
            }
        }
        "SetScaleKeyIndex" => {
            let keys = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
            if let Some(&k) = keys.get(idx) {
                s.client.ext.scale_guide.key = k.to_string();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }
        }
        "SetScaleTypeIndex" => {
            if let Some((id, _)) = s.client.ext.scale_guide.scales.get(idx) {
                s.client.ext.scale_guide.scale = id.clone();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }
        }
        "SetScaleProgIndex" => {
            if let Some((id, _)) = s.client.ext.scale_guide.progressions.get(idx) {
                s.client.ext.scale_guide.progression = id.clone();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }
        }
        "SetScaleChordIndex" => {
            if let Some((id, _)) = s.client.ext.scale_guide.chords.get(idx) {
                s.client.ext.scale_guide.chord = id.clone();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }
        }
        "SetScaleTuningIndex" => {
            if let Some((id, _)) = s.client.ext.scale_guide.tunings.get(idx) {
                s.client.ext.scale_guide.tuning = id.clone();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }
        }
        "SetScaleArpStyleIndex" => {
            let styles = ["sweep", "two", "box"];
            if let Some(&st) = styles.get(idx) {
                s.client.ext.scale_guide.arpeggio_style = st.to_string();
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }
        }
        "SetScaleDotsIndex" => {
            let modes = ["notes", "intervals", "degrees"];
            if let Some(&m) = modes.get(idx) {
                s.client.ext.scale_guide.dots_mode = m.to_string();
                s.proto.save_scale_guide_settings(&mut s.client);
            }
        }
        "SelectPracticeProject" => {
            s.proto.practice_cmd("loadPracticeToolProject", json!({ "index": idx }));
        }
        "SetAudioDriverIndex" => {
            if let Some(drv) = s.client.ext.audio_device.device_types.get(idx).cloned() {
                s.proto.send("audioDevice", json!({ "action": "setDeviceType", "deviceType": drv }));
            }
        }
        "SetAudioOutputIndex" => {
            if let Some(dev) = s.client.ext.audio_device.output_devices.get(idx).cloned() {
                s.proto.send("audioDevice", json!({ "action": "setOutputDevice", "device": dev }));
            }
        }
        "SetAudioInputIndex" => {
            if let Some(dev) = s.client.ext.audio_device.input_devices.get(idx).cloned() {
                s.proto.send("audioDevice", json!({ "action": "setInputDevice", "device": dev }));
            }
        }
        "SetAudioSampleRateIndex" => {
            if let Some(&sr) = s.client.ext.audio_device.sample_rates.get(idx) {
                s.proto.send("audioDevice", json!({ "action": "setSampleRate", "sampleRate": sr }));
            }
        }
        "SetAudioBufferSizeIndex" => {
            if let Some(&bs) = s.client.ext.audio_device.buffer_sizes.get(idx) {
                s.proto.send("audioDevice", json!({ "action": "setBufferSize", "bufferSize": bs }));
            }
        }
        "SetNamOversamplingIndex" => {
            let opts = ["off", "auto", "2x", "4x"];
            if let Some(&v) = opts.get(idx) {
                s.proto.set_app_setting(&mut s.client, "audio.nam.oversampling", json!(v));
            }
        }
        "SetNamQualityIndex" => {
            let opts = ["eco", "standard", "full"];
            if let Some(&v) = opts.get(idx) {
                s.proto.set_app_setting(&mut s.client, "audio.nam.slimmableSize", json!(v));
            }
        }
        _ => {}
    }
}

pub fn make_text_input(
    s: &AppState,
    theme: &Theme,
    key: &str,
    field: &str,
    placeholder: &str,
    label: &str,
    w: Option<f32>,
    h: f32,
) -> El {
    match field {
        "command_palette" => ssui_text_input(key, theme, &s.command_palette_query, placeholder, label, w, h, |s| &mut s.command_palette_query),
        "preset_search" => ssui_text_input(key, theme, &s.preset_search, placeholder, label, w, h, |s| &mut s.preset_search),
        "preset_new_folder" => ssui_text_input(key, theme, &s.preset_new_folder_name, placeholder, label, w, h, |s| &mut s.preset_new_folder_name),
        "picker_search" => ssui_text_input(key, theme, &s.picker_search, placeholder, label, w, h, |s| &mut s.picker_search),
        "resource_search" => ssui_text_input(key, theme, &s.resource_search, placeholder, label, w, h, |s| &mut s.resource_search),
        "save_preset_name" => ssui_text_input(key, theme, &s.save_preset_name, placeholder, label, w, h, |s| &mut s.save_preset_name),
        "save_preset_category" => ssui_text_input(key, theme, &s.save_preset_category, placeholder, label, w, h, |s| &mut s.save_preset_category),
        "save_preset_desc" => ssui_text_input(key, theme, &s.save_preset_desc, placeholder, label, w, h, |s| &mut s.save_preset_desc),
        "save_preset_tags" => ssui_text_input(key, theme, &s.save_preset_tags, placeholder, label, w, h, |s| &mut s.save_preset_tags),
        "effect_rename" => ssui_text_input(key, theme, &s.effect_rename_edit, placeholder, label, w, h, |s| &mut s.effect_rename_edit),
        "effect_preset_name" => ssui_text_input(key, theme, &s.effect_preset_save_name, placeholder, label, w, h, |s| &mut s.effect_preset_save_name),
        "metronome_bpm" => ssui_text_input(key, theme, &s.metronome_bpm_edit, placeholder, label, w, h, |s| &mut s.metronome_bpm_edit),
        "looper_title" => ssui_text_input(key, theme, &s.looper_title_edit, placeholder, label, w, h, |s| &mut s.looper_title_edit),
        "tones_community_search" => ssui_text_input(key, theme, &s.tones_community_search, placeholder, label, w, h, |s| &mut s.tones_community_search),
        "tones_local_search" => ssui_text_input(key, theme, &s.tones_local_search, placeholder, label, w, h, |s| &mut s.tones_local_search),
        "tones_local_new_folder" => ssui_text_input(key, theme, &s.tones_local_new_folder, placeholder, label, w, h, |s| &mut s.tones_local_new_folder),
        "tones_lib_search" => ssui_text_input(key, theme, &s.tones_lib_search, placeholder, label, w, h, |s| &mut s.tones_lib_search),
        "tones_lib_bulk_tag" => ssui_text_input(key, theme, &s.tones_lib_bulk_tag, placeholder, label, w, h, |s| &mut s.tones_lib_bulk_tag),
        "tones_t3k_search" => ssui_text_input(key, theme, &s.tones_t3k_search, placeholder, label, w, h, |s| &mut s.tones_t3k_search),
        "ts_auth_email" => ssui_text_input(key, theme, &s.ts_auth_email, placeholder, label, w, h, |s| &mut s.ts_auth_email),
        "ts_auth_code" => ssui_text_input(key, theme, &s.ts_auth_code, placeholder, label, w, h, |s| &mut s.ts_auth_code),
        "ts_publish_title" => ssui_text_input(key, theme, &s.ts_publish_title, placeholder, label, w, h, |s| &mut s.ts_publish_title),
        "ts_publish_desc" => ssui_text_input(key, theme, &s.ts_publish_desc, placeholder, label, w, h, |s| &mut s.ts_publish_desc),
        "ts_publish_tags" => ssui_text_input(key, theme, &s.ts_publish_tags, placeholder, label, w, h, |s| &mut s.ts_publish_tags),
        "jam_search" => ssui_text_input(key, theme, &s.jam_backing_search, placeholder, label, w, h, |s| &mut s.jam_backing_search),
        "jam_riff_search" => ssui_text_input(key, theme, &s.jam_riff_search, placeholder, label, w, h, |s| &mut s.jam_riff_search),
        "jam_riff_save_title" => ssui_text_input(key, theme, &s.jam_riff_save_title, placeholder, label, w, h, |s| &mut s.jam_riff_save_title),
        "jam_riff_edit_song" => ssui_text_input(key, theme, &s.jam_riff_edit_song, placeholder, label, w, h, |s| &mut s.jam_riff_edit_song),
        "jam_riff_edit_tags" => ssui_text_input(key, theme, &s.jam_riff_edit_categories, placeholder, label, w, h, |s| &mut s.jam_riff_edit_categories),
        "practice_loop_name" => ssui_text_input(key, theme, &s.practice_loop_name, placeholder, label, w, h, |s| &mut s.practice_loop_name),
        "practice_link_title" => ssui_text_input(key, theme, &s.jam_practice_link_title, placeholder, label, w, h, |s| &mut s.jam_practice_link_title),
        "practice_link_url" => ssui_text_input(key, theme, &s.jam_practice_link_url, placeholder, label, w, h, |s| &mut s.jam_practice_link_url),
        "setlist_bank_name" => ssui_text_input(key, theme, &s.setlist_bank_name_edit, placeholder, label, w, h, |s| &mut s.setlist_bank_name_edit),
        "input_levelling_name" => ssui_text_input(key, theme, &s.input_levelling_name, placeholder, label, w, h, |s| &mut s.input_levelling_name),
        "t3k_api_key" => ssui_text_input(key, theme, &s.t3k_api_key_edit, placeholder, label, w, h, |s| &mut s.t3k_api_key_edit),
        "blend_name" => ssui_text_input(key, theme, &s.blend_editor_name, placeholder, label, w, h, |s| &mut s.blend_editor_name),
        "composite_name" => ssui_text_input(key, theme, &s.composite_editor_name, placeholder, label, w, h, |s| &mut s.composite_editor_name),
        "composite_desc" => ssui_text_input(key, theme, &s.composite_editor_desc, placeholder, label, w, h, |s| &mut s.composite_editor_desc),
        "layout_name" => ssui_text_input(key, theme, &s.layout_designer_name, placeholder, label, w, h, |s| &mut s.layout_designer_name),
        "layout_bg_hex" => ssui_text_input(key, theme, &s.layout_designer_bg_hex, placeholder, label, w, h, |s| &mut s.layout_designer_bg_hex),
        "wasm_name" => ssui_text_input(key, theme, &s.wasm_designer_name, placeholder, label, w, h, |s| &mut s.wasm_designer_name),
        _ => ssui_text_input(key, theme, &s.preset_search, placeholder, label, w, h, |s| &mut s.preset_search),
    }
}

pub fn make_dropdown<F>(
    s: &AppState,
    _vm: &UiViewModel,
    theme: &Theme,
    key: &str,
    current_label: &str,
    options_id: &str,
    w: Option<f32>,
    h: f32,
    on_pick: F,
) -> El
where
    F: Fn(&mut AppState, usize) + 'static,
{
    let from_slice = |list: &[&str]| -> Vec<DropdownItem> {
        list.iter().map(|l| DropdownItem::new(*l, *l == current_label)).collect()
    };
    let items: Vec<DropdownItem> = if let Some(pkey) = options_id.strip_prefix("param:") {
        s.client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&s.selected_node_id))
            .and_then(|n| s.client.find_effect_type(&n.node_type))
            .and_then(|ei| ei.find_param(pkey))
            .map(|pi| {
                pi.labels
                    .iter()
                    .map(|l| DropdownItem::new(l.as_str(), l == current_label))
                    .collect()
            })
            .unwrap_or_else(|| vec![DropdownItem::new(current_label, true)])
    } else {
        match options_id {
            "zoom_levels" => from_slice(&["75%", "90%", "100%", "110%", "125%", "150%", "175%", "200%"]),
            "demo_sample_rates" => from_slice(&["Auto", "44.1 kHz", "48 kHz", "88.2 kHz", "96 kHz", "176.4 kHz", "192 kHz"]),
            "eq_band_shapes" => from_slice(&["Shelf", "Bell"]),
            "preset_folders" => {
                let mut v = vec![DropdownItem::new("Root", current_label == "Root")];
                for f in &s.client.ext.preset_folders {
                    v.push(DropdownItem::new(f.name.as_str(), f.name == current_label));
                }
                v
            }
            "preset_sorts" => from_slice(&["Name A–Z", "Top Rated", "Recent"]),
            "effect_channel_modes" => from_slice(&["Follow", "Mono", "Mono L", "Mono R"]),
            "metro_time_sigs" => from_slice(&[
                "2/4", "3/4", "4/4", "5/4 (3+2)", "5/4 (2+3)", "6/4", "7/4",
                "3/8", "5/8 (3+2)", "5/8 (2+3)", "6/8", "7/8 (2+2+3)", "7/8 (3+2+2)", "7/8 (2+3+2)",
                "9/8 (3+3+3)", "9/8 (2+2+2+3)", "10/8", "11/8", "12/8", "2/2", "3/2", "4/2",
            ]),
            "metro_sounds" => s
                .client
                .ext
                .metronome
                .click_types
                .iter()
                .map(|(_, l)| DropdownItem::new(l.as_str(), l == current_label))
                .collect(),
            "metro_subdivs" => from_slice(&["1/4", "1/8", "1/8T", "1/16", "1/16T", "Swing"]),
            "midi_pc_channels" => {
                let mut v = vec![
                    DropdownItem::new("Off", current_label == "Off"),
                    DropdownItem::new("Omni", current_label == "Omni"),
                ];
                for c in 1..=16 {
                    let lbl = format!("Ch {c}");
                    v.push(DropdownItem::new(lbl.as_str(), lbl == current_label));
                }
                v
            }
            "looper_start_modes" => from_slice(&["Press", "Armed"]),
            "looper_length_modes" => from_slice(&["Free", "Bars"]),
            "looper_after_modes" => from_slice(&["Play", "Overdub"]),
            "community_tags" => from_slice(&["All tags", "clean", "crunch", "metal", "ambient", "lead", "blues", "bass"]),
            "community_sorts" => from_slice(&["Most Popular", "Newest", "Featured"]),
            "t3k_gears" => from_slice(&["All Gear", "Amps", "Pedals", "IRs", "Full Rigs"]),
            "t3k_sorts" => from_slice(&["Most Popular", "Trending", "Newest", "Best Match"]),
            "lib_kinds" => from_slice(&["All kinds", "NAM", "IRs", "AIDA-X"]),
            "lib_arches" => from_slice(&["Any Arch", "A2", "A1"]),
            "lib_sorts" => from_slice(&["Name", "Modified", "Size"]),
            "pad_counts" => from_slice(&["4 Pads", "6 Pads", "8 Pads"]),
            "sg_keys" => from_slice(&["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]),
            "sg_scales" => s
                .client
                .ext
                .scale_guide
                .scales
                .iter()
                .map(|(_, l)| DropdownItem::new(l.as_str(), l == current_label))
                .collect(),
            "sg_progressions" => s
                .client
                .ext
                .scale_guide
                .progressions
                .iter()
                .map(|(_, l)| DropdownItem::new(l.as_str(), l == current_label))
                .collect(),
            "sg_chords" => s
                .client
                .ext
                .scale_guide
                .chords
                .iter()
                .map(|(_, l)| DropdownItem::new(l.as_str(), l == current_label))
                .collect(),
            "sg_tunings" => s
                .client
                .ext
                .scale_guide
                .tunings
                .iter()
                .map(|(_, l)| DropdownItem::new(l.as_str(), current_label.starts_with(l.as_str())))
                .collect(),
            "practice_projects" => vec![DropdownItem::new(current_label, true)],
            "audio_drivers" => s
                .client
                .ext
                .audio_device
                .device_types
                .iter()
                .map(|d| DropdownItem::new(d.as_str(), d == current_label))
                .collect(),
            "audio_outputs" => s
                .client
                .ext
                .audio_device
                .output_devices
                .iter()
                .map(|d| DropdownItem::new(d.as_str(), d == current_label))
                .collect(),
            "audio_inputs" => s
                .client
                .ext
                .audio_device
                .input_devices
                .iter()
                .map(|d| DropdownItem::new(d.as_str(), d == current_label))
                .collect(),
            "audio_sample_rates" => s
                .client
                .ext
                .audio_device
                .sample_rates
                .iter()
                .map(|sr| {
                    let lbl = format!("{sr:.0} Hz");
                    DropdownItem::new(lbl.as_str(), lbl == current_label)
                })
                .collect(),
            "audio_buffer_sizes" => s
                .client
                .ext
                .audio_device
                .buffer_sizes
                .iter()
                .map(|bs| {
                    let lbl = format!("{bs} samples");
                    DropdownItem::new(lbl.as_str(), lbl == current_label)
                })
                .collect(),
            "nam_oversampling" => from_slice(&["off", "auto", "2x", "4x"]),
            "nam_qualities" => from_slice(&["eco", "standard", "full"]),
            _ => vec![DropdownItem::new(current_label, true)],
        }
    };
    dropdown(key, s, theme, current_label, w, h, items, on_pick)
}

pub fn make_segmented<F>(
    _vm: &UiViewModel,
    theme: &Theme,
    key: &str,
    options_id: &str,
    active: Option<usize>,
    h: f32,
    on_select: F,
) -> El
where
    F: Fn(&mut AppState, usize) + 'static,
{
    let labels: Vec<String> = match options_id {
        "density_modes" => vec!["Auto".into(), "Full".into(), "Compact".into()],
        "app_ui_modes" => vec!["Standard".into(), "Native (Nano)".into()],
        "locales" => vec!["English".into(), "Español".into()],
        "gate_modes" => vec!["Hard".into(), "Soft".into(), "Swell".into()],
        "ir_align_modes" => vec!["X-Corr".into(), "Peak".into()],
        "sg_arp_styles" => vec!["Sweep".into(), "Two".into(), "Box".into()],
        "sg_dots_modes" => vec!["Notes".into(), "Intervals".into(), "Degrees".into()],
        _ => vec![],
    };
    segmented(key, theme, &labels, active, h, on_select)
}
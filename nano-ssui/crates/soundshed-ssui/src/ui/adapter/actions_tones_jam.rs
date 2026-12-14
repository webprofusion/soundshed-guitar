//! Action handlers for Global Tools (Tuner, Metronome, MIDI, Looper), Tones, Jam, Setlist Pads, and Settings.

use crate::app_state::{AppState, PendingPresetAction};
use rune::TextEdit;
use serde_json::json;

pub(super) fn try_dispatch(
    s: &mut AppState,
    name: &str,
    a0_str: &str,
    a0_i64: i64,
    _a1_str: &str,
) -> bool {
    match name {
        // ── Tools (Tuner, MIDI, Looper, Riff Capture) ──
        "OpenTuner" => {
            let open = !s.tuner_modal_open;
            s.close_all_popovers();
            s.tuner_modal_open = open;
            s.proto.tuner_action(if open { "start" } else { "stop" }, json!({}));
        }
        "CloseTuner" => {
            s.tuner_modal_open = false;
            s.client.ext.tuner.intonation.reset_readings();
            s.client.ext.tuner_cent_history.clear();
            s.proto.tuner_action("stop", json!({}));
        }
        "ToggleTunerIntonation" => {
            s.client.ext.tuner.intonation_mode = !s.client.ext.tuner.intonation_mode;
            s.client.ext.tuner.intonation.reference_hz = s.client.ext.tuner.reference_hz;
        }
        "ToggleTunerMute" => {
            let next_live = !s.client.ext.tuner.live_mode;
            s.client.ext.tuner.live_mode = next_live;
            s.proto.tuner_action("setLiveMode", json!({ "liveMode": next_live }));
        }
        "ToggleTunerHz" => s.client.ext.tuner.show_hz = !s.client.ext.tuner.show_hz,
        "StepTunerRefHz" => {
            let next = (s.client.ext.tuner.reference_hz + a0_i64 as f64).clamp(420.0, 460.0);
            s.client.ext.tuner.reference_hz = next;
            s.proto.tuner_action("setReferenceFrequency", json!({ "referenceFrequency": next }));
        }
        "OpenMidi" => {
            let open = !s.midi_modal_open;
            s.close_all_popovers();
            s.midi_modal_open = open;
            if open {
                s.proto.send("getAutomation", json!({}));
            }
        }
        "CloseMidi" => s.midi_modal_open = false,
        "SetMidiTab" => s.midi_modal_tab = a0_i64 as usize,
        "ToggleMidiBankSelect" => {
            let cur = s.client.ext.setting_bool("midi.bankSelectEnabled", true);
            s.proto.set_app_setting(&mut s.client, "midi.bankSelectEnabled", json!(!cur));
        }
        "StartMidiLearn" => {
            s.client.ext.automation.midi_learn_slot_id = a0_str.to_string();
            s.proto.send("startMidiLearn", json!({ "slotId": a0_str }));
        }
        "StartKeyLearn" => {
            s.client.ext.automation.key_learn_slot_id = a0_str.to_string();
            s.proto.send("armKeyLearn", json!({ "slotId": a0_str }));
        }
        "ClearMidiMapping" => {
            s.proto.send("clearMidiMapping", json!({ "slotId": a0_str }));
        }
        "ClearKeyMapping" => {
            s.proto.send("clearKeyMapping", json!({ "slotId": a0_str }));
        }
        "ClearMidiLog" => {
            s.client.ext.automation.midi_log.clear();
        }
        "StartMidiLearnContext" => {
            if let Some((sid, _, _, _)) = s.midi_learn_menu.take() {
                s.client.ext.automation.midi_learn_slot_id = sid.clone();
                s.proto.send("startMidiLearn", json!({ "slotId": sid }));
            }
        }
        "StartKeyLearnContext" => {
            if let Some((sid, _, _, _)) = s.midi_learn_menu.take() {
                s.client.ext.automation.key_learn_slot_id = sid.clone();
                s.proto.send("armKeyLearn", json!({ "slotId": sid }));
            }
        }
        "ClearMidiLearnContext" => {
            if let Some((sid, _, _, _)) = s.midi_learn_menu.take() {
                s.proto.send("clearMidiMapping", json!({ "slotId": sid }));
            }
        }
        "ToggleLooper" => {
            s.looper_strip_open = !s.looper_strip_open;
            if s.looper_strip_open {
                s.proto.set_looper(json!({ "enabled": true }));
                s.proto.send("getLooperState", json!({}));
            }
        }
        "ToggleLooperLayers" => s.looper_layers_open = !s.looper_layers_open,
        "ToggleLooperOptions" => s.looper_options_open = !s.looper_options_open,
        "ToggleLooperProjects" => s.looper_projects_open = !s.looper_projects_open,
        "ToggleLooperClickRec" => {
            let next = !s.client.ext.looper.click_while_recording;
            s.client.ext.looper.click_while_recording = next;
            s.proto.set_looper(json!({ "clickWhileRecording": next }));
        }
        "SaveLooperProject" => {
            let title = s.looper_title_edit.text.trim().to_string();
            s.proto.send("saveLooperProject", json!({ "title": title }));
        }
        "LoadLooperProject" => {
            s.proto.send("loadLooperProject", json!({ "projectId": a0_str }));
        }
        "DeleteLooperProject" => {
            s.proto.send("deleteLooperProject", json!({ "projectId": a0_str }));
        }
        "LooperCmd" => {
            s.proto.send("looperAction", json!({ "action": a0_str }));
        }
        "ToggleLooperLayerMute" => {
            s.proto.send("setLooperLayer", json!({ "layerId": a0_str, "toggleMute": true }));
        }
        "ToggleLooperLayerReverse" => {
            s.proto.send("setLooperLayer", json!({ "layerId": a0_str, "toggleReverse": true }));
        }
        "ToggleLooperLayerReamp" => {
            s.proto.send("setLooperLayer", json!({ "layerId": a0_str, "toggleReamp": true }));
        }
        "DeleteLooperLayer" => {
            s.proto.send("deleteLooperLayer", json!({ "layerId": a0_str }));
        }
        "OpenRiffCapture" => {
            let open = !s.jam_riff_capture_open;
            s.close_all_popovers();
            s.jam_riff_capture_open = open;
        }
        "CloseRiffCapture" => s.jam_riff_capture_open = false,
        "StartRiffCapture" => {
            s.proto.send("startRiffCapture", json!({}));
        }
        "StopRiffCapture" => {
            let title = s.jam_riff_save_title.text.trim().to_string();
            s.proto.send("stopRiffCapture", json!({ "title": title }));
            s.jam_riff_capture_open = false;
        }
        "SetRiffFilter" => s.jam_riff_filter = a0_i64 as usize,
        "PlayStopRiff" => {
            s.proto.send("toggleRiffPlayback", json!({ "riffId": a0_str }));
        }
        "OpenRiffEdit" => {
            if let Some(r) = s.client.ext.riffs.riffs.iter().find(|x| x.id == a0_str) {
                s.jam_riff_edit_id = Some(r.id.clone());
                s.jam_riff_save_title = TextEdit::new(&r.title);
                s.jam_riff_edit_song = TextEdit::new(&r.song_title);
                s.jam_riff_edit_categories = TextEdit::new(&r.tags.join(", "));
            }
        }
        "CloseRiffEdit" => s.jam_riff_edit_id = None,
        "SaveRiffEdit" => {
            if let Some(rid) = s.jam_riff_edit_id.take() {
                let tags: Vec<String> = s
                    .jam_riff_edit_categories
                    .text
                    .split(',')
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect();
                s.proto.send(
                    "updateRiff",
                    json!({
                        "riffId": rid,
                        "title": s.jam_riff_save_title.text.trim(),
                        "songName": s.jam_riff_edit_song.text.trim(),
                        "tags": tags
                    }),
                );
            }
        }
        "ExportRiffWav" => {
            s.proto.send("exportRiffWav", json!({ "riffId": a0_str }));
        }
        "DeleteRiff" => {
            s.proto.send("deleteRiff", json!({ "riffId": a0_str }));
        }

        // ── Tones Panel ──
        "SetTonesTab" => {
            s.tones_tab = a0_i64 as usize;
            if s.tones_tab == 0 && !s.community_autoloaded {
                s.community_autoloaded = true;
                s.proto.send("getCommunityFeed", json!({ "section": s.tones_community_section }));
            }
        }
        "SetCommunitySection" => {
            s.tones_community_section = a0_i64 as usize;
            s.proto.send("getCommunityFeed", json!({ "section": s.tones_community_section }));
        }
        "RefreshCommunityFeed" => {
            s.proto.send("getCommunityFeed", json!({ "section": s.tones_community_section, "refresh": true }));
        }
        "PreviewCommunityTone" => {
            s.proto.send("previewCommunityTone", json!({ "id": a0_str }));
        }
        "InstallCommunityTone" => {
            s.proto.send("installCommunityTone", json!({ "id": a0_str }));
        }
        "SetT3kMode" => s.tones_t3k_mode = a0_i64 as usize,
        "StartT3kAudioSearch" => {
            s.proto.send("tone3000AudioSearch", json!({}));
        }
        "PreviewT3kTone" => {
            s.proto.send("previewTone3000", json!({ "toneId": a0_str }));
        }
        "ImportT3kTone" => {
            s.proto.send("importTone3000", json!({ "toneId": a0_str }));
        }
        "ToggleLibFavs" => {
            s.tones_lib_source = if s.tones_lib_source == "favorites" { "all".into() } else { "favorites".into() };
        }
        "ToggleLibSelect" => {
            let k = format!("lib:{a0_str}");
            if !s.tones_lib_selected.remove(&k) {
                s.tones_lib_selected.insert(k);
            }
        }
        "ApplyLibBulkTag" => {
            let tag = s.tones_lib_bulk_tag.text.trim().to_string();
            if !tag.is_empty() && !s.tones_lib_selected.is_empty() {
                let ids: Vec<String> = s.tones_lib_selected.iter().filter_map(|k| k.strip_prefix("lib:").map(String::from)).collect();
                s.proto.send("bulkTagResources", json!({ "ids": ids, "tag": tag }));
                s.tones_lib_bulk_tag = TextEdit::new("");
            }
        }
        "DeleteLibSelected" => {
            let ids: Vec<String> = s.tones_lib_selected.iter().filter_map(|k| k.strip_prefix("lib:").map(String::from)).collect();
            if !ids.is_empty() {
                s.proto.send("deleteResources", json!({ "ids": ids }));
                s.tones_lib_selected.clear();
            }
        }
        "ClearLibSelection" => s.tones_lib_selected.clear(),
        "AuditionLibraryResource" => {
            let nid = s.selected_node_id.clone();
            s.proto.send("auditionLibraryResource", json!({ "resourceId": a0_str, "nodeId": nid }));
        }
        "ToggleLibFavorite" => {
            s.proto.send("toggleResourceFavorite", json!({ "resourceId": a0_str }));
        }
        "DeleteLibResource" => {
            s.proto.send("deleteResource", json!({ "resourceId": a0_str }));
        }
        "ImportResource" => {
            s.proto.send("importResource", json!({ "resourceType": a0_str }));
        }
        "OpenTsAuthModal" => {
            s.close_all_popovers();
            s.ts_auth_modal_open = true;
        }
        "CloseTsAuthModal" => s.ts_auth_modal_open = false,
        "RequestTsAuthCode" => {
            let email = s.ts_auth_email.text.trim().to_string();
            if !email.is_empty() {
                s.proto.send("toneSharingRequestCode", json!({ "email": email }));
            }
        }
        "VerifyTsAuthCode" => {
            let email = s.ts_auth_email.text.trim().to_string();
            let code = s.ts_auth_code.text.trim().to_string();
            if !email.is_empty() && !code.is_empty() {
                s.proto.send("toneSharingVerifyCode", json!({ "email": email, "code": code }));
                s.ts_auth_modal_open = false;
            }
        }
        "OpenTsPublishModal" => {
            s.close_all_popovers();
            if let Some(p) = &s.client.active_preset {
                s.ts_publish_title = TextEdit::new(&p.name);
                s.ts_publish_desc = TextEdit::new(&p.description);
                s.ts_publish_tags = TextEdit::new(&p.tags.join(", "));
            }
            s.ts_publish_modal_open = true;
        }
        "CloseTsPublishModal" => s.ts_publish_modal_open = false,
        "SubmitTsPublish" => {
            let title = s.ts_publish_title.text.trim().to_string();
            if !title.is_empty() {
                s.proto.send(
                    "toneSharingPublish",
                    json!({
                        "title": title,
                        "description": s.ts_publish_desc.text.trim(),
                        "tags": s.ts_publish_tags.text.trim()
                    }),
                );
                s.ts_publish_modal_open = false;
            }
        }

        // ── Jam Panel ──
        "SetJamSection" => {
            s.jam_section = a0_i64 as usize;
            if s.jam_section == 2 {
                s.proto.scale_guide_view(&s.client.ext.scale_guide);
            }
        }
        "SearchBackingTracks" => {
            let q = s.jam_backing_search.text.trim();
            let q = if q.is_empty() { "backing track" } else { q };
            s.proto.send("searchBackingTracks", json!({ "query": q }));
        }
        "ToggleBackingTrackFav" => {
            s.proto.send("toggleBackingTrackFavorite", json!({ "videoId": a0_str }));
        }
        "OpenBackingTrack" => {
            s.proto.open_url(&format!("https://www.youtube.com/watch?v={a0_str}"));
        }
        "StepScaleCapo" => {
            let next = (s.client.ext.scale_guide.capo + a0_i64 as i32).clamp(0, 12);
            s.client.ext.scale_guide.capo = next;
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        }
        "ToggleScaleLeftHanded" => {
            s.client.ext.scale_guide.left_handed = !s.client.ext.scale_guide.left_handed;
            s.proto.save_scale_guide_settings(&mut s.client);
        }
        "ToggleScaleWholeNeck" => {
            s.sg_listen_whole_neck = !s.sg_listen_whole_neck;
        }
        "LoadPracticeAudio" => {
            s.proto.practice_cmd("loadPracticeToolFile", json!({}));
        }
        "SavePracticeProject" => {
            s.proto.practice_cmd("savePracticeToolProject", json!({}));
        }
        "OpenPracticeEqModal" => {
            s.close_all_popovers();
            s.practice_eq_modal_open = true;
        }
        "PracticeSetLoopPoint" => {
            let pos = s.client.ext.practice.position_sec;
            if a0_str == "start" {
                s.client.ext.practice.loop_start_sec = pos;
            } else {
                s.client.ext.practice.loop_end_sec = pos;
            }
            s.proto.practice_cmd(
                "setPracticeToolLoop",
                json!({ "startSec": s.client.ext.practice.loop_start_sec, "endSec": s.client.ext.practice.loop_end_sec, "enabled": true }),
            );
        }
        "SavePracticeLoop" => {
            let name = s.practice_loop_name.text.trim().to_string();
            let name = if name.is_empty() { "Loop".into() } else { name };
            let pt = &mut s.client.ext.practice;
            let id = crate::model_ext::new_practice_loop_id(&pt.saved_loops);
            let settings = crate::model_ext::PracticeLoopSettings::of(pt);
            pt.saved_loops.push(crate::model_ext::PracticeLoopItem {
                id,
                name,
                start_sec: pt.loop_start_sec,
                end_sec: pt.loop_end_sec,
                settings: Some(settings),
            });
            s.practice_loop_name = TextEdit::new("");
        }
        "SelectPracticeLoop" => {
            if let Ok(idx) = a0_str.parse::<usize>() {
                if let Some(lp) = s.client.ext.practice.saved_loops.get(idx).cloned() {
                    s.client.ext.practice.active_loop_idx = Some(idx);
                    s.client.ext.practice.loop_start_sec = lp.start_sec;
                    s.client.ext.practice.loop_end_sec = lp.end_sec;
                    s.client.ext.practice.looping = true;
                    s.proto.practice_cmd(
                        "setPracticeToolLoop",
                        json!({ "startSec": lp.start_sec, "endSec": lp.end_sec, "enabled": true }),
                    );
                }
            }
        }
        "DeletePracticeLoop" => {
            if let Ok(idx) = a0_str.parse::<usize>() {
                if idx < s.client.ext.practice.saved_loops.len() {
                    s.client.ext.practice.saved_loops.remove(idx);
                }
            }
        }
        "AddPracticeLink" => {
            let url = s.jam_practice_link_url.text.trim().to_string();
            if !url.is_empty() {
                let title = s.jam_practice_link_title.text.trim().to_string();
                s.client.ext.practice.links.push((title, url));
                s.jam_practice_link_title = TextEdit::new("");
                s.jam_practice_link_url = TextEdit::new("");
            }
        }
        "SetScaleMode" => {
            s.client.ext.scale_guide.mode = a0_str.to_string();
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        }
        "SetScaleDotsMode" => {
            s.client.ext.scale_guide.dots_mode = a0_str.to_string();
            s.proto.save_scale_guide_settings(&mut s.client);
        }
        "ToggleScalePlay" => {
            if s.client.ext.scale_guide.playing {
                s.client.ext.scale_guide.clear_playback();
                s.proto.send("stopScaleGuidePlayback", json!({}));
            } else {
                s.client.ext.scale_guide.play_requested_at = Some(std::time::Instant::now());
                s.proto.scale_guide_play(&s.client.ext.scale_guide);
            }
        }
        "ToggleScaleListen" => {
            s.client.ext.scale_guide.listen_enabled = !s.client.ext.scale_guide.listen_enabled;
        }
        "StepScalePosition" => {
            let max_p = (s.client.ext.scale_guide.position_titles.len() as i32).max(5);
            let next = (s.client.ext.scale_guide.position + a0_i64 as i32).rem_euclid(max_p + 1);
            s.client.ext.scale_guide.position = next;
            s.proto.scale_guide_view(&s.client.ext.scale_guide);
        }
        "ToggleScaleSetup" => s.sg_setup_open = !s.sg_setup_open,
        "CloseScaleSetup" => s.sg_setup_open = false,
        "SetPracticeTab" => s.jam_practice_tab = a0_i64 as usize,
        "PracticeCmd" => s.proto.practice_cmd(a0_str, json!({})),
        "PracticeTogglePlay" => {
            let cmd = if s.client.ext.practice.transport == "playing" { "pausePracticeTool" } else { "playPracticeTool" };
            s.proto.practice_cmd(cmd, json!({}));
        }
        "PracticeStepPitch" => {
            let next = (s.client.ext.practice.pitch_st + a0_i64 as i32).clamp(-12, 12);
            s.client.ext.practice.pitch_st = next;
            s.proto.practice_cmd("setPracticeToolPitch", json!({ "semitones": next }));
        }
        "PracticeToggleSmartMetro" => {
            let en = !s.client.ext.practice.smart_metro.enabled;
            s.proto.practice_cmd("setPracticeToolSmartMetronome", json!({ "enabled": en }));
        }
        "PracticeToggleStemMute" => {
            let muted = s.client.ext.practice.stems.iter().find(|x| x.name.eq_ignore_ascii_case(a0_str)).map(|x| x.muted).unwrap_or(false);
            s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": a0_str, "muted": !muted }));
        }
        "PracticeToggleStemSolo" => {
            let solo = s.client.ext.practice.stems.iter().find(|x| x.name.eq_ignore_ascii_case(a0_str)).map(|x| x.solo).unwrap_or(false);
            s.proto.practice_cmd("setPracticeToolStem", json!({ "stem": a0_str, "solo": !solo }));
        }
        "ClosePracticeEqModal" => s.practice_eq_modal_open = false,

        // ── Setlist / Performance Pads ──
        "SetPadCount" => {
            let cnt = a0_i64.clamp(4, 8) as usize;
            s.client.ext.setlists.pad_count = cnt;
            s.proto.set_app_setting(&mut s.client, "performancePads.padCount", json!(cnt));
        }
        "SetSetlistEffectsMode" => {
            let fx = a0_str == "effects";
            s.client.ext.setlists.effects_mode = fx;
            s.proto.set_app_setting(&mut s.client, "performancePads.mode", json!(a0_str));
        }
        "SelectSetlistBank" => {
            s.client.ext.setlists.active_setlist_id = a0_str.to_string();
        }
        "AddSetlistBank" => {
            let used: std::collections::HashSet<i32> = s.client.ext.setlists.banks.iter().map(|b| b.bank_number).collect();
            let n = (1..).find(|k| !used.contains(k)).unwrap_or(1);
            s.proto.send("createSetlist", json!({ "name": format!("Bank {n}"), "bank": n }));
        }
        "StartRenameSetlistBank" => {
            let cur_name = s
                .client
                .ext
                .setlists
                .banks
                .iter()
                .find(|b| b.id == s.client.ext.setlists.active_setlist_id)
                .map(|b| b.name.clone())
                .unwrap_or_default();
            s.setlist_bank_name_edit = TextEdit::new(&cur_name);
            s.setlist_editing_bank = true;
        }
        "CommitRenameSetlistBank" => {
            let name = s.setlist_bank_name_edit.text.trim().to_string();
            if !name.is_empty() {
                let bid = s.client.ext.setlists.active_setlist_id.clone();
                s.proto.send("renameSetlist", json!({ "setlistId": bid, "name": name }));
            }
            s.setlist_editing_bank = false;
        }
        "DeleteActiveSetlistBank" => {
            let bid = s.client.ext.setlists.active_setlist_id.clone();
            if !bid.is_empty() {
                s.proto.send("deleteSetlist", json!({ "setlistId": bid }));
            }
        }
        "ClearSetlistPad" => {
            let idx = a0_i64 as usize;
            let bid = s.client.ext.setlists.active_setlist_id.clone();
            if !bid.is_empty() {
                s.proto.send("assignSetlistSlot", json!({ "setlistId": bid, "slotIndex": idx, "presetId": "" }));
            }
        }
        "PressSetlistPad" => {
            let idx = a0_i64 as usize;
            if s.client.ext.setlists.effects_mode && s.client.ext.feature_enabled("effectsPerformancePads") {
                if let Some((nid, en)) = s.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .nodes
                        .iter()
                        .filter(|n| n.id != crate::model::INPUT_NODE_ID && n.id != crate::model::OUTPUT_NODE_ID)
                        .nth(idx)
                        .map(|n| (n.id.clone(), n.enabled))
                }) {
                    s.proto.set_node_bypassed(&mut s.client, &nid, en);
                }
            } else {
                let bank = s.client.ext.setlists.banks.iter().find(|b| b.id == s.client.ext.setlists.active_setlist_id).or_else(|| s.client.ext.setlists.banks.first());
                if let Some(pid) = bank.and_then(|b| b.slots.get(idx)).filter(|p| !p.is_empty()).cloned() {
                    s.request_preset_action(PendingPresetAction::LoadPreset(pid));
                } else if let Some(bid) = bank.map(|b| b.id.clone()) {
                    let active_pid = s.client.active_preset_id.clone();
                    if !active_pid.is_empty() {
                        s.proto.send("assignSetlistSlot", json!({ "setlistId": bid, "slotIndex": idx, "presetId": active_pid }));
                    }
                }
            }
        }

        // ── Settings ──
        "SetSettingsTab" => s.settings_tab = a0_i64 as usize,
        "SetSettingsDspSubTab" => s.settings_perf_subtab = a0_i64 as usize,
        "OpenProfileFolder" => {
            s.proto.send("openDataDirectory", json!({}));
        }
        "RunAudioAlertAction" => {
            let ad = &s.client.ext.audio_device;
            if let Some((_, Some((_, action)))) = crate::model_ext::audio_device_alert(ad, "") {
                s.proto.send("audioDevice", json!({ "action": action }));
            }
        }
        "ToggleAudioMuteInput" => {
            let next = !s.client.ext.audio_device.input_muted;
            s.client.ext.audio_device.input_muted = next;
            s.proto.send("audioDevice", json!({ "action": "setInputMuted", "muted": next }));
        }
        "OpenAudioControlPanel" => {
            s.proto.send("audioDevice", json!({ "action": "openControlPanel" }));
        }
        "ToggleMidiDevice" => {
            let cur = s.client.ext.audio_device.midi_inputs.iter().find(|m| m.identifier == a0_str).is_some_and(|m| m.enabled);
            s.proto.send("audioDevice", json!({ "action": "setMidiInputEnabled", "id": a0_str, "enabled": !cur }));
        }
        "RunResourceCleanup" => {
            s.proto.send("cleanupUnusedResources", json!({}));
        }
        "SaveT3kApiKey" => {
            let key = s.t3k_api_key_edit.text.trim().to_string();
            s.proto.set_app_setting(&mut s.client, "tone3000.apiKey", json!(key));
        }
        "ClearT3kApiKey" => {
            s.t3k_api_key_edit = TextEdit::new("");
            s.proto.set_app_setting(&mut s.client, "tone3000.apiKey", json!(""));
        }
        "ToggleAppSetting" => {
            let cur = s.client.ext.setting_bool(a0_str, false);
            s.proto.set_app_setting(&mut s.client, a0_str, json!(!cur));
        }
        "ToggleFeatureFlag" => {
            let cur = s.client.ext.feature_enabled(a0_str);
            s.proto.set_app_setting(&mut s.client, &format!("features.{a0_str}"), json!(!cur));
        }
        "ToggleSignalTest" => {
            s.proto.send("runSignalPathTest", json!({}));
        }
        "CheckUpdatesNow" => {
            s.proto.send("checkForUpdates", json!({ "manual": true }));
        }

        _ => return false,
    }
    true
}
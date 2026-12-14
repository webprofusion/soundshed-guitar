//! Action handlers for Shell navigation, Control Bar, Presets, Global EQ, Footer, Theme, Demo Audio, and Designers.

use super::{ActionArg, dispatch_action};
use crate::app_state::{AppState, PendingPresetAction, PresetFilter};
use crate::model::{DensityMode, Page};
use rune::TextEdit;
use serde_json::json;

pub fn open_save_modal(s: &mut AppState, save_as: bool) {
    s.close_all_popovers();
    s.save_preset_as_mode = save_as;
    if let Some(p) = &s.client.active_preset {
        let base_name = if save_as { format!("{} Copy", p.name) } else { p.name.clone() };
        s.save_preset_name = TextEdit::new(&base_name);
        s.save_preset_category = TextEdit::new(&p.category);
        s.save_preset_desc = TextEdit::new(&p.description);
        s.save_preset_tags = TextEdit::new(&p.tags.join(", "));
    }
    s.save_preset_modal_open = true;
}


pub(super) fn try_dispatch(
    s: &mut AppState,
    name: &str,
    a0_str: &str,
    a0_i64: i64,
    a1_str: &str,
) -> bool {
    match name {
        // ── Navigation & Shell ──
        "NoOp" => {}
        "CloseOverlays" => s.close_all_popovers(),
        "Navigate" => {
            s.close_all_popovers();
            s.page = match a0_str {
                "effect" => Page::Effect,
                "tones" => Page::Tones,
                "jam" => Page::Jam,
                "setlist" => Page::Setlist,
                "settings" => Page::Settings,
                _ => Page::Chain,
            };
        }
        "ToggleSettings" => {
            s.close_all_popovers();
            if s.page == Page::Settings {
                s.page = s.page_before_settings;
            } else {
                s.page_before_settings = s.page;
                s.page = Page::Settings;
            }
        }
        "ToggleSetlistPage" => {
            s.close_all_popovers();
            s.page = if s.page == Page::Setlist { Page::Chain } else { Page::Setlist };
        }
        "OpenCommandPalette" => {
            s.close_all_popovers();
            s.command_palette_open = true;
            s.command_palette_query = TextEdit::new("");
        }
        "CloseCommandPalette" => s.command_palette_open = false,
        "RunCommand" => {
            s.command_palette_open = false;
            if a1_str.is_empty() {
                dispatch_action(s, a0_str, &[]);
            } else {
                dispatch_action(s, a0_str, &[ActionArg::Str(a1_str.to_string())]);
            }
        }
        "OpenUpdateModal" => {
            s.close_all_popovers();
            s.update_modal_open = true;
        }
        "CloseUpdateModal" => s.update_modal_open = false,
        "OpenUpdateUrl" => {
            let url = if s.client.ext.app_info.update_url.is_empty() {
                "https://guitar.soundshed.com"
            } else {
                s.client.ext.app_info.update_url.as_str()
            };
            s.proto.open_url(url);
            s.update_modal_open = false;
        }
        "OpenExternalUrl" => {
            if !a0_str.is_empty() {
                s.proto.open_url(a0_str);
            }
        }
        "AuditionStep" => {
            let _ = a0_i64;
            s.proto.send("stepResourceAudition", json!({ "delta": a0_i64 }));
        }
        "AuditionKeep" => {
            s.audition = None;
        }
        "AuditionCancel" => {
            if let Some(a) = s.audition.take() {
                s.proto.set_node_resource(&mut s.client, &a.node_id, &a.resource_type, &a.original_id, 0);
            }
        }
        "DismissToast" => {
            s.client.toast = None;
            s.client.toast_at = None;
        }
        "CancelLearn" => {
            s.proto.send("cancelMidiLearn", json!({}));
            s.proto.send("armKeyLearn", json!({ "slotId": "" }));
            s.client.ext.automation.midi_learn_slot_id.clear();
            s.client.ext.automation.key_learn_slot_id.clear();
        }
        "DismissConfirm" => s.confirm_modal = None,
        "AcceptConfirm" => {
            if let Some(cm) = s.confirm_modal.take() {
                s.execute_confirm_action(cm.action);
            }
        }

        // ── Control Bar & Presets ──
        "ToggleControlsCollapsed" => s.controls_collapsed = !s.controls_collapsed,
        "ToggleControlsSheet" => {
            let open = !s.controls_sheet_open;
            s.close_all_popovers();
            s.controls_sheet_open = open;
        }
        "StepPreset" => s.request_preset_action(PendingPresetAction::StepPreset(a0_i64 as i32)),
        "NewPreset" => s.request_preset_action(PendingPresetAction::NewPreset(a0_str.to_string())),
        "RandomPreset" => s.request_preset_action(PendingPresetAction::RandomPreset),
        "TrailBack" => {
            if s.client.preset_trail_pos > 0 {
                let idx = s.client.preset_trail_pos - 1;
                s.request_preset_action(PendingPresetAction::TrailNav(idx));
            }
        }
        "TrailForward" => {
            if s.client.preset_trail_pos + 1 < s.client.preset_trail.len() {
                let idx = s.client.preset_trail_pos + 1;
                s.request_preset_action(PendingPresetAction::TrailNav(idx));
            }
        }
        "SavePreset" => {
            let is_factory = s
                .client
                .find_preset_summary(&s.client.active_preset_id)
                .is_some_and(|p| p.source == "factory");
            if is_factory {
                open_save_modal(s, true);
            } else {
                s.proto.save_preset(&s.client);
            }
        }
        "OpenSaveAsModal" => open_save_modal(s, true),
        "OpenEditPresetModal" => open_save_modal(s, false),
        "CloseSavePresetModal" => s.save_preset_modal_open = false,
        "SetSaveModalTab" => s.save_preset_tab = a0_i64 as usize,
        "DuplicateActivePreset" => {
            open_save_modal(s, true);
        }
        "RequestDeleteActivePreset" => {
            let pid = s.client.active_preset_id.clone();
            if !pid.is_empty() {
                s.proto.send("deletePreset", json!({ "presetId": pid }));
                s.preset_extra_menu_open = false;
            }
        }
        "DownloadMissingResources" => {
            s.proto.send("downloadMissingResources", json!({}));
        }
        "SetPresetChooserTab" => s.preset_chooser_tab = a0_i64 as usize,
        "CreatePresetFolder" => {
            let name = s.preset_new_folder_name.text.trim().to_string();
            if !name.is_empty() {
                s.proto.send("createPresetFolder", json!({ "name": name }));
                s.preset_new_folder_name = TextEdit::new("");
            }
        }
        "CreateLocalPresetFolder" => {
            let name = s.tones_local_new_folder.text.trim().to_string();
            if !name.is_empty() {
                s.proto.send("createPresetFolder", json!({ "name": name }));
                s.tones_local_new_folder = TextEdit::new("");
            }
        }
        "SelectLocalPresetFolder" => {
            s.tones_local_folder = a0_str.to_string();
        }
        "ToggleLocalSetlistBuilder" => {
            s.tones_local_setlist_open = !s.tones_local_setlist_open;
        }
        "AssignPresetToActivePad" => {
            let sl = &s.client.ext.setlists;
            if let Some(bank) = sl.banks.iter().find(|b| b.id == sl.active_setlist_id).or_else(|| sl.banks.first()) {
                let bid = bank.id.clone();
                let idx = s.setlist_assign_pad.min(sl.pad_count.saturating_sub(1));
                s.proto.send("assignSetlistSlot", json!({ "setlistId": bid, "slotIndex": idx, "presetId": a0_str }));
            }
        }
        "CommitSavePreset" => {
            let name = s.save_preset_name.text.trim().to_string();
            if !name.is_empty() {
                let cat = s.save_preset_category.text.trim().to_string();
                let desc = s.save_preset_desc.text.trim().to_string();
                let tags: Vec<String> = s
                    .save_preset_tags
                    .text
                    .split(',')
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty())
                    .collect();
                if s.save_preset_as_mode {
                    s.proto.send(
                        "savePresetAs",
                        json!({ "name": name, "category": cat, "description": desc, "tags": tags }),
                    );
                } else {
                    if let Some(p) = &mut s.client.active_preset {
                        p.name = name;
                        p.category = cat;
                        p.description = desc;
                        p.tags = tags;
                    }
                    s.proto.save_preset(&s.client);
                }
                s.save_preset_modal_open = false;
            }
        }
        "TogglePresetChooser" => {
            let open = !s.preset_chooser_open;
            s.close_all_popovers();
            s.preset_chooser_open = open;
        }
        "ToggleNewPresetMenu" => {
            let open = !s.new_preset_menu_open;
            s.close_all_popovers();
            s.new_preset_menu_open = open;
        }
        "TogglePresetExtraMenu" => {
            let open = !s.preset_extra_menu_open;
            s.close_all_popovers();
            s.preset_extra_menu_open = open;
        }
        "ToggleActiveFavorite" => {
            let pid = s.client.active_preset_id.clone();
            if !pid.is_empty() {
                let fav = !s.client.favorite_preset_ids.contains(&pid);
                s.proto.set_preset_favorite(&mut s.client, &pid, fav);
            }
        }
        "ToggleFavorite" => {
            let fav = !s.client.favorite_preset_ids.contains(a0_str);
            s.proto.set_preset_favorite(&mut s.client, a0_str, fav);
        }
        "LoadPreset" => {
            s.preset_chooser_open = false;
            s.request_preset_action(PendingPresetAction::LoadPreset(a0_str.to_string()));
        }
        "AddPresetToMixer" => {
            s.proto.add_active_preset_to_mixer(a0_str);
            s.preset_chooser_open = false;
            s.chain_mixer_view = true;
        }
        "OpenPresetDetails" => {
            s.preset_chooser_open = false;
            s.preset_details_id = Some(a0_str.to_string());
        }
        "ClosePresetDetails" => s.preset_details_id = None,
        "UnsavedDiscard" => {
            if let Some(act) = s.pending_preset_action.take() {
                s.execute_preset_action(act);
            }
        }
        "UnsavedSaveAndContinue" => {
            s.proto.save_preset(&s.client);
            if let Some(act) = s.pending_preset_action.take() {
                s.execute_preset_action(act);
            }
        }
        "UnsavedCancel" => s.pending_preset_action = None,
        "SetPresetFilter" => {
            let f = match a0_str {
                "user" => PresetFilter::User,
                "factory" => PresetFilter::Factory,
                "favorites" => PresetFilter::Favorites,
                _ => PresetFilter::All,
            };
            s.preset_filter = s.choose_preset_filter(f);
            s.preset_chooser_page = 0;
        }
        "SelectPresetFolder" => {
            s.preset_chooser_folder = a0_str.to_string();
            s.preset_chooser_page = 0;
        }
        "ToggleInputModeFlyout" => {
            let open = !s.input_mode_flyout_open;
            s.close_all_popovers();
            if open {
                s.hide_other_input_hint();
            }
            s.input_mode_flyout_open = open;
        }
        "SetInputMode" => {
            s.client.ext.input_mode.mode = a0_str.to_string();
            s.proto.send("setInputMode", json!({ "mode": a0_str }));
            s.input_mode_flyout_open = false;
        }
        "AcceptOtherInputHint" => {
            if let Some(m) = s.client.ext.other_input_hint.suggested_mode.clone() {
                s.proto.send("setInputMode", json!({ "mode": m }));
            }
            s.dismiss_other_input_hint();
        }
        "DismissOtherInputHint" => s.dismiss_other_input_hint(),
        "ToggleInputLevellingFlyout" => {
            let open = !s.input_levelling_flyout_open;
            s.close_all_popovers();
            s.input_levelling_flyout_open = open;
        }
        "SelectLevellingProfile" => {
            s.client.ext.input_levelling.active_id = a0_str.to_string();
            s.proto.send("selectInputLevellingProfile", json!({ "id": a0_str }));
            s.input_levelling_flyout_open = false;
        }
        "SetLevellingTab" => s.input_levelling_tab = a0_i64 as usize,
        "DeleteLevellingProfile" => {
            s.proto.send("deleteInputLevellingProfile", json!({ "id": a0_str }));
        }
        "OpenTrainInputModal" => {
            s.close_all_popovers();
            s.input_levelling_modal_open = true;
        }
        "CloseTrainInputModal" => {
            s.input_levelling_modal_open = false;
            if s.client.ext.input_levelling.training_active {
                s.client.ext.input_levelling.training_active = false;
                s.proto.send("stopInputLevellingTraining", json!({}));
            }
        }
        "ToggleTrainInput" => {
            let next = !s.client.ext.input_levelling.training_active;
            s.client.ext.input_levelling.training_active = next;
            s.proto.send(
                if next { "startInputLevellingTraining" } else { "stopInputLevellingTraining" },
                json!({}),
            );
        }
        "SaveTrainedInputProfile" => {
            let name = s.input_levelling_name.text.trim().to_string();
            if !name.is_empty() {
                s.proto.send("saveInputLevellingProfile", json!({ "name": name }));
                s.input_levelling_name = TextEdit::new("");
                s.input_levelling_modal_open = false;
            }
        }
        "ToggleGate" => {
            s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
            let on = s.client.global_chain.gate_enabled;
            s.proto.set_global_chain_param("gate.enabled", json!(on));
        }
        "ToggleGateFlyout" => {
            let open = !s.gate_settings_flyout_open;
            s.close_all_popovers();
            s.gate_settings_flyout_open = open;
        }
        "ToggleGateLearn" => {
            if s.client.ext.gate_learn.state == "listening" {
                s.proto.send("stopGateLearn", json!({}));
            } else {
                s.proto.send("startGateLearn", json!({ "target": "global" }));
            }
        }
        "ToggleTranspose" => {
            let next = if s.client.global_chain.transpose_semitones.abs() > 0.05 { 0.0 } else { -1.0 };
            s.client.global_chain.transpose_semitones = next;
            s.proto.set_global_chain_param("transpose.semitones", json!(next));
        }
        "StepTranspose" => {
            let next = (s.client.global_chain.transpose_semitones + a0_i64 as f64).clamp(-12.0, 12.0);
            s.client.global_chain.transpose_semitones = next;
            s.proto.set_global_chain_param("transpose.semitones", json!(next));
        }
        "ToggleGlobalEq" => {
            s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
            let on = s.client.global_chain.eq_enabled;
            s.proto.set_global_chain_param("eq.enabled", json!(on));
        }
        "OpenGlobalEq" => {
            let open = !s.global_eq_open;
            s.close_all_popovers();
            s.global_eq_open = open;
            if open {
                s.proto.watch_spectrum("post", "global_eq");
            }
        }
        "CloseGlobalEq" => s.global_eq_open = false,
        "ResetGlobalEq" => {
            for i in 0..4 {
                s.client.global_chain.eq_bands[i].gain_db = 0.0;
                s.proto.set_global_chain_param(&format!("eq.band{i}.gain"), json!(0.0));
            }
        }
        "ToggleOutputMute" => {
            let m = !s.client.output_muted;
            s.proto.set_output_muted(&mut s.client, m);
        }
        "ToggleOutputStatusFlyout" => {
            let open = !s.output_status_flyout_open;
            s.close_all_popovers();
            s.output_status_flyout_open = open;
        }

        // ── Footer, Theme, Tempo & Demo Audio ──
        "UndoChain" => s.undo_chain(),
        "RedoChain" => s.redo_chain(),
        "ToggleAB" => s.toggle_ab(),
        "SelectSlotA" => {
            if s.client.chain_history.active_slot_b {
                s.toggle_ab();
            }
        }
        "SelectSlotB" => {
            if !s.client.chain_history.active_slot_b {
                s.toggle_ab();
            }
        }
        "CopyAB" => {
            s.copy_a_to_b();
            s.client.set_toast(if s.client.chain_history.active_slot_b {
                "Copied B → A"
            } else {
                "Copied A → B"
            });
        }
        "ToggleDemoPlay" => s.proto.toggle_demo_play(&mut s.client),
        "ToggleDemoLoop" => s.client.demo_repeat = !s.client.demo_repeat,
        "ToggleDemoClipMenu" => {
            let open = !s.demo_clip_menu_open;
            s.close_all_popovers();
            s.demo_clip_menu_open = open;
        }
        "CycleDemoClip" => {
            if s.client.demo_clips.len() > 1 {
                let cur = s
                    .client
                    .demo_clips
                    .iter()
                    .position(|c| c.id == s.client.active_demo_clip_id)
                    .unwrap_or(0);
                let next = s.client.demo_clips[(cur + 1) % s.client.demo_clips.len()].id.clone();
                s.client.active_demo_clip_id = next.clone();
                s.proto.set_app_setting(&mut s.client, "demoAudio.selectedId", json!(next));
            }
        }
        "SelectDemoClip" => {
            s.client.active_demo_clip_id = a0_str.to_string();
            s.proto.set_app_setting(&mut s.client, "demoAudio.selectedId", json!(a0_str));
            s.demo_clip_menu_open = false;
            if s.client.demo_playing {
                s.proto.send("stopDemoAudio", json!({}));
                s.proto.play_demo_source(&mut s.client);
            }
        }
        "RenderDemoWav" => {
            s.proto.render_demo_audio(&s.client);
            s.demo_clip_menu_open = false;
            s.options_sheet_open = false;
        }
        "ToggleBpmPopover" => {
            let open = !s.bpm_popover_open;
            s.close_all_popovers();
            s.bpm_popover_open = open;
        }
        "StepBpm" => {
            let next = s.client.ext.metronome.bpm + a0_i64 as f64;
            s.proto.set_metronome_bpm(&mut s.client, next);
        }
        "TapTempo" => {
            if let Some(bpm) = s.client.ext.metronome.record_tap() {
                s.proto.set_metronome_bpm(&mut s.client, bpm);
            }
        }
        "ToggleMetronome" => s.proto.toggle_metronome(&mut s.client),
        "OpenMetronome" => {
            let open = !s.metronome_modal_open;
            s.close_all_popovers();
            s.metronome_modal_open = open;
        }
        "CloseMetronome" => {
            s.metronome_modal_open = false;
            s.metronome_bpm_editing = false;
        }
        "StartEditMetroBpm" => {
            s.metronome_bpm_editing = !s.metronome_bpm_editing;
            if s.metronome_bpm_editing {
                s.metronome_bpm_edit = TextEdit::new(&format!("{:.1}", s.client.ext.metronome.bpm));
            } else if let Ok(v) = s.metronome_bpm_edit.text.trim().parse::<f64>() {
                s.proto.set_metronome_bpm(&mut s.client, v.clamp(20.0, 300.0));
            }
        }
        "TunerIntonationAction" => {
            let t = &mut s.client.ext.tuner;
            let _ = t.intonation.set_open_string();
        }
        "TunerIntonationReset" => {
            s.client.ext.tuner.intonation.reset_readings();
        }
        "CycleBeatAccent" => {
            let idx = a0_i64 as usize;
            let pat = &mut s.client.ext.metronome.beat_pattern;
            if let Some(slot) = pat.get_mut(idx) {
                *slot = match slot.as_str() {
                    "H" => "M",
                    "M" => "L",
                    "L" => "S",
                    _ => "H",
                }
                .to_string();
                let copy = pat.clone();
                s.proto.send("setMetronome", json!({ "beatPattern": copy }));
            }
        }
        "ToggleThemeFlyout" => {
            let open = !s.theme_flyout_open;
            s.close_all_popovers();
            s.theme_flyout_open = open;
        }
        "SelectTheme" => s.proto.set_theme(&mut s.client, a0_str),
        "SetLocale" => {
            s.proto.set_app_setting(&mut s.client, "ui.locale", json!(a0_str));
        }
        "SetDensity" => {
            let mode = match a0_str {
                "full" => DensityMode::Full,
                "compact" => DensityMode::Compact,
                _ => DensityMode::Auto,
            };
            s.client.density = mode;
            s.proto.set_app_setting(&mut s.client, "ui.density", json!(a0_str));
        }
        "ToggleOptionsSheet" => {
            let open = !s.options_sheet_open;
            s.close_all_popovers();
            s.options_sheet_open = open;
        }
        "ToggleChainWrap" => s.chain_wrap = !s.chain_wrap,
        "ToggleChainCollapsed" => s.chain_collapsed = !s.chain_collapsed,
        "ToggleChainIcons" => s.chain_icons_mode = !s.chain_icons_mode,
        "CaptureDebugSnap" => {
            s.proto.send("captureDebugSnapshot", json!({ "source": "footer-button" }));
            s.client.set_toast("Capturing debug snapshot…".to_string());
        }

        // ── Designers ──
        "ToggleLayoutSnapGrid" => s.layout_designer_snap_grid = !s.layout_designer_snap_grid,
        "SaveBlendDefinition" => {
            s.proto.send("saveBlendDefinition", json!({ "name": s.blend_editor_name.text.trim() }));
            s.blend_editor_open = false;
        }
        "SaveCompositeDefinition" => {
            s.proto.send(
                "saveCompositeEffect",
                json!({ "name": s.composite_editor_name.text.trim(), "description": s.composite_editor_desc.text.trim() }),
            );
            s.composite_editor_open = false;
        }
        "SaveLayoutDefinition" => {
            s.proto.send(
                "saveEffectLayout",
                json!({ "name": s.layout_designer_name.text.trim(), "bgHex": s.layout_designer_bg_hex.text.trim() }),
            );
            s.layout_designer_open = false;
        }
        "LoadWasmModule" => {
            s.proto.send("importResource", json!({ "resourceType": "wasm" }));
        }
        "CloseDesigners" => {
            s.blend_editor_open = false;
            s.composite_editor_open = false;
            s.layout_designer_open = false;
            s.wasm_designer_open = false;
        }
        _ => return false,
    }
    true
}
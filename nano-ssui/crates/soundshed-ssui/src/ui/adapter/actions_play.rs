//! Action handlers for Signal Chain, Scenes, Multi-Rig Mixer, FX Library, Effect Panel, and Custom Effects.

use crate::app_state::{AppState, PendingPresetAction};
use crate::model::{Page, PickerTarget, ResourcePickerState};
use rune::TextEdit;
use serde_json::json;

pub(super) fn try_dispatch(
    s: &mut AppState,
    name: &str,
    a0_str: &str,
    a0_i64: i64,
    a1_str: &str,
) -> bool {
    match name {
        // ── Signal Chain, Scenes, Multi-Rig, FX Picker ──
        "SelectScene" => s.proto.select_scene(&mut s.client, a0_str),
        "AddScene" => s.proto.add_scene(&s.client),
        "ToggleChainMixerView" => s.chain_mixer_view = !s.chain_mixer_view,
        "SelectMixerRig" => s.request_preset_action(PendingPresetAction::LoadPreset(a0_str.to_string())),
        "RemoveMixerRig" => {
            s.proto.send("removeActivePresetFromMixer", json!({ "presetId": a0_str }));
        }
        "ToggleMixerRigMute" => {
            let cur = s.client.ext.mixer.slots.get(a0_str).is_some_and(|x| x.muted);
            s.proto.send("setMixerSlot", json!({ "presetId": a0_str, "muted": !cur }));
        }
        "ToggleMixerRigSolo" => {
            let cur = s.client.ext.mixer.slots.get(a0_str).is_some_and(|x| x.solo);
            s.proto.send("setMixerSlot", json!({ "presetId": a0_str, "solo": !cur }));
        }
        "OpenCompositeDesigner" => {
            s.close_all_popovers();
            s.composite_editor_open = true;
        }
        "OpenLayoutPicker" => {
            s.close_all_popovers();
            s.layout_picker_open = true;
        }
        "OpenLayoutDesigner" => {
            s.close_all_popovers();
            s.layout_designer_open = true;
        }
        "SelectEffectLayout" => {
            s.layout_picker_open = false;
            let nid = s.selected_node_id.clone();
            s.proto.send("setNodeLayout", json!({ "nodeId": nid, "layoutId": a0_str }));
        }
        "StartEffectRename" => {
            let nid = s.selected_node_id.clone();
            if let Some(n) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&nid)) {
                s.effect_rename_edit = TextEdit::new(&s.client.node_display_name(n));
                s.effect_rename_node_id = Some(nid);
            }
        }
        "CommitEffectRename" => {
            if let Some(nid) = s.effect_rename_node_id.take() {
                let name = s.effect_rename_edit.text.trim().to_string();
                s.proto.send("renameNode", json!({ "nodeId": nid, "name": name }));
            }
        }
        "SaveEffectPreset" => {
            let name = s.effect_preset_save_name.text.trim().to_string();
            if !name.is_empty() {
                let nid = s.selected_node_id.clone();
                s.proto.send("saveEffectPreset", json!({ "nodeId": nid, "name": name }));
                s.effect_preset_save_name = TextEdit::new("");
            }
        }
        "LoadEffectPreset" => {
            let nid = s.selected_node_id.clone();
            s.proto.send("loadEffectPreset", json!({ "nodeId": nid, "presetId": a0_str }));
            s.effect_presets_menu_open = false;
        }
        "DeleteEffectPreset" => {
            s.proto.send("deleteEffectPreset", json!({ "presetId": a0_str }));
        }
        "SetResourcePickerTab" => s.resource_picker_tab = a0_i64 as usize,
        "ClearNodeResource" => {
            let nid = s.selected_node_id.clone();
            let rtype = if a0_str.is_empty() { "nam" } else { a0_str }.to_lowercase();
            let ridx = if a1_str.eq_ignore_ascii_case("b") { 1 } else { 0 };
            s.proto.set_node_resource(&mut s.client, &nid, &rtype, "", ridx);
        }
        "ToggleIrMics" => {
            let nid = s.selected_node_id.clone();
            let cur = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&nid)).map(|n| n.param("micsEnabled", 0.0) >= 0.5).unwrap_or(false);
            s.proto.set_node_param(&mut s.client, &nid, "micsEnabled", if cur { 0.0 } else { 1.0 });
        }
        "ToggleEffectMixerMute" => {
            let nid = s.selected_node_id.clone();
            let key = format!("channel{a0_str}Mute");
            let cur = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&nid)).map(|n| n.param(&key, 0.0) >= 0.5).unwrap_or(false);
            s.proto.set_node_param(&mut s.client, &nid, &key, if cur { 0.0 } else { 1.0 });
        }
        "ToggleEffectMixerSolo" => {
            let nid = s.selected_node_id.clone();
            let key = format!("channel{a0_str}Solo");
            let cur = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&nid)).map(|n| n.param(&key, 0.0) >= 0.5).unwrap_or(false);
            s.proto.set_node_param(&mut s.client, &nid, &key, if cur { 0.0 } else { 1.0 });
        }
        "OpenFxPickerAppend" => {
            s.close_all_popovers();
            s.effect_picker = Some(PickerTarget::AppendEnd);
        }
        "CloseFxPicker" => s.effect_picker = None,
        "SetPickerCategory" => s.picker_category = a0_str.to_string(),
        "PickEffect" => {
            if let Some(target) = s.effect_picker.take() {
                match target {
                    PickerTarget::AppendEnd => s.proto.add_node_end(&mut s.client, a0_str),
                    PickerTarget::InsertOnEdge(edge) => s.proto.add_node_on_edge(&mut s.client, a0_str, &edge),
                    PickerTarget::ReplaceNode(nid) => s.proto.replace_node(&mut s.client, &nid, a0_str),
                }
                s.proto.record_fx_recent(&mut s.client, a0_str);
            }
        }
        "AddEffectEnd" => {
            s.page = Page::Chain;
            s.proto.add_node_end(&mut s.client, a0_str);
            s.proto.record_fx_recent(&mut s.client, a0_str);
        }
        "CloseContextMenu" => s.context_menu = None,
        "ContextToggleBypass" => {
            if let Some(ctx) = s.context_menu.take() {
                let enabled = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&ctx.node_id)).map(|n| n.enabled).unwrap_or(true);
                s.proto.set_node_bypassed(&mut s.client, &ctx.node_id, enabled);
            }
        }
        "ContextReplaceEffect" => {
            if let Some(ctx) = s.context_menu.take() {
                s.effect_picker = Some(PickerTarget::ReplaceNode(ctx.node_id));
            }
        }
        "ContextRemoveEffect" => {
            if let Some(ctx) = s.context_menu.take() {
                s.proto.remove_node(&mut s.client, &ctx.node_id);
            }
        }
        "CancelCompositeEdit" => s.proto.cancel_composite_edit(),

        // ── Effect Panel ──
        "ToggleSelectedBypass" => {
            let nid = s.selected_node_id.clone();
            let enabled = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&nid)).map(|n| n.enabled).unwrap_or(true);
            s.proto.set_node_bypassed(&mut s.client, &nid, enabled);
        }
        "RemoveSelectedNode" => {
            let nid = s.selected_node_id.clone();
            s.proto.remove_node(&mut s.client, &nid);
        }
        "ToggleEffectDspDrawer" => s.effect_dsp_drawer_open = !s.effect_dsp_drawer_open,
        "ToggleEffectPresets" => {
            let open = !s.effect_presets_menu_open;
            s.close_all_popovers();
            s.effect_presets_menu_open = open;
        }
        "OpenResourcePicker" => {
            let nid = s.selected_node_id.clone();
            let rtype = if a0_str.is_empty() { "nam".to_string() } else { a0_str.to_lowercase() };
            let ridx = if a1_str.eq_ignore_ascii_case("b") { 1 } else { 0 };
            s.close_all_popovers();
            s.resource_picker = Some(ResourcePickerState {
                node_id: nid,
                resource_type: rtype,
                resource_index: ridx,
                search: String::new(),
                category: String::new(),
                original_resource_id: String::new(),
            });
        }
        "CloseResourcePicker" => s.resource_picker = None,
        "PickResource" => {
            if let Some(rp) = s.resource_picker.take() {
                s.proto.set_node_resource(&mut s.client, &rp.node_id, &rp.resource_type, a0_str, rp.resource_index);
            }
        }
        "ToggleParamSwitch" => {
            let nid = s.selected_node_id.clone();
            if let Some((cur, lo, hi)) = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&nid)).and_then(|n| {
                s.client.find_effect_type(&n.node_type).and_then(|ei| ei.find_param(a0_str)).map(|pi| {
                    (n.param(&pi.key, pi.default_value), pi.min_value, pi.max_value)
                })
            }) {
                let on = cur >= (lo + hi) * 0.5;
                s.proto.set_node_param(&mut s.client, &nid, a0_str, if on { lo } else { hi });
                s.request_response_if_needed();
            }
        }
        "ToggleNodeCalibration" => {
            let nid = s.selected_node_id.clone();
            let cur = s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&nid))
                .map(|n| n.param("useCalibration", 0.0) >= 0.5)
                .unwrap_or(false);
            s.proto.send("setNodeCalibration", json!({ "nodeId": nid, "useCalibration": !cur }));
        }
        "AutoAlignIr" => {
            let nid = s.selected_node_id.clone();
            s.proto.send("autoAlignIrCabinet", json!({ "nodeId": nid }));
        }
        "ToggleIrPhase" => {
            let nid = s.selected_node_id.clone();
            let cur = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(&nid)).map(|n| n.param("irBPhaseInvert", 0.0) >= 0.5).unwrap_or(false);
            s.proto.set_node_param(&mut s.client, &nid, "irBPhaseInvert", if cur { 0.0 } else { 1.0 });
        }
        "MatchSimpleCabIr" => {
            let nid = s.selected_node_id.clone();
            s.proto.send("matchSimpleCabIr", json!({ "nodeId": nid }));
        }
        "ExportSimpleCabIr" => {
            let nid = s.selected_node_id.clone();
            s.proto.send("exportSimpleCabIr", json!({ "nodeId": nid }));
        }
        "ToggleNodeGateLearn" => {
            let nid = s.selected_node_id.clone();
            if s.client.ext.gate_learn.state == "listening" {
                s.proto.send("stopGateLearn", json!({}));
            } else {
                s.proto.send("startGateLearn", json!({ "nodeId": nid }));
            }
        }

        _ => return false,
    }
    true
}
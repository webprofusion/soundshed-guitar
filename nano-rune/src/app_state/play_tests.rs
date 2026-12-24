//! What the Play page's dialogs, the FX library and dropped files do.

use super::*;
use crate::model::{EffectTypeInfo, ExposedResourceInfo, GUID_IR_CAB, GUID_NAM_AMP};
use crate::model_ext::CompositePresetSummary;
use rune::{Env, Key, KeyEvent, Mods, Runtime, Tx};

fn press(s: &mut AppState, key: Key) -> bool {
    let ev = KeyEvent {
        key,
        mods: Mods::default(),
    };
    crate::on_key_app(s, &ev, &mut Tx::default())
}

/// The demo rig with a NAM amp and a cabinet that has two IR slots.
fn with_rig() -> AppState {
    let mut s = AppState::for_ui_tests();
    let kind = |id: &str, slots: &[(&str, i32)]| EffectTypeInfo {
        effect_type: id.to_string(),
        category: "amp".to_string(),
        exposed_resources: slots
            .iter()
            .map(|(t, i)| ExposedResourceInfo {
                resource_type: t.to_string(),
                resource_index: *i,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    s.client
        .catalog
        .retain(|e| e.effect_type != GUID_NAM_AMP && e.effect_type != GUID_IR_CAB);
    s.client.catalog.push(kind(GUID_NAM_AMP, &[("nam", 0)]));
    s.client.catalog.push(kind(GUID_IR_CAB, &[("ir", 0), ("ir", 1)]));
    let graph = &mut s.client.active_preset.as_mut().unwrap().graph;
    let last = graph.edges.iter_mut().find(|e| e.to == OUTPUT_NODE_ID).unwrap();
    let mut onward = last.clone();
    last.to = "cab".into();
    onward.from = "cab".into();
    graph.edges.push(onward);
    let at = graph.nodes.len() - 1;
    graph.nodes.insert(
        at,
        GraphNode {
            id: "cab".into(),
            node_type: GUID_IR_CAB.into(),
            enabled: true,
            ..Default::default()
        },
    );
    s
}

fn amp_id(s: &AppState) -> String {
    let nodes = &s.client.active_preset.as_ref().unwrap().graph.nodes;
    nodes.iter().find(|n| n.node_type == GUID_NAM_AMP).unwrap().id.clone()
}

#[test]
fn a_model_goes_to_the_amp_and_an_ir_to_the_cab() {
    let s = with_rig();
    let amp = amp_id(&s);
    assert_eq!(s.resource_drop_slot_of(&amp, "nam"), Some(0));
    assert_eq!(s.resource_drop_slot_of(&amp, "ir"), None);
    assert_eq!(s.resource_drop_slot_of("cab", "ir"), Some(0));
    assert_eq!(s.resource_drop_slot_of(INPUT_NODE_ID, "nam"), None);

    assert!(s.node_takes_files(&amp, &["x/Lead.NAM".into()]));
    assert!(!s.node_takes_files(&amp, &["x/room.wav".into(), "x/lead.nam".into()]));
}

#[test]
fn a_dropped_preset_pack_asks_and_offers_a_session_when_turned_down() {
    let mut s = with_rig();
    s.handle_dropped_files(&["x/Set.soundshed.presets".into()]);
    let asked = s.confirm_modal.as_ref().map(|c| c.action.clone());
    assert!(matches!(asked, Some(ConfirmAction::ImportPresetPack(_, Some(_)))));

    s.cancel_confirm();
    let next = s.confirm_modal.as_ref().map(|c| c.action.clone());
    assert!(matches!(next, Some(ConfirmAction::StartArchiveSession(_))));
    s.cancel_confirm();
    assert!(s.confirm_modal.is_none());
}

#[test]
fn a_saved_mix_is_edited_with_its_description_and_tags() {
    let mut s = with_rig();
    let mixer = &mut s.client.ext.mixer;
    mixer.composite_presets = vec![CompositePresetSummary {
        id: "mix".into(),
        name: "wall".into(),
        description: "two-amps".into(),
        tags: vec!["stereo".into(), "mine".into()],
        ..Default::default()
    }];
    mixer.active_composite_preset_id = "mix".into();
    s.open_multi_rig_save();
    assert_eq!(s.multi_rig_save_id.as_deref(), Some("mix"));
    assert_eq!(s.multi_rig_save_desc.text, "two-amps");
    assert!(s.multi_rig_save_selected_tags.contains("mine"));
    assert_eq!(s.multi_rig_tag_choices().last().map(String::as_str), Some("mine"));

    // Escape closes the dialog and nothing else.
    assert!(press(&mut s, Key::Escape));
    assert!(!s.multi_rig_save_modal_open);

    // A mix that is not saved yet starts empty.
    s.client.ext.mixer.active_composite_preset_id.clear();
    s.open_multi_rig_save();
    assert!(s.multi_rig_save_id.is_none() && s.multi_rig_save_name.text.is_empty());
}

#[test]
fn leaving_a_composite_asks_only_when_it_was_edited() {
    let mut s = with_rig();
    s.client.ext.composite_edit.active = true;
    s.client.ext.composite_edit.dirty = true;
    s.discard_edits_then(ConfirmAction::ExitCompositeEdit);
    assert!(s.client.ext.composite_edit.active && s.confirm_modal.is_some());

    s.confirm_modal = None;
    s.client.ext.composite_edit.dirty = false;
    s.client.active_preset_dirty = false;
    s.discard_edits_then(ConfirmAction::ExitCompositeEdit);
    assert!(!s.client.ext.composite_edit.active && s.confirm_modal.is_none());
}

#[test]
fn the_docked_fx_library_is_no_dialog_and_enter_adds_nothing() {
    let mut s = with_rig();
    s.viewport = [1280.0, 820.0];
    let nodes = |s: &AppState| s.client.active_preset.as_ref().unwrap().graph.nodes.len();
    let before = nodes(&s);
    s.open_fx_picker(PickerTarget::AppendEnd);
    assert!(s.fx_picker_docked() && !s.is_heavy_modal_open());

    press(&mut s, Key::Enter);
    assert_eq!(nodes(&s), before);

    // On a small window it is over the page.
    s.viewport = [740.0, 420.0];
    assert!(!s.fx_picker_docked() && s.is_heavy_modal_open());
}

#[test]
fn replacing_opens_on_the_effects_own_category() {
    let mut s = with_rig();
    s.picker_category = "delay".into();
    let amp = amp_id(&s);
    s.open_fx_picker(PickerTarget::ReplaceNode(amp));
    assert_eq!(s.picker_category, "amp");
}

#[test]
fn a_library_at_a_connector_that_went_away_closes() {
    let mut s = with_rig();
    let edge = s.client.active_preset.as_ref().unwrap().graph.edges[0].clone();
    s.effect_picker = Some(PickerTarget::InsertOnEdge(edge));
    s.ensure_valid_selection();
    assert!(s.effect_picker.is_some());

    s.client.active_preset.as_mut().unwrap().graph.edges.clear();
    s.ensure_valid_selection();
    assert!(s.effect_picker.is_none());
}

#[test]
fn a_file_dropped_on_a_block_loads_there() {
    let path = std::env::temp_dir().join(format!("rune-drop-{}.nam", std::process::id()));
    std::fs::write(&path, "{}").unwrap();
    let mut s = with_rig();
    s.viewport = [1280.0, 820.0];
    s.client.active_preset_dirty = false;
    let amp = amp_id(&s);
    let mut rt = Runtime::new(s, crate::ui::shell::view, (1280.0, 820.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);

    // The cab takes no model, so the file goes on to the page, which has nothing selected for it.
    rt.state.selected_node_id = "cab".into();
    let cab = rt.find("node/cab").expect("cab drawn");
    rt.drop_files(vec![path.clone()], Some(cab));
    rt.frame(2.0 / 60.0);
    assert!(!rt.state.client.active_preset_dirty);

    let at = rt.find(&format!("node/{amp}")).expect("amp drawn");
    rt.drop_files(vec![path.clone()], Some(at));
    rt.frame(3.0 / 60.0);
    assert!(rt.state.client.active_preset_dirty);
    assert_eq!(rt.state.client.toast.as_deref(), Some(tr("app.loadedDroppedNamModel")));
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_pads_save_button_assigns_when_held_only() {
    let mut s = AppState::for_ui_tests();
    s.viewport = [1280.0, 820.0];
    s.page = Page::Setlist;
    s.client.ext.setlists.banks = vec![crate::model_ext::SetlistBank {
        id: "b1".into(),
        name: "bank".into(),
        slots: vec![String::new(); 4],
        ..Default::default()
    }];
    s.client.ext.setlists.active_setlist_id = "b1".into();
    let active = s.client.active_preset_id.clone();
    assert!(!active.is_empty());
    let mut rt = Runtime::new(s, crate::ui::shell::view, (1280.0, 820.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);

    rt.click("sl/assign/false/1");
    rt.frame(2.0 / 60.0);
    assert_eq!(rt.state.client.ext.setlists.banks[0].slots[1], "");

    let (x, y) = rt.find("sl/assign/false/1").expect("save button drawn");
    rt.pointer_down(x, y);

    for i in 0..60 {
        rt.frame(0.1 + i as f64 / 60.0);
    }

    rt.pointer_up(x, y);
    assert_eq!(rt.state.client.ext.setlists.banks[0].slots[1], active);
}

#[test]
fn the_beta_notice_shows_once_and_only_where_there_is_another_ui() {
    let fresh = |native_only: bool| {
        let mut s = AppState::for_ui_tests();
        s.confirm_modal = None;
        s.beta_notice_checked = false;
        s.client.ext.environment.native_editor = true;
        s.client.ext.environment.native_editor_only = native_only;
        s.client
            .ext
            .app_settings
            .insert(app_config::UI_NATIVE_EDITOR.into(), true.into());
        s
    };

    let mut s = fresh(false);
    assert!(s.show_beta_notice_once());
    let other = s.confirm_modal.as_ref().and_then(|c| c.other.clone());
    assert!(matches!(other, Some((_, ConfirmAction::ReportBug))));

    // The next window finds the shared setting.
    s.confirm_modal = None;
    s.beta_notice_checked = false;
    assert!(!s.show_beta_notice_once() && s.confirm_modal.is_none());

    assert!(!fresh(true).show_beta_notice_once());
}

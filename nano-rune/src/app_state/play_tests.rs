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
fn a_dropped_preset_pack_asks_one_question() {
    let mut s = with_rig();
    s.handle_dropped_files(&["x/Set.soundshed.presets".into()]);
    let asked = s.confirm_modal.clone().unwrap();
    assert!(matches!(asked.action, ConfirmAction::ImportPresetPack(_)));
    assert!(matches!(asked.also, Some((_, ConfirmAction::StartArchiveSession(_)))));

    s.cancel_confirm();
    assert!(s.confirm_modal.is_none());

    // Models and layouts alone are not presets to open.
    s.handle_dropped_files(&["x/Models.zip".into()]);
    let asked = s.confirm_modal.clone().unwrap();
    assert!(matches!(asked.action, ConfirmAction::ImportPresetPack(_)));
    assert!(asked.also.is_none());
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
fn taking_out_a_rig_asks_only_when_that_rig_was_edited() {
    let mut s = with_rig();
    let on_screen = s.client.active_preset_id.clone();
    let state = |unsaved: bool| {
        serde_json::json!({
            "activePresetIds": [on_screen.clone(), "b", "c"],
            "mixer": { "presets": { on_screen.clone(): {}, "b": { "unsaved": unsaved }, "c": {} } },
        })
    };
    let rigs = |s: &AppState| s.client.ext.mixer.active_preset_ids.clone();
    crate::protocol_ext::apply_extended_state(&state(true), &mut s.client);
    s.client.ext.mixer.active_composite_preset_id = "mix".into();
    s.client.active_preset_dirty = false;

    // Another rig's edits are no reason to ask about this one.
    s.request_rig_removal("c");
    assert!(s.confirm_modal.is_none());
    assert_eq!(rigs(&s), [on_screen.as_str(), "b"]);
    assert!(s.client.ext.mixer.active_composite_preset_id.is_empty());

    // Edited, though it is not the one on screen: Cancel keeps it, Don't save takes it out.
    s.request_rig_removal("b");
    s.cancel_confirm();
    assert_eq!(rigs(&s), [on_screen.as_str(), "b"]);
    s.request_rig_removal("b");
    assert!(s.confirm_modal.as_ref().is_some_and(|asked| !asked.danger));
    s.go_on_without_saving();
    assert!(s.leaving.is_none());
    assert_eq!(rigs(&s), [on_screen.as_str()]);

    // The one on screen goes by the preset's own flag.
    crate::protocol_ext::apply_extended_state(&state(false), &mut s.client);
    s.client.active_preset_dirty = true;
    s.request_rig_removal(&on_screen);
    assert!(s.confirm_modal.is_some());
}

/// The preset on screen and rig "b", which has unsaved edits.
fn with_an_edited_rig_off_screen() -> AppState {
    let mut s = with_rig();
    let on_screen = s.client.active_preset_id.clone();
    let state = serde_json::json!({
        "activePresetIds": [on_screen.clone(), "b"],
        "mixer": { "presets": { on_screen: {}, "b": { "unsaved": true } } },
    });
    crate::protocol_ext::apply_extended_state(&state, &mut s.client);
    s.client.active_preset_dirty = false;
    s
}

#[test]
fn a_load_asks_about_every_rig_with_three_answers() {
    let asked = |edit: fn(&mut AppState)| {
        let mut s = with_an_edited_rig_off_screen();
        s.viewport = [1280.0, 820.0];
        edit(&mut s);
        s.request_preset_action(PendingPresetAction::NewPreset(String::new()));
        s
    };
    let mut rt = Runtime::new(
        asked(|_| {}),
        crate::ui::shell::view,
        (1280.0, 820.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);

    for key in ["confirm/cancel", "confirm/dont-save", "confirm/save"] {
        assert!(rt.find(key).is_some(), "{key}");
    }

    let none = asked(|s| s.client.ext.mixer.slots.get_mut("b").unwrap().unsaved = false);
    assert!(none.confirm_modal.is_none() && none.leaving.is_none());
}

#[test]
fn edits_let_go_for_a_load_that_fails_are_asked_about_again() {
    let mut s = with_an_edited_rig_off_screen();
    s.client.active_preset_dirty = true;
    s.execute_preset_action(PendingPresetAction::SelectSetlistCursor(0));
    assert!(
        !s.client.any_rig_unsaved(),
        "a second press before the answer does not ask"
    );

    let error = serde_json::json!({ "message": "no such preset" });
    crate::protocol_ext::apply_extended_message("error", &error, &mut s.client);
    assert!(s.client.active_preset_dirty && s.client.other_rig_unsaved());
}

#[test]
fn closing_new_riff_asks_about_a_take_recorded_since_it_opened() {
    let mut s = with_rig();
    let asks = |s: &mut AppState| {
        s.request_close_riff();
        s.confirm_modal
            .take()
            .is_some_and(|c| matches!(c.action, ConfirmAction::DiscardRiffTake))
    };
    s.open_new_riff();
    s.client.ext.riffs.capture.active = true;
    assert!(asks(&mut s) && s.jam_riff_capture_open);

    let capture = &mut s.client.ext.riffs.capture;
    capture.active = false;
    capture.has_audio = true;
    capture.take_id = "take".into();
    assert!(asks(&mut s) && s.jam_riff_capture_open);
    s.execute_confirm_action(ConfirmAction::DiscardRiffTake);
    assert!(!s.jam_riff_capture_open);

    // The take is still there when New Riff opens again, and has been asked about.
    s.open_new_riff();
    assert!(!asks(&mut s) && !s.jam_riff_capture_open);
}

#[test]
fn a_previews_playhead_goes_to_a_start_marker_that_moved() {
    let mut s = with_rig();
    let earlier = std::time::Instant::now() - std::time::Duration::from_secs(2);
    let capture = &mut s.client.ext.riffs.capture;
    capture.preview_at = Some(earlier);
    capture.set_trim(0.0, 0.5);
    s.send_riff_preview_region(false);
    assert_eq!(
        s.client.ext.riffs.capture.preview_at,
        Some(earlier),
        "the end alone moved"
    );

    s.client.ext.riffs.capture.set_trim(0.25, 0.5);
    s.send_riff_preview_region(false);
    assert!(s.client.ext.riffs.capture.preview_at.unwrap() > earlier);
}

#[test]
fn new_riffs_buttons_and_the_shortcuts_ask_over_the_window() {
    for shortcut in ['k', 'o', ','] {
        let mut s = with_rig();
        s.viewport = [1280.0, 820.0];
        s.open_new_riff();
        s.client.ext.riffs.capture.has_audio = true;
        s.client.ext.riffs.capture.take_id = "take".into();
        assert!(press(&mut s, Key::Command(shortcut)));
        assert!(s.jam_riff_capture_open && s.confirm_modal.is_some(), "Ctrl+{shortcut}");
    }

    let mut s = with_rig();
    s.viewport = [1280.0, 820.0];
    s.open_new_riff();
    s.client.ext.riffs.capture.active = true;
    let mut rt = Runtime::new(s, crate::ui::shell::view, (1280.0, 820.0), Env::new(true, 1.0));
    let mut now = 0.0;
    let mut click = |rt: &mut Runtime<AppState>, key: &str| {
        for _ in 0..30 {
            now += 1.0 / 60.0;
            rt.frame(now);
        }

        rt.click(key);
    };
    click(&mut rt, "rcap/cancel");
    click(&mut rt, "confirm/cancel");
    assert!(rt.state.jam_riff_capture_open && rt.state.confirm_modal.is_none());
    click(&mut rt, "rcap/close");
    click(&mut rt, "confirm/ok");
    assert!(!rt.state.jam_riff_capture_open);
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
fn a_full_pad_is_replaced_by_holding_its_save_button_only() {
    let mut s = AppState::for_ui_tests();
    s.viewport = [1280.0, 820.0];
    s.page = Page::Setlist;
    s.client.ext.setlists.banks = vec![crate::model_ext::SetlistBank {
        id: "b1".into(),
        name: "bank".into(),
        slots: vec![String::new(), "other".into(), String::new(), String::new()],
        ..Default::default()
    }];
    s.client.ext.setlists.active_setlist_id = "b1".into();
    assert!(!s.client.active_preset_id.is_empty());
    let mut rt = Runtime::new(s, crate::ui::shell::view, (1280.0, 820.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);

    assert!(
        rt.find("sl/assign/false/0").is_none(),
        "an empty pad is filled by a press"
    );
    rt.click("sl/assign/false/1");
    rt.frame(2.0 / 60.0);
    assert!(rt.state.confirm_modal.is_none());

    let (x, y) = rt.find("sl/assign/false/1").expect("save button drawn");
    rt.pointer_down(x, y);

    for i in 0..60 {
        rt.frame(0.1 + i as f64 / 60.0);
    }

    rt.pointer_up(x, y);
    let asked = rt.state.confirm_modal.as_ref().map(|c| &c.action);
    assert!(matches!(asked, Some(ConfirmAction::OverwriteSetlistPad(_, 1, ..))));
    assert_eq!(rt.state.client.ext.setlists.banks[0].slots[1], "other");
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

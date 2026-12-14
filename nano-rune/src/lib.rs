pub mod app_state;
pub mod assets;
pub mod bridge;
pub mod chain_layout;
pub mod embed_ffi;
pub mod layouts;
pub mod model;
pub mod model_ext;
pub mod protocol;
pub mod protocol_ext;
pub mod theme;
pub mod ui;

use app_state::AppState;
use rune::{Key, KeyEvent, Tx, Waker};

pub fn setup_app(s: &mut AppState, waker: Waker) {
    s.assets.set_waker(waker.clone());
    if let Some(b) = &mut s.proto.bridge {
        b.set_waker(waker);
    }
}

pub fn poll_app(s: &mut AppState, _now: f64, _tx: &mut Tx) -> bool {
    s.poll_engine()
}

pub fn on_key_app(s: &mut AppState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    let key_name = match &ev.key {
        Key::Text(t) => t.clone(),
        Key::Enter => "Enter".to_string(),
        Key::Backspace => "Backspace".to_string(),
        Key::Delete => "Delete".to_string(),
        Key::Tab => "Tab".to_string(),
        Key::Left => "ArrowLeft".to_string(),
        Key::Right => "ArrowRight".to_string(),
        Key::Up => "ArrowUp".to_string(),
        Key::Down => "ArrowDown".to_string(),
        Key::Home => "Home".to_string(),
        Key::End => "End".to_string(),
        Key::PageUp => "PageUp".to_string(),
        Key::PageDown => "PageDown".to_string(),
        _ => String::new(),
    };

    // Key Learn capture when armed in MIDI & Automation modal
    if !s.client.ext.automation.key_learn_slot_id.is_empty() {
        if ev.key == Key::Escape {
            s.proto.send("armKeyLearn", serde_json::json!({ "slotId": "" }));
            s.client.ext.automation.key_learn_slot_id.clear();
            return true;
        }
        if !key_name.is_empty() && key_name != " " {
            s.proto.send_automation_key(
                &key_name,
                false,
                ev.mods.ctrl,
                ev.mods.alt,
                ev.mods.cmd && !ev.mods.ctrl,
            );
            return true;
        }
    }

    let in_text = s.has_active_text_input();

    match &ev.key {
        Key::Escape => {
            if s.editing_knob.is_some() {
                s.editing_knob = None;
                return true;
            }
            if s.effect_rename_node_id.is_some() {
                s.effect_rename_node_id = None;
                return true;
            }
            if s.scene_rename_id.is_some() {
                s.scene_rename_id = None;
                return true;
            }
            if s.tuner_ref_editing {
                s.tuner_ref_editing = false;
                return true;
            }
            if s.metronome_bpm_editing {
                s.metronome_bpm_editing = false;
                return true;
            }
            if s.setlist_editing_bank {
                s.setlist_editing_bank = false;
                return true;
            }
            if s.confirm_modal.is_some() {
                s.confirm_modal = None;
                return true;
            }
            if s.command_palette_open {
                s.command_palette_open = false;
                return true;
            }
            if s.pending_preset_action.is_some() {
                s.pending_preset_action = None;
                return true;
            }
            if s.client.ext.other_input_hint.suggested_mode.is_some() {
                s.dismiss_other_input_hint();
                return true;
            }
            let any_open = s.is_heavy_modal_open()
                || s.theme_flyout_open
                || s.input_mode_flyout_open
                || s.input_levelling_flyout_open
                || s.gate_settings_flyout_open
                || s.output_status_flyout_open
                || s.bpm_popover_open
                || s.demo_clip_menu_open
                || s.tuner_modal_open
                || s.global_eq_open
                || s.controls_sheet_open
                || s.options_sheet_open
                || s.context_menu.is_some()
                || s.enum_menu.is_some()
                || s.midi_learn_menu.is_some()
                || s.audio_dropdown_open.is_some();
            if any_open {
                s.close_all_popovers();
                return true;
            }
            if s.page == model::Page::Settings {
                s.page = s.page_before_settings;
                return true;
            }
            false
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t.eq_ignore_ascii_case("k") => {
            let opening = !s.command_palette_open;
            s.close_all_popovers();
            s.command_palette_open = opening;
            if opening {
                s.command_palette_query = rune::TextEdit::new("");
            }
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t.eq_ignore_ascii_case("o") => {
            let opening = !s.preset_chooser_open;
            s.close_all_popovers();
            s.preset_chooser_open = opening;
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t == "," => {
            s.close_all_popovers();
            if s.page == model::Page::Settings {
                s.page = s.page_before_settings;
            } else {
                s.page_before_settings = s.page;
                s.page = model::Page::Settings;
            }
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t.eq_ignore_ascii_case("s") => {
            if ev.mods.shift {
                ui::control_bar::open_save_modal(s, true);
            } else {
                let is_factory = s
                    .client
                    .find_preset_summary(&s.client.active_preset_id)
                    .is_some_and(|p| p.source == "factory");
                if is_factory || s.client.active_preset_created {
                    ui::control_bar::open_save_modal(s, is_factory);
                } else {
                    s.proto.save_preset(&s.client);
                }
            }
            true
        }
        Key::Text(t) if !in_text && (ev.mods.ctrl || ev.mods.cmd) && t.eq_ignore_ascii_case("z") => {
            if ev.mods.shift {
                s.redo_chain();
            } else {
                s.undo_chain();
            }
            true
        }
        Key::Text(t) if !in_text && (ev.mods.ctrl || ev.mods.cmd) && t.eq_ignore_ascii_case("y") => {
            s.redo_chain();
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && (t == "=" || t == "+") => {
            let next = (s.client.zoom + 0.1).min(2.0);
            s.proto.set_ui_zoom(&mut s.client, next);
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t == "-" => {
            let next = (s.client.zoom - 0.1).max(0.75);
            s.proto.set_ui_zoom(&mut s.client, next);
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t == "0" => {
            s.proto.set_ui_zoom(&mut s.client, 1.0);
            true
        }
        // Play-page ergonomic shortcuts: Space = bypass selected node, Delete = remove node / collapse split, F2 = rename
        Key::Text(t)
            if !in_text
                && !ev.mods.ctrl
                && !ev.mods.alt
                && !ev.mods.cmd
                && t == " "
                && matches!(s.page, model::Page::Chain | model::Page::Effect)
                && !s.is_heavy_modal_open() =>
        {
            let nid = s.selected_node_id.clone();
            if !nid.is_empty() && nid != model::INPUT_NODE_ID && nid != model::OUTPUT_NODE_ID {
                if let Some(enabled) = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&nid))
                    .map(|n| n.enabled)
                {
                    s.proto.set_node_bypassed(&mut s.client, &nid, enabled);
                    return true;
                }
            }
            false
        }
        Key::Delete
            if !in_text
                && matches!(s.page, model::Page::Chain | model::Page::Effect)
                && !s.is_heavy_modal_open() =>
        {
            let nid = s.selected_node_id.clone();
            if !nid.is_empty() && nid != model::INPUT_NODE_ID && nid != model::OUTPUT_NODE_ID {
                let node_type = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&nid))
                    .map(|n| n.node_type.clone())
                    .unwrap_or_default();
                if model::is_splitter_type(&node_type) || model::is_mixer_type(&node_type) {
                    if let Some((sp_id, mx_id)) = s
                        .client
                        .active_preset
                        .as_ref()
                        .and_then(|p| ui::chain::find_paired_split_for_node(&p.graph, &nid))
                    {
                        s.proto.collapse_split(&sp_id, &mx_id);
                        return true;
                    }
                } else {
                    s.proto.remove_node(&mut s.client, &nid);
                    return true;
                }
            }
            false
        }
        Key::Text(t)
            if !in_text
                && t == "F2"
                && matches!(s.page, model::Page::Chain | model::Page::Effect)
                && !s.is_heavy_modal_open() =>
        {
            let nid = s.selected_node_id.clone();
            if !nid.is_empty() && nid != model::INPUT_NODE_ID && nid != model::OUTPUT_NODE_ID {
                let cur = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&nid))
                    .map(|n| s.client.node_display_name(n))
                    .unwrap_or_default();
                s.effect_rename_node_id = Some(nid);
                s.effect_rename_edit = rune::TextEdit::new(&cur);
                return true;
            }
            false
        }
        _ => {
            // Forward mapped global keyboard automation shortcuts when no text input is active
            if !in_text && !key_name.is_empty() && key_name != " " {
                let has_key_bindings = s
                    .client
                    .ext
                    .automation
                    .slots
                    .iter()
                    .any(|sl| !sl.key_desc.is_empty());
                if has_key_bindings {
                    s.proto.send_automation_key(
                        &key_name,
                        false,
                        ev.mods.ctrl,
                        ev.mods.alt,
                        ev.mods.cmd && !ev.mods.ctrl,
                    );
                    return true;
                }
            }
            false
        }
    }
}

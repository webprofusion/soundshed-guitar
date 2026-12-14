pub mod app_state;
pub mod assets;
pub mod bridge;
pub mod chain_layout;
pub mod custom;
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

fn chord_char(ev: &KeyEvent) -> Option<char> {
    match &ev.key {
        Key::Command(c) => Some(c.to_ascii_lowercase()),
        Key::Text(t) if ev.mods.ctrl || ev.mods.cmd => {
            let mut it = t.chars();
            match (it.next(), it.next()) {
                (Some(c), None) if c != ' ' => Some(c.to_ascii_lowercase()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_function_key(ev: &KeyEvent, n: u8) -> bool {
    match &ev.key {
        Key::Function(f) => *f == n,
        Key::Text(t) => t.len() >= 2 && t.starts_with('F') && t[1..].parse::<u8>().ok() == Some(n),
        _ => false,
    }
}

fn same_mapped_key(a: &str, b: &str) -> bool {
    if a.chars().count() == 1 && b.chars().count() == 1 {
        a.to_lowercase() == b.to_lowercase()
    } else {
        a == b
    }
}

pub fn on_key_app(s: &mut AppState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    let key_name = match &ev.key {
        Key::Text(t) => t.clone(),
        Key::Function(n) => format!("F{n}"),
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

    if !s.client.ext.automation.key_learn_slot_id.is_empty() {
        if ev.key == Key::Escape {
            s.proto.send("armKeyLearn", serde_json::json!({ "slotId": "" }));
            s.client.ext.automation.key_learn_slot_id.clear();
            return true;
        }
        if !key_name.is_empty() && key_name != " " && chord_char(ev).is_none() {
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
            if s.dropdown.is_some() {
                s.dropdown = None;
                return true;
            }
            if s.sg_setup_open {
                s.sg_setup_open = false;
                return true;
            }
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
                || s.audio_dropdown_open.is_some()
                || s.dropdown.is_some()
                || s.sg_setup_open;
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
        _ if chord_char(ev) == Some('k') => {
            let opening = !s.command_palette_open;
            s.close_all_popovers();
            s.command_palette_open = opening;
            if opening {
                s.command_palette_query = rune::TextEdit::new("");
            }
            true
        }
        _ if chord_char(ev) == Some('o') => {
            let opening = !s.preset_chooser_open;
            s.close_all_popovers();
            s.preset_chooser_open = opening;
            true
        }
        _ if chord_char(ev) == Some(',') => {
            s.close_all_popovers();
            if s.page == model::Page::Settings {
                s.page = s.page_before_settings;
            } else {
                s.page_before_settings = s.page;
                s.page = model::Page::Settings;
            }
            true
        }
        _ if chord_char(ev) == Some('s') => {
            if ev.mods.shift {
                ui::adapter::open_save_modal(s, true);
            } else {
                let is_factory = s
                    .client
                    .find_preset_summary(&s.client.active_preset_id)
                    .is_some_and(|p| p.source == "factory");
                if is_factory || s.client.active_preset_created {
                    ui::adapter::open_save_modal(s, is_factory);
                } else {
                    s.proto.save_preset(&s.client);
                }
            }
            true
        }
        _ if !in_text && chord_char(ev) == Some('z') && s.confirm_modal.is_none() && !s.is_heavy_modal_open() => {
            if ev.mods.shift {
                s.redo_chain();
            } else {
                s.undo_chain();
            }
            true
        }
        _ if !in_text && chord_char(ev) == Some('y') && s.confirm_modal.is_none() && !s.is_heavy_modal_open() => {
            s.redo_chain();
            true
        }
        _ if matches!(chord_char(ev), Some('=') | Some('+')) => {
            let next = (s.client.zoom + 0.1).min(2.0);
            s.proto.set_ui_zoom(&mut s.client, next);
            true
        }
        _ if chord_char(ev) == Some('-') => {
            let next = (s.client.zoom - 0.1).max(0.5);
            s.proto.set_ui_zoom(&mut s.client, next);
            true
        }
        _ if chord_char(ev) == Some('0') => {
            s.proto.set_ui_zoom(&mut s.client, 1.0);
            true
        }
        Key::Text(t)
            if !in_text
                && t == " "
                && !ev.mods.ctrl
                && !ev.mods.alt
                && !ev.mods.cmd
                && s.metronome_modal_open
                && s.client.ext.metronome.editable =>
        {
            if let Some(bpm) = s.client.ext.metronome.record_tap() {
                s.proto.set_metronome_bpm(&mut s.client, bpm);
            }
            true
        }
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
                s.proto.remove_node(&mut s.client, &nid);
                return true;
            }
            false
        }
        _ if !in_text
            && is_function_key(ev, 2)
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
            if in_text || key_name.is_empty() || key_name == " " || ev.mods.ctrl || ev.mods.alt || ev.mods.cmd {
                return false;
            }
            if s.confirm_modal.is_some() {
                return false;
            }
            let mapped = s
                .client
                .ext
                .automation
                .slots
                .iter()
                .any(|sl| sl.key_map_keys.iter().any(|k| same_mapped_key(k, &key_name)));
            if !mapped {
                return false;
            }
            let now = std::time::Instant::now();
            let repeat = s
                .last_automation_key
                .as_ref()
                .is_some_and(|(k, at)| *k == key_name && now.duration_since(*at).as_millis() < 80);
            s.last_automation_key = Some((key_name.clone(), now));
            s.proto.send_automation_key(&key_name, repeat, false, false, false);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ui::generated::strings;

    #[test]
    fn shared_string_catalog_supports_english_and_spanish_with_fallback() {
        assert_eq!(strings::tr("en", "nav.play"), "Play");
        assert_eq!(strings::tr("es", "nav.play"), "Tocar");
        // Untranslated key in Spanish automatically falls back to English
        assert_eq!(strings::tr("es", "app.name"), "SOUNDSHED");
        // Parameterized string templates format identically across languages
        assert_eq!(strings::fmt_preset_chooser_title("en", &42), "Presets (42)");
        assert_eq!(strings::fmt_preset_chooser_title("es", &42), "Preajustes (42)");
    }
}

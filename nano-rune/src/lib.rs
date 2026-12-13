pub mod app_state;
pub mod assets;
pub mod bridge;
pub mod chain_layout;
pub mod embed_ffi;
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
    // Key Learn capture when armed in MIDI & Automation modal
    if !s.client.ext.automation.key_learn_slot_id.is_empty() {
        if ev.key == Key::Escape {
            s.proto.send("armKeyLearn", serde_json::json!({ "slotId": "" }));
            s.client.ext.automation.key_learn_slot_id.clear();
            return true;
        }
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
        if !key_name.is_empty() {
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

    match &ev.key {
        Key::Escape => {
            s.close_all_popovers();
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t.eq_ignore_ascii_case("z") => {
            if ev.mods.shift {
                s.redo_chain();
            } else {
                s.undo_chain();
            }
            true
        }
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && t.eq_ignore_ascii_case("y") => {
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
        _ => false,
    }
}

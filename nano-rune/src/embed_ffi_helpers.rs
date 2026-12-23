//! Pure helpers for `embed_ffi`: panic boundary logging, telemetry-aware inbox eviction,
//! and Win32/JUCE virtual-key + modifier decoding.

use rune::{Key, Mods};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(super) const MAX_INBOX_MESSAGES: usize = 4096;

fn panic_payload_text(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "non-string panic payload"
    }
}

pub(super) fn catch_ffi<R>(op: &str, default: R, f: impl FnOnce() -> R) -> R {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(payload) => {
            eprintln!("[nano-rune-embed] panic in {op}: {}", panic_payload_text(&*payload));
            default
        }
    }
}

/// Returns true for high-frequency telemetry packets that are safe to drop first if the embedded
/// inbox backs up (e.g., while a DAW hides the plugin window without destroying the editor).
fn is_droppable_telemetry(msg: &str) -> bool {
    const TELEMETRY_TYPES: &[&str] = &[
        "levels",
        "dspPerformance",
        "tunerUpdate",
        "signalAnalyzer",
        "midiLog",
        "looperState",
        "practiceToolPosition",
    ];
    TELEMETRY_TYPES
        .iter()
        .any(|t| msg.contains(&format!("\"type\":\"{t}\"")) || msg.contains(&format!("\"type\": \"{t}\"")))
}

pub(super) fn push_inbox_message(q: &mut VecDeque<String>, msg: String, cap: usize) {
    if cap == 0 {
        return;
    }

    if q.len() >= cap {
        if let Some(idx) = q.iter().position(|m| is_droppable_telemetry(m)) {
            q.remove(idx);
        } else if is_droppable_telemetry(&msg) {
            return;
        } else {
            q.pop_front();
        }
    }

    q.push_back(msg);
}

/// Bits: 1 = Shift, 2 = Ctrl, 4 = Alt (Option), 8 = the Windows key, or Command on macOS.
#[inline]
pub(super) fn decode_mods(bits: u8) -> Mods {
    let shift = (bits & 1) != 0;
    let ctrl = (bits & 2) != 0;
    let alt = (bits & 4) != 0;
    let win = (bits & 8) != 0;
    // On Windows/Linux, AltGr arrives as Ctrl+Alt; never treat it as a Cmd/Ctrl shortcut.
    let alt_gr = cfg!(not(target_os = "macos")) && ctrl && alt;
    Mods {
        shift,
        ctrl,
        alt,
        logo: win,
        // The modifier of most shortcuts: Command on macOS, Ctrl elsewhere (excluding AltGr).
        cmd: win || (ctrl && !alt_gr && cfg!(not(target_os = "macos"))),
    }
}

pub(super) fn map_vk_to_key(vk: u32, mods: Mods, is_key_up: bool) -> Option<Key> {
    // With Option alone a Mac key types a character, which comes through `rune_ui_char`.
    // On Windows/Linux, Ctrl+Alt is AltGr and also types a character via `rune_ui_char`.
    let mac = cfg!(target_os = "macos");
    let alt_gr = !mac && mods.ctrl && mods.alt;
    let shortcut = (!alt_gr && mods.ctrl) || (mac && mods.cmd);
    let allow_printable = is_key_up || shortcut || (!alt_gr && mods.alt && !mac);

    match vk {
        0x08 => Some(Key::Backspace),
        0x09 => Some(Key::Tab),
        0x0D => Some(Key::Enter),
        0x1B => Some(Key::Escape),
        0x21 => Some(Key::PageUp),
        0x22 => Some(Key::PageDown),
        0x23 => Some(Key::End),
        0x24 => Some(Key::Home),
        0x25 => Some(Key::Left),
        0x26 => Some(Key::Up),
        0x27 => Some(Key::Right),
        0x28 => Some(Key::Down),
        0x2E => Some(Key::Delete),
        // Function keys F1..F12 (needed for F2 scene/node rename & Automation Key Learn)
        0x70..=0x7B => Some(Key::Function((vk - 0x6F) as u8)),
        // Numpad +/- for zoom shortcuts when Ctrl is held
        0x6B if shortcut => Some(Key::Text("+".to_string())),
        0x6D if shortcut => Some(Key::Text("-".to_string())),
        // Printable keys on Ctrl/Alt chords (WM_KEYDOWN) AND on WM_KEYUP (so WM_CHAR presses release cleanly)
        0x20 if allow_printable => Some(Key::Text(" ".to_string())),
        0x30..=0x39 if allow_printable => Some(Key::Text(((vk as u8) as char).to_string())),
        0x41..=0x5A if allow_printable => {
            let ch = ((vk as u8) as char).to_ascii_lowercase();
            Some(Key::Text(ch.to_string()))
        }
        0xBA if allow_printable => Some(Key::Text(";".to_string())),
        0xBB if allow_printable => Some(Key::Text("=".to_string())),
        0xBC if allow_printable => Some(Key::Text(",".to_string())),
        0xBD if allow_printable => Some(Key::Text("-".to_string())),
        0xBE if allow_printable => Some(Key::Text(".".to_string())),
        0xBF if allow_printable => Some(Key::Text("/".to_string())),
        0xC0 if allow_printable => Some(Key::Text("`".to_string())),
        0xDB if allow_printable => Some(Key::Text("[".to_string())),
        0xDC if allow_printable => Some(Key::Text("\\".to_string())),
        0xDD if allow_printable => Some(Key::Text("]".to_string())),
        0xDE if allow_printable => Some(Key::Text("'".to_string())),
        _ => None,
    }
}

/// Files the host saw dropped, and where, in physical pixels.
#[derive(Debug, PartialEq)]
pub(super) struct DroppedFiles {
    pub paths: Vec<std::path::PathBuf>,
    pub at: (f32, f32),
}

/// Reads a `runeFilesDropped` message that says where the files fell. One that does not is left to
/// the ordinary messages.
pub(super) fn placed_file_drop(message: &str) -> Option<DroppedFiles> {
    if !message.contains("runeFilesDropped") {
        return None;
    }

    let m: serde_json::Value = serde_json::from_str(message).ok()?;
    let at = (m.get("x")?.as_f64()? as f32, m.get("y")?.as_f64()? as f32);

    if m.get("type")?.as_str()? != "runeFilesDropped" {
        return None;
    }

    let paths: Vec<_> = m
        .get("paths")?
        .as_array()?
        .iter()
        .filter_map(|p| p.as_str().filter(|p| !p.is_empty()).map(std::path::PathBuf::from))
        .collect();
    (!paths.is_empty()).then_some(DroppedFiles { paths, at })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_evicts_telemetry_before_state_sync() {
        let mut q = VecDeque::new();
        push_inbox_message(&mut q, r#"{"type":"state","v":1}"#.into(), 3);
        push_inbox_message(&mut q, r#"{"type":"levels","peak":-10}"#.into(), 3);
        push_inbox_message(&mut q, r#"{"type":"presetList","items":[]}"#.into(), 3);
        push_inbox_message(&mut q, r#"{"type":"presetSaved","id":"p1"}"#.into(), 3);

        assert_eq!(q.len(), 3);
        assert!(q.iter().any(|m| m.contains("\"type\":\"state\"")));
        assert!(q.iter().any(|m| m.contains("\"type\":\"presetList\"")));
        assert!(q.iter().any(|m| m.contains("\"type\":\"presetSaved\"")));
        assert!(!q.iter().any(|m| m.contains("\"type\":\"levels\"")));
    }

    #[test]
    fn inbox_drops_incoming_telemetry_when_full_of_state_messages() {
        let mut q = VecDeque::new();
        push_inbox_message(&mut q, r#"{"type":"state","v":1}"#.into(), 2);
        push_inbox_message(&mut q, r#"{"type":"presetList"}"#.into(), 2);
        push_inbox_message(&mut q, r#"{"type":"tunerUpdate","hz":440.0}"#.into(), 2);

        assert_eq!(q.len(), 2);
        assert!(q[0].contains("\"type\":\"state\""));
        assert!(q[1].contains("\"type\":\"presetList\""));
    }

    #[test]
    fn catch_ffi_returns_default_on_panic() {
        let v = catch_ffi("test_op", 42, || panic!("boom"));
        assert_eq!(v, 42);
    }

    #[test]
    fn a_file_drop_keeps_the_place_it_was_given() {
        let placed = r#"{"type":"runeFilesDropped","paths":["C:/a.nam",""],"x":120.5,"y":44}"#;
        let drop = placed_file_drop(placed).expect("a placed drop");
        assert_eq!(drop.paths, [std::path::PathBuf::from("C:/a.nam")]);
        assert_eq!(drop.at, (120.5, 44.0));

        // Without a place, or from another message, it goes the ordinary way.
        assert_eq!(
            placed_file_drop(r#"{"type":"runeFilesDropped","paths":["C:/a.nam"]}"#),
            None
        );
        assert_eq!(placed_file_drop(r#"{"type":"state","name":"runeFilesDropped"}"#), None);
    }
}

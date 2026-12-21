pub mod app_config;
pub mod app_state;
pub mod assets;
pub mod blend_mix;
pub mod bridge;
pub mod chain_layout;
pub mod i18n;
pub mod strings_en;
// The JUCE-embedding C ABI (a desktop editor inside the plugin window). Not on iOS, which runs the
// UI as its own app.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub mod embed_ffi;
pub mod layouts;
pub mod live_levels;
#[cfg(test)]
mod logic_cases;
pub mod model;
pub mod model_ext;
pub mod name_order;
pub mod practice_projects;
pub mod protocol;
pub mod protocol_ext;
pub mod rehearsal;
pub mod saved_filters;
pub mod signal_flow;
pub mod small_alloc;
pub mod text_field;
pub mod theme;
pub mod ui;
pub mod ui_shared;

use app_state::AppState;
use rune::{Key, KeyEvent, Tx, WakeKey, Waker};

/// The wake `poll_app` re-arms every time it runs.
const POLL_WAKE: WakeKey = WakeKey::new(1);

pub fn setup_app(s: &mut AppState, waker: Waker) {
    s.assets.set_waker(waker.clone());

    if let Some(b) = &mut s.proto.bridge {
        b.set_waker(waker);
    }

    s.proto.send("uiVisibility", serde_json::json!({ "visible": true }));
}

/// Runs when the engine sends something, on input, and at the latest `poll_interval` after the
/// last time: frames are drawn on demand, so nothing else would run the app's own timers (toasts,
/// lease renewals, delayed saves) while the engine is quiet.
pub fn poll_app(s: &mut AppState, _now: f64, tx: &mut Tx) -> bool {
    // A page being rehearsed isn't open: polling would load its feeds and save it as the last one.
    if s.rehearsal.running() {
        tx.wake_after_key(POLL_WAKE, s.poll_interval());
        return false;
    }

    s.text_focused = tx.text_focused();
    let repaint = s.poll_engine();

    #[cfg(target_os = "ios")]
    if s.rehearsal_due(repaint) {
        tx.rehearse::<AppState>(
            |s| s.page = s.rehearsal.enter(s.page),
            |s| s.page = s.rehearsal.leave(s.page),
        );
    }

    tx.wake_after_key(POLL_WAKE, s.poll_interval());
    repaint
}

/// The key a Ctrl/Cmd chord was typed with, lowercased. The standalone window sends chords as
/// `Key::Command(c)`; the JUCE-embedded host sends `Key::Text` with Ctrl held. Both are accepted.
fn chord_char(ev: &KeyEvent) -> Option<char> {
    match &ev.key {
        Key::Command(c) => Some(c.to_ascii_lowercase()),
        Key::Text(t) if (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt => {
            let mut it = t.chars();

            match (it.next(), it.next()) {
                (Some(c), None) if c != ' ' => Some(c.to_ascii_lowercase()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether `ev` is function key `n` (the window sends `Function(n)`, the embedded host "F<n>").
fn is_function_key(ev: &KeyEvent, n: u8) -> bool {
    match &ev.key {
        Key::Function(f) => *f == n,
        Key::Text(t) => t.len() >= 2 && t.starts_with('F') && t[1..].parse::<u8>().ok() == Some(n),
        _ => false,
    }
}

/// Compares two key names as the engine does (NormalizeMappedKey): single characters ignore case.
fn same_mapped_key(a: &str, b: &str) -> bool {
    if a.chars().count() == 1 && b.chars().count() == 1 {
        a.to_lowercase() == b.to_lowercase()
    } else {
        a == b
    }
}

/// Whether Rune has a use for a key press, so that the host can have the rest: the menu's
/// shortcuts on a Mac (Cmd+Q, Cmd+H, Cmd+W, Cmd+`) and, in a plugin, Space for the DAW's
/// transport. The embedded host asks before it sends the key, as Rune only handles it on its next
/// frame.
pub fn takes_key(s: &AppState, ev: &KeyEvent) -> bool {
    let typing = s.text_focused || s.has_active_text_input();

    if let Some(c) = chord_char(ev) {
        // Rune's own shortcuts (`on_key_app`) and text-field editing chords only while an input
        // actually has keyboard focus — never swallow host shortcuts (Cmd+Q, Cmd+W, Cmd+H, Cmd+`).
        return matches!(c, 'k' | 'o' | ',' | 's' | 'z' | 'y' | '=' | '+' | '-' | '0')
            || (s.text_focused && matches!(c, 'a' | 'c' | 'v' | 'x'));
    }

    let space = matches!(&ev.key, Key::Text(t) if t == " ") && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd;

    if space && !s.client.ext.environment.standalone {
        return typing || s.dropdown.is_some() || s.metronome_modal_open;
    }

    true
}

pub fn on_key_app(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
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

    // Key Learn capture when armed in MIDI & Automation modal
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

    // Keyboard navigation when a shared dropdown menu is open.
    if s.dropdown.is_some() {
        match &ev.key {
            Key::Escape => {
                s.dropdown = None;
                return true;
            }
            Key::Down => {
                if let Some(dd) = &mut s.dropdown {
                    dd.move_highlight(1);

                    if let Some(idx) = dd.highlighted {
                        tx.scroll_into_view(&format!("dd/{}/{idx}", dd.key));
                    }
                }

                return true;
            }
            Key::Up => {
                if let Some(dd) = &mut s.dropdown {
                    dd.move_highlight(-1);

                    if let Some(idx) = dd.highlighted {
                        tx.scroll_into_view(&format!("dd/{}/{idx}", dd.key));
                    }
                }

                return true;
            }
            Key::Home => {
                if let Some(dd) = &mut s.dropdown {
                    dd.jump_first();

                    if let Some(idx) = dd.highlighted {
                        tx.scroll_into_view(&format!("dd/{}/{idx}", dd.key));
                    }
                }

                return true;
            }
            Key::End => {
                if let Some(dd) = &mut s.dropdown {
                    dd.jump_last();

                    if let Some(idx) = dd.highlighted {
                        tx.scroll_into_view(&format!("dd/{}/{idx}", dd.key));
                    }
                }

                return true;
            }
            Key::Enter => {
                if let Some(dd) = s.dropdown.take() {
                    if let Some(idx) = dd.highlighted {
                        (dd.on_pick)(s, idx);
                    }
                }

                return true;
            }
            Key::Text(t) if !ev.mods.ctrl && !ev.mods.alt && !ev.mods.cmd && t.chars().count() == 1 => {
                if let Some(ch) = t.chars().next() {
                    if ch == ' ' {
                        if let Some(dd) = s.dropdown.take() {
                            if let Some(idx) = dd.highlighted {
                                (dd.on_pick)(s, idx);
                            }
                        }

                        return true;
                    }

                    if ch.is_alphanumeric() {
                        if let Some(dd) = &mut s.dropdown {
                            if dd.jump_typeahead(ch) {
                                if let Some(idx) = dd.highlighted {
                                    tx.scroll_into_view(&format!("dd/{}/{idx}", dd.key));
                                }
                            }
                        }

                        return true;
                    }
                }
            }
            _ => {}
        }
    }

    // Command Palette Up/Down/Enter keyboard navigation
    if s.command_palette_open {
        match &ev.key {
            Key::Down => {
                ui::shell::move_command_palette_selection(s, 1, tx);
                return true;
            }
            Key::Up => {
                ui::shell::move_command_palette_selection(s, -1, tx);
                return true;
            }
            Key::Enter => {
                ui::shell::execute_selected_command_palette_item(s);
                return true;
            }
            _ => {}
        }
    }

    // FX Library Enter picks first matching effect
    if s.effect_picker.is_some() && ev.key == Key::Enter {
        if ui::chain::pick_first_effect_picker_item(s) {
            return true;
        }
    }

    match &ev.key {
        Key::Escape => {
            // An open dropdown list or the Scale Guide setup closes first, leaving the modal under it.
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

            if s.tuner_ref_editing {
                s.tuner_ref_editing = false;
                return true;
            }

            if s.metronome_bpm_editing {
                s.metronome_bpm_editing = false;
                return true;
            }

            if s.setlist_bank_editor_open() {
                s.setlist_editing_bank = None;
                return true;
            }

            if s.confirm_modal.is_some() {
                s.confirm_modal = None;
                return true;
            }

            if s.midi_add_target_open {
                s.midi_add_target_open = false;
                return true;
            }

            if s.save_preset_folder_open {
                s.save_preset_folder_open = false;
                return true;
            }

            if s.input_levelling_modal_open {
                s.input_levelling_modal_open = false;
                s.proto.send("stopInputLevellingTraining", serde_json::json!({}));
                return true;
            }

            if s.looper_projects_open {
                s.looper_projects_open = false;
                return true;
            }

            if s.looper_options_open {
                s.looper_options_open = false;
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

            // One layer at a time: a menu opened from a modal closes, leaving the modal.
            if s.close_top_layer() {
                return true;
            }

            if s.page == model::Page::Jam && s.jam_section == 4 {
                let has_loop = s.client.ext.practice.looping || s.client.ext.practice.active_loop_idx.is_some();

                if has_loop {
                    s.client.ext.practice.active_loop_idx = None;
                    s.client.ext.practice.looping = false;
                    s.proto.practice_cmd("setPracticeToolLoopRegion", serde_json::json!({}));
                    s.proto
                        .practice_cmd("setPracticeToolLooping", serde_json::json!({ "enabled": false }));
                    return true;
                }
            }

            if s.page == model::Page::Tones && s.tones_tab == 2 && s.client.ext.t3k_selected_tone.is_some() {
                s.client.ext.t3k_selected_tone = None;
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
                s.command_palette_query = crate::text_field::TextEdit::new("");
                s.command_palette_selected = 0;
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
            let next = (s.client.zoom + 0.1).min(ui_shared::ZOOM_MAX);
            s.proto.set_ui_zoom(&mut s.client, next);
            true
        }
        _ if chord_char(ev) == Some('-') => {
            let next = (s.client.zoom - 0.1).max(ui_shared::ZOOM_MIN);
            s.proto.set_ui_zoom(&mut s.client, next);
            true
        }
        _ if chord_char(ev) == Some('0') => {
            s.proto.set_ui_zoom(&mut s.client, ui_shared::ZOOM_DEFAULT);
            true
        }
        // Space taps the tempo while the metronome is open (as the WebView), if it can be edited.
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
        // Practice Tool shortcuts (matching practiceTool/workspace.ts):
        // Space = play/pause (standalone), R = jump back, [ / ] = speed ±5%.
        Key::Text(t)
            if !in_text
                && !ev.mods.ctrl
                && !ev.mods.alt
                && !ev.mods.cmd
                && s.page == model::Page::Jam
                && s.jam_section == 4
                && !s.is_heavy_modal_open() =>
        {
            let has_track = !s.client.ext.practice.file_path.is_empty();

            match t.as_str() {
                " " if s.client.ext.environment.standalone && has_track => {
                    let action = if s.client.ext.practice.transport == "playing" {
                        "pause"
                    } else {
                        "play"
                    };
                    s.proto
                        .practice_cmd("setPracticeToolTransport", serde_json::json!({ "action": action }));
                    true
                }
                "r" | "R" if has_track => {
                    let pt = &s.client.ext.practice;
                    let target = if pt.looping && pt.loop_end_sec > pt.loop_start_sec {
                        pt.loop_start_sec
                    } else {
                        (pt.position_sec - 5.0).max(0.0)
                    };
                    s.client.ext.practice.position_sec = target;
                    s.proto
                        .practice_cmd("seekPracticeToolFile", serde_json::json!({ "seconds": target }));
                    true
                }
                "[" | "]" if has_track => {
                    let delta = if t == "[" { -0.05 } else { 0.05 };
                    let next = ((s.client.ext.practice.speed + delta) * 100.0).round() / 100.0;
                    let clamped = next.clamp(ui_shared::PRACTICE_SPEED.min, ui_shared::PRACTICE_SPEED.max);
                    s.client.ext.practice.speed = clamped;
                    s.proto
                        .practice_cmd("setPracticeToolSpeed", serde_json::json!({ "ratio": clamped }));
                    true
                }
                _ => false,
            }
        }
        // Play-page ergonomic shortcuts: Space = bypass selected node, Delete = remove node / collapse split, F2 = rename.
        // In a plugin Space is the DAW's transport (`takes_key`).
        Key::Text(t)
            if !in_text
                && !ev.mods.ctrl
                && !ev.mods.alt
                && !ev.mods.cmd
                && t == " "
                && s.client.ext.environment.standalone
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
            if !in_text && matches!(s.page, model::Page::Chain | model::Page::Effect) && !s.is_heavy_modal_open() =>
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
        // Alt+Left / Alt+Right reorders the active scene left/right (matching WebView scene strip)
        Key::Left | Key::Right
            if !in_text
                && ev.mods.alt
                && !ev.mods.ctrl
                && !ev.mods.cmd
                && matches!(s.page, model::Page::Chain | model::Page::Effect)
                && !s.is_heavy_modal_open() =>
        {
            let target = s.client.active_preset.as_ref().and_then(|p| {
                if p.scenes.len() < 2 {
                    return None;
                }

                let cur_idx = p
                    .scenes
                    .iter()
                    .position(|sc| sc.id == s.client.active_scene_id)
                    .unwrap_or(0);
                let next_idx = if ev.key == Key::Left {
                    cur_idx.checked_sub(1)?
                } else {
                    let n = cur_idx + 1;

                    if n < p.scenes.len() {
                        n
                    } else {
                        return None;
                    }
                };
                Some((p.scenes[cur_idx].id.clone(), next_idx))
            });

            if let Some((sid, next_idx)) = target {
                s.proto.move_scene(&sid, next_idx);
                s.client.active_preset_dirty = true;
                return true;
            }

            false
        }
        // Shift+F2 renames the active scene; F2 renames the selected effect node
        _ if !in_text
            && is_function_key(ev, 2)
            && matches!(s.page, model::Page::Chain | model::Page::Effect)
            && !s.is_heavy_modal_open() =>
        {
            if ev.mods.shift {
                if let Some((sid, title)) = s.client.active_preset.as_ref().and_then(|p| {
                    p.scenes
                        .iter()
                        .find(|sc| sc.id == s.client.active_scene_id)
                        .or_else(|| p.scenes.first())
                        .map(|sc| (sc.id.clone(), sc.title.clone()))
                }) {
                    s.scene_rename_id = Some(sid.clone());
                    s.scene_rename_edit = crate::text_field::TextEdit::new(&title);
                    s.pending_focus_key = Some(format!("sc/ren-input/{sid}"));
                    tx.focus(format!("sc/ren-input/{sid}"), true);
                    return true;
                }
            }

            let nid = s.selected_node_id.clone();

            if !nid.is_empty() && nid != model::INPUT_NODE_ID && nid != model::OUTPUT_NODE_ID {
                let cur = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.find_node(&nid))
                    .map(|n| s.client.node_display_name(n))
                    .unwrap_or_default();
                s.effect_rename_node_id = Some(nid.clone());
                s.effect_rename_edit = crate::text_field::TextEdit::new(&cur);
                s.pending_focus_key = Some(format!("eff/ren-input/{nid}"));
                tx.focus(format!("eff/ren-input/{nid}"), true);
                return true;
            }

            false
        }
        _ => {
            // Forward mapped global keyboard automation shortcuts when no text input is active
            // Like the WebView: a chord is a shortcut and Space is transport, so neither goes, and
            // only a key some slot maps is passed on (and held back from the page).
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

            // Rune reports no auto-repeat flag, so a press of the same key within 80 ms of the
            // last one is taken as the OS repeating it (the engine ignores repeats for Trigger keys).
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
mod poll_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn polls_more_often_while_the_scale_guide_lights_notes() {
        let mut s = AppState::for_tests();
        s.poll_engine();
        assert_eq!(s.poll_interval(), Duration::from_millis(250));

        s.client.ext.scale_guide.playing = true;
        s.client.ext.scale_guide.play_notes = vec![crate::model_ext::ScaleGuideTimedNote {
            string: 0,
            fret: 3,
            start_ms: 0.0,
            length_ms: 200.0,
            step: 0,
            chord: -1,
        }];
        assert_eq!(s.poll_interval(), Duration::from_millis(33));
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;
    use rune::Mods;

    fn ev(key: Key, ctrl: bool) -> KeyEvent {
        KeyEvent {
            key,
            mods: Mods {
                ctrl,
                cmd: ctrl,
                ..Mods::default()
            },
        }
    }

    #[test]
    fn chords_come_from_the_window_and_the_embedded_host() {
        // The window sends Command('k'); the JUCE editor sends Text("k") with Ctrl held.
        assert_eq!(chord_char(&ev(Key::Command('K'), true)), Some('k'));
        assert_eq!(chord_char(&ev(Key::Text("k".into()), true)), Some('k'));
        assert_eq!(chord_char(&ev(Key::Text("k".into()), false)), None);
        assert_eq!(chord_char(&ev(Key::Text(" ".into()), true)), None);
        assert_eq!(chord_char(&ev(Key::Text("ab".into()), true)), None);
    }

    #[test]
    fn function_keys_from_either_host() {
        assert!(is_function_key(&ev(Key::Function(2), false), 2));
        assert!(is_function_key(&ev(Key::Text("F2".into()), false), 2));
        assert!(!is_function_key(&ev(Key::Text("F12".into()), false), 2));
        assert!(!is_function_key(&ev(Key::Text("f".into()), false), 2));
    }

    #[test]
    fn the_host_keeps_the_keys_rune_has_no_use_for() {
        let mut s = AppState::for_tests();
        let chord = |c: &str| ev(Key::Text(c.into()), true);
        let space = KeyEvent {
            key: Key::Text(" ".into()),
            mods: Mods::default(),
        };

        // The menu's shortcuts go to the host; Rune's own shortcuts stay.
        for c in ["q", "h", "w", "`", "m"] {
            assert!(!takes_key(&s, &chord(c)), "{c}");
        }

        for c in ["k", "o", "s", "z", "0"] {
            assert!(takes_key(&s, &chord(c)), "{c}");
        }

        // Text-editing chords (a, c, v, x) stay only while a text input is focused, and host
        // window/app shortcuts (Cmd+Q/W/H/M/`) still pass through even with modals or inputs open.
        for c in ["a", "c", "v", "x"] {
            assert!(!takes_key(&s, &chord(c)), "{c}");
        }

        assert!(takes_key(&s, &ev(Key::Escape, false)));
        // In a plugin Space is the DAW's, unless something open here uses it.
        s.client.ext.environment.standalone = false;
        assert!(!takes_key(&s, &space));
        s.text_focused = true;
        assert!(takes_key(&s, &space));
        assert!(takes_key(&s, &chord("c")));
        assert!(takes_key(&s, &chord("v")));
        assert!(!takes_key(&s, &chord("q")));
        s.text_focused = false;
        s.save_preset_modal_open = true;
        assert!(!takes_key(&s, &chord("q")));
        s.save_preset_modal_open = false;
        s.metronome_modal_open = true;
        assert!(takes_key(&s, &space));
        s.metronome_modal_open = false;
        s.client.ext.environment.standalone = true;
        assert!(takes_key(&s, &space));

        // AltGr (Ctrl+Alt) must never be treated as a Ctrl/Cmd shortcut chord.
        let alt_gr_q = KeyEvent {
            key: Key::Text("q".into()),
            mods: Mods {
                ctrl: true,
                alt: true,
                ..Mods::default()
            },
        };
        assert!(chord_char(&alt_gr_q).is_none());
    }

    #[test]
    fn escape_closes_the_top_layer_only() {
        let mut s = AppState::for_tests();
        s.preset_chooser_open = true;
        s.effect_presets_menu_open = true;
        s.bpm_popover_open = true;
        assert!(s.close_top_layer());
        assert!(!s.effect_presets_menu_open && s.bpm_popover_open && s.preset_chooser_open);
        assert!(s.close_top_layer());
        assert!(!s.bpm_popover_open && s.preset_chooser_open);
        assert!(s.close_top_layer());
        assert!(!s.close_top_layer());
    }

    #[test]
    fn mapped_keys_ignore_case_for_single_characters_only() {
        assert!(same_mapped_key("a", "A"));
        assert!(!same_mapped_key("F2", "f2"));
        assert!(same_mapped_key("ArrowUp", "ArrowUp"));
    }

    #[test]
    fn play_actions_land_without_fade_and_chooser_stays_open() {
        use rune::{Env, Runtime};

        let element_by_key = |rt: &Runtime<AppState>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("expected element with key {key:?}"))
        };
        let assert_no_exiting = |rt: &Runtime<AppState>, ctx: &str| {
            let exiting: Vec<_> = rt
                .elements()
                .into_iter()
                .filter(|e| e.exiting)
                .map(|e| e.path)
                .collect();
            assert!(exiting.is_empty(), "{ctx}: unexpected exiting elements: {exiting:?}");
        };

        let mut s = AppState::for_ui_tests();
        s.viewport = [1280.0, 820.0];
        let mut rt = Runtime::new(s, ui::shell::view, (1280.0, 820.0), Env::new(true, 1.0));
        rt.frame(0.0);
        // Second frame settles initial on_layout viewport sync.
        rt.frame(1.0 / 60.0);

        // 1. Selecting another effect node in split Play view activates on pointer_down with no fade.
        let other_node = rt
            .state
            .client
            .active_preset
            .as_ref()
            .unwrap()
            .graph
            .nodes
            .iter()
            .find(|n| {
                n.id != crate::model::INPUT_NODE_ID
                    && n.id != crate::model::OUTPUT_NODE_ID
                    && n.id != rt.state.selected_node_id
            })
            .expect("demo preset has at least two effect nodes")
            .id
            .clone();
        let node_key = format!("node/{other_node}");
        let (nx, ny) = rt.find(&node_key).expect("chain node card laid out");
        rt.pointer_down(nx, ny);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.selected_node_id, other_node, "selects on mouse down");
        let shell = element_by_key(&rt, &format!("effect-shell/{other_node}"));
        assert_eq!(shell.opacity, 1.0, "new effect panel mounts at full opacity");
        assert_eq!(shell.rect, shell.target, "new effect panel lands at target rect");
        assert_no_exiting(&rt, "after switching selected effect");
        rt.pointer_up(nx, ny);
        rt.frame(1.0 / 60.0);

        // 2. Opening the preset chooser lands immediately, clicking a row keeps it open, and closing lands immediately.
        rt.click("preset/pill");
        assert!(rt.state.preset_chooser_open);
        let card = element_by_key(&rt, "preset-chooser/card");
        assert_eq!(card.opacity, 1.0, "preset chooser opens at full opacity");
        assert_eq!(card.rect, card.target, "preset chooser opens at target rect");
        assert_no_exiting(&rt, "after opening preset chooser");

        let target_preset = rt
            .state
            .client
            .preset_list
            .iter()
            .find(|p| p.id != rt.state.client.active_preset_id)
            .expect("demo preset list has another preset")
            .id
            .clone();
        rt.click(&format!("pc/row/{target_preset}"));
        assert!(rt.state.preset_chooser_open, "chooser stays open while auditioning");
        assert_eq!(rt.state.client.loading_preset_id, target_preset);
        assert_no_exiting(&rt, "after selecting a preset row");

        rt.click("pc/close");
        assert!(!rt.state.preset_chooser_open);
        assert!(rt.find("preset-chooser/card").is_none());
        assert_no_exiting(&rt, "after closing preset chooser");

        // 3. Opening and closing the tuner lands immediately; pitch updates move the live puck.
        rt.click("ft/tuner");
        assert!(rt.state.tuner_modal_open);
        let puck = element_by_key(&rt, "tuner/puck");
        assert_eq!(puck.opacity, 1.0, "tuner opens at full opacity");
        assert_no_exiting(&rt, "after opening tuner");

        rt.click("tuner/close");
        assert!(!rt.state.tuner_modal_open);
        assert!(rt.find("tuner/puck").is_none());
        assert_no_exiting(&rt, "after closing tuner");

        // 4. With ui.transitionAnimations turned on, overlays fade in and out again.
        rt.state.client.ext.app_settings.insert(
            crate::app_config::UI_TRANSITION_ANIMATIONS.to_string(),
            serde_json::json!(true),
        );
        rt.click("preset/pill");
        let fading_in = element_by_key(&rt, "preset-chooser/card");
        assert!(
            fading_in.opacity < 1.0,
            "transition animations on: chooser fades in (opacity={})",
            fading_in.opacity
        );
        rt.click("pc/close");
        assert!(
            rt.elements().iter().any(|e| e.exiting),
            "transition animations on: closing chooser plays exit fade"
        );
    }

    #[test]
    fn practice_tool_keyboard_shortcuts_control_speed_seek_and_loop() {
        let mut s = AppState::for_ui_tests();
        s.page = model::Page::Jam;
        s.jam_section = 4;
        s.client.ext.practice.file_path = "track.wav".to_string();
        s.client.ext.practice.duration_sec = 60.0;
        s.client.ext.practice.position_sec = 12.0;
        s.client.ext.practice.speed = 1.0;
        s.client.ext.practice.looping = true;
        s.client.ext.practice.loop_start_sec = 4.0;
        s.client.ext.practice.loop_end_sec = 16.0;
        s.client.ext.practice.active_loop_idx = Some(0);

        let mut tx = Tx::default();
        assert!(on_key_app(&mut s, &ev(Key::Text("[".into()), false), &mut tx));
        assert!((s.client.ext.practice.speed - 0.95).abs() < 1e-6);

        assert!(on_key_app(&mut s, &ev(Key::Text("]".into()), false), &mut tx));
        assert!((s.client.ext.practice.speed - 1.0).abs() < 1e-6);

        assert!(on_key_app(&mut s, &ev(Key::Text("r".into()), false), &mut tx));
        assert!((s.client.ext.practice.position_sec - 4.0).abs() < 1e-6);

        assert!(on_key_app(&mut s, &ev(Key::Escape, false), &mut tx));
        assert!(!s.client.ext.practice.looping);
        assert!(s.client.ext.practice.active_loop_idx.is_none());

        // Without an active loop, R jumps back 5 seconds (clamped to 0).
        s.client.ext.practice.position_sec = 12.0;
        assert!(on_key_app(&mut s, &ev(Key::Text("R".into()), false), &mut tx));
        assert!((s.client.ext.practice.position_sec - 7.0).abs() < 1e-6);
    }
}

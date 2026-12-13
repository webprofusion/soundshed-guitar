mod app_state;
mod assets;
mod bridge;
mod chain_layout;
mod model;
mod protocol;
mod theme;
mod ui;

use app_state::AppState;
use assets::EMBEDDED_FONTS;
use model::DensityMode;
use rune::{AppSpec, Key, KeyEvent, Tx, Waker};

fn setup(s: &mut AppState, waker: Waker) {
    s.assets.set_waker(waker.clone());
    if let Some(b) = &mut s.proto.bridge {
        b.set_waker(waker);
    }
}

fn poll(s: &mut AppState, _now: f64, _tx: &mut Tx) -> bool {
    s.poll_engine()
}

fn on_key(s: &mut AppState, ev: &KeyEvent, _tx: &mut Tx) -> bool {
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
        _ => false,
    }
}

fn main() {
    rune::run(AppSpec::<AppState> {
        title: "Soundshed Nano (Rune)",
        size: (1280.0, 820.0),
        min_size: Some((640.0, 420.0)),
        init: AppState::new,
        view: ui::shell::view,
        fonts: EMBEDDED_FONTS,
        families: ("Inter", "ui-monospace"),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        scenes: &[
            ("dark-wide", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Full;
            }),
            ("dark-compact", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Compact;
            }),
            ("studio-1973", |s| {
                s.client.theme = "studio-1973".to_string();
                s.client.density = DensityMode::Full;
            }),
            ("light", |s| {
                s.client.theme = "light".to_string();
                s.client.density = DensityMode::Full;
            }),
            ("studio-2003", |s| {
                s.client.theme = "studio-2003".to_string();
                s.client.density = DensityMode::Full;
            }),
            ("theme-flyout", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Full;
                s.theme_flyout_open = true;
            }),
            ("fx-picker", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Full;
                s.effect_picker = Some(model::PickerTarget::AppendEnd);
            }),
            ("eq-view", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Full;
                // Ensure a Parametric EQ node is present and selected so the interactive EQ plot renders
                let existing = s.client.active_preset.as_ref().and_then(|p| {
                    p.graph
                        .nodes
                        .iter()
                        .find(|n| n.node_type.eq_ignore_ascii_case(model::GUID_PARAMETRIC_EQ))
                        .map(|n| n.id.clone())
                });
                if let Some(id) = existing {
                    s.selected_node_id = id;
                } else {
                    s.proto.add_node_end(&mut s.client, model::GUID_PARAMETRIC_EQ);
                    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(600);
                    while std::time::Instant::now() < deadline {
                        s.poll_engine();
                        if let Some(id) = s.client.active_preset.as_ref().and_then(|p| {
                            p.graph
                                .nodes
                                .iter()
                                .find(|n| n.node_type.eq_ignore_ascii_case(model::GUID_PARAMETRIC_EQ))
                                .map(|n| n.id.clone())
                        }) {
                            s.selected_node_id = id;
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(15));
                    }
                }
                s.request_response_if_needed();
            }),
            ("preset-chooser", |s| {
                s.client.theme = "dark".to_string();
                s.client.density = DensityMode::Full;
                s.preset_chooser_open = true;
            }),
        ],
    });
}

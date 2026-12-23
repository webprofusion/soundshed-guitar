//! `uiSettings` as the web UI keeps it.

use super::parsers::apply_ui_settings_obj;
use super::*;

fn report(state: &mut ClientState, ui: Value) {
    apply_ui_settings_obj(ui.as_object().unwrap(), state);
}

#[test]
fn the_web_uis_top_level_keys_are_shown_and_no_private_ones() {
    let mut state = ClientState::default();
    assert!(state.ext.ui_settings.signal_path_wrap_compact && !state.ext.ui_settings.signal_path_wrap);
    report(
        &mut state,
        json!({
            "zoom": 1.25, "native": { "zoom": 0.75 }, "controlBarCollapsed": true,
            "signalPathCollapsed": true, "signalPathHeight": 48, "signalPathWrap": true,
            "signalPathWrapCompact": false,
        }),
    );
    let ui = state.ext.ui_settings.clone();
    assert_eq!(state.zoom, 1.25);
    assert!(ui.control_bar_collapsed && ui.signal_path_collapsed && ui.chain_tiles());
    assert!(ui.signal_path_wrap && !ui.signal_path_wrap_compact);

    report(
        &mut state,
        json!({ "native": { "zoom": 0.75 }, "signalPathHeight": 96 }),
    );
    assert_eq!(state.zoom, 1.25);
    assert!(!state.ext.ui_settings.chain_tiles());
}

#[test]
fn a_report_from_before_a_change_does_not_undo_it() {
    let proto = ProtocolClient::new(None);
    let mut state = ClientState::default();
    proto.set_ui_zoom(&mut state, 1.1);
    proto.set_ui_setting(&mut state, "signalPathCollapsed", json!(true));

    report(&mut state, json!({ "zoom": 1.0, "signalPathCollapsed": false }));
    assert_eq!(state.zoom, 1.1);
    assert!(state.ext.ui_settings.signal_path_collapsed);

    // Once the engine has reported the change, its next word counts again.
    report(&mut state, json!({ "zoom": 1.1, "signalPathCollapsed": true }));
    report(&mut state, json!({ "zoom": 1.5, "signalPathCollapsed": false }));
    assert_eq!(state.zoom, 1.5);
    assert!(!state.ext.ui_settings.signal_path_collapsed);
}

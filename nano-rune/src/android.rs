//! The Android app (`nano-rune/android`). `dev.rune.RuneActivity` loads this library and calls `start`;
//! Rune then draws into the activity's surface. The engine is loaded by name, as a second library in
//! the same app (`bridge.rs`).

use crate::app_state::AppState;
use crate::assets::EMBEDDED_FONTS;
use crate::i18n::tr;
use crate::{on_key_app, poll_app, setup_app, ui};
use rune::AppSpec;

fn start() {
    rune::run(AppSpec::<AppState> {
        title: tr("app.soundshedNanoRune"),
        // The surface's own size replaces it.
        size: (800.0, 360.0),
        min_size: None,
        init: AppState::new,
        view: ui::shell::view,
        fonts: EMBEDDED_FONTS,
        families: ("Inter", "ui-monospace"),
        setup: Some(setup_app),
        poll: Some(poll_app),
        on_key: Some(on_key_app),
        scenes: &[],
    });
}

rune::android_main!(start);

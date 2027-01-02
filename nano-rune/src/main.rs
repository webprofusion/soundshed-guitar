mod scenes;

use rune::AppSpec;
use scenes::SCENES;
use soundshed_nano_rune_ui::app_state::AppState;
use soundshed_nano_rune_ui::assets::EMBEDDED_FONTS;
use soundshed_nano_rune_ui::i18n::tr;
use soundshed_nano_rune_ui::{on_key_app as on_key, poll_app as poll, setup_app as setup, ui};

#[cfg(target_os = "ios")]
#[global_allocator]
static ALLOC: soundshed_nano_rune_ui::small_alloc::SmallAlloc = soundshed_nano_rune_ui::small_alloc::SmallAlloc;

/// Parses `--size WxH` (or `--size=WxH`) from CLI args so Frame 1 renders with the actual
/// target viewport instead of flashing the default desktop layout on narrow windows.
fn initial_size_from_args() -> Option<[f32; 2]> {
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        let raw = if let Some(rest) = arg.strip_prefix("--size=") {
            Some(rest.to_string())
        } else if arg == "--size" {
            args.next()
        } else {
            None
        };

        if let Some(spec) = raw
            && let Some((w_str, h_str)) = spec.split_once(['x', 'X'])
            && let (Ok(w), Ok(h)) = (w_str.trim().parse::<f32>(), h_str.trim().parse::<f32>())
            && w >= 64.0
            && h >= 64.0
        {
            return Some([w, h]);
        }
    }

    None
}

fn init_standalone_state() -> AppState {
    let mut state = AppState::new();

    if let Some(sz) = initial_size_from_args() {
        state.open_at_size(sz);
    }

    state
}

fn main() {
    #[cfg(target_os = "ios")]
    soundshed_nano_rune_ui::small_alloc::SmallAlloc::cache_this_thread();
    #[cfg(feature = "old-ios")]
    rune::gpu::register_wgsl_compiler();
    rune::run(AppSpec::<AppState> {
        title: tr("app.soundshedNanoRune").into(),
        size: (1280.0, 820.0),
        min_size: Some((640.0, 420.0)),
        init: init_standalone_state,
        view: ui::shell::view,
        fonts: EMBEDDED_FONTS,
        families: ("Inter", "ui-monospace"),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        scenes: SCENES,
    });
}

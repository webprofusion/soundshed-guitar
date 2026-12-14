//! Compiled declarative UI (`generated::*`) + language-neutral `UiViewModel` + Rust Rune adapter.

pub mod adapter;
pub mod viewmodel;

/// Auto-generated at compile time from `nano-ssui/templates/**/*.ssui.xml` via `build.rs`.
pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/ui_gen/mod.rs"));
}

pub mod shell {
    use crate::app_state::AppState;
    use crate::ui::viewmodel::UiViewModel;
    use rune::{Cursor, Cx, El, HelpLook};

    /// Top-level Rune view entrypoint invoked by both the standalone window and the JUCE FFI host.
    pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
        let theme = s.theme();
        cx.zoom(s.client.zoom);
        cx.web_focus();
        cx.press_on_return();
        cx.focus_into_popovers();
        cx.tab_into_view();
        cx.focus_ring(2.0, 2.0, theme.accent());
        cx.press_cursor(Cursor::Pointer);
        cx.help_look(
            HelpLook::system(!theme.is_light())
                .fill(theme.modal_bg_raised())
                .ink(theme.modal_text())
                .ring(1.0, theme.border_medium())
                .radius(6.0)
                .padding(8.0, 5.0)
                .font(theme.ui_font(11.0, 500.0))
                .delay(0.45),
        );

        let vm = UiViewModel::from_state(s, &theme);
        super::generated::shell::shell_root(s, &vm, &theme).on_layout(|s: &mut AppState, r| {
            let (w, h) = (r[2], r[3]);
            if (s.viewport[0] - w).abs() > 1.0 || (s.viewport[1] - h).abs() > 1.0 {
                s.viewport = [w, h];
            }
        })
    }
}

pub mod tones {
    use crate::app_state::AppState;

    /// Returns the active library tag filter list for `AppState::poll_engine`.
    pub fn library_query_tags(_s: &AppState) -> Vec<String> {
        Vec::new()
    }
}

//! Tones → Library: the page of models and IRs, drawn by `ui::library`.

use rune::El;

use crate::app_state::AppState;
use crate::theme::Theme;

pub fn build_models_library_tab(s: &AppState, theme: &Theme) -> El {
    crate::ui::library::view::build_page(s, theme)
}

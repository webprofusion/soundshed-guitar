//! The section menus of Tones, Jam and Settings: a column beside the page in the wide layout, and
//! one line of tabs over it in the compact one, as on the WebView.

use rune::{El, Tx, col, el, row};

use crate::app_state::AppState;
use crate::theme::Theme;

/// `menu` over `page` or beside it, with a line between them.
pub fn with_menu(theme: &Theme, above: bool, menu: El, page: El) -> El {
    let page = col().grow(1.0).min_w(0.0).min_h(0.0).child(page);
    let line = el().fill(theme.border());
    let both = if above {
        col().child(menu).child(line.w_full().h(1.0)).child(page.w_full())
    } else {
        row().child(menu).child(line.w(1.0).h_full()).child(page.h_full())
    };
    both.w_full().grow(1.0).min_w(0.0).min_h(0.0)
}

/// One line of tabs, dragged sideways where they don't all fit. `open` is the open tab's key: the
/// strip comes up with that one in view.
pub fn tab_strip(key: &'static str, open: String, tabs: Vec<El>) -> El {
    let strip = row()
        .key(key)
        .w_full()
        .min_w(0.0)
        .gap(4.0)
        .center_y()
        .scroll_x()
        .scroll_edge_fade(18.0)
        .scroll_margin(18.0)
        .children(tabs);
    // Laid out for the first time whenever another tab opens, which brings that one into view. It
    // stands outside the strip, whose own scrolling would otherwise count as a move.
    let reveal = el()
        .key(format!("{key}/open/{open}"))
        .absolute(0.0, 0.0)
        .size(0.0, 0.0)
        .on_layout_tx(move |_: &mut AppState, _, tx: &mut Tx| {
            tx.live_only();
            tx.scroll_into_view_in(key, open.clone());
        });
    col().w_full().min_w(0.0).child(strip).child(reveal)
}

//! What every dialog, panel and menu over the app shares: keeping the keyboard, Escape, and the
//! title bar.

use rune::{El, Tx, el, row, text};

use crate::app_state::AppState;
use crate::i18n::tr;
use crate::theme::Theme;
use crate::ui::widgets::{ButtonLook, skinned_button};

/// The key of what holds the app and all that opens over it.
pub const APP: &str = "app";

/// Puts what is open over the app, where it keeps the keyboard and the pointer until it closes, and
/// then gives the keyboard back. Escape closes it alone.
pub fn layer(content: El) -> El {
    // Closed after all, such as the menu of an effect that is gone.
    let Some(key) = content.key_ref().map(|k| format!("layer/{k}")) else {
        return content;
    };

    el().key(key.clone())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .role("dialog")
        .modal_trap()
        .modal_scope(APP)
        .on_escape(|s: &mut AppState, tx: &mut Tx| {
            let typing = tx.text_focused();

            if !s.escape(typing) {
                tx.blur();
            }
        })
        .child(content)
        // Has the keyboard when no field of the dialog asks for it, so that no button or number
        // takes the first key pressed.
        .child(
            el().key(format!("{key}/start"))
                .absolute(0.0, 0.0)
                .size(1.0, 1.0)
                .focusable(true)
                .no_focus_ring()
                .autofocus(),
        )
}

/// Gives a field the keyboard once it is laid out, when `pending_focus_key` names it. For its
/// `on_layout_tx`.
pub fn take_focus(s: &mut AppState, tx: &mut Tx, key: &'static str) {
    if s.pending_focus_key.as_deref() == Some(key) {
        s.pending_focus_key = None;
        tx.focus(key, true);
    } else {
        tx.live_only();
    }
}

/// The close button of a title bar.
pub fn close_button(s: &AppState, theme: &Theme, key: &str, on_close: impl Fn(&mut AppState) + 'static) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(26.0),
        26.0,
        12.0,
        false,
        on_close,
    )
    .label(tr("common.close"))
    .help(tr("common.close"))
}

/// A dialog's title bar: its title at the left, what it has beside it, and the close button at the
/// right.
pub fn title_bar(
    s: &AppState,
    theme: &Theme,
    key: &str,
    title: &str,
    beside: Vec<El>,
    on_close: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(
            text(title)
                .font(theme.title_font(14.5))
                .color(theme.modal_text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(beside)
        .child(close_button(s, theme, key, on_close))
}

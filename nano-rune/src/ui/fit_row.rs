//! A row of buttons that fits its window: while the labels don't fit, a button with an icon shows
//! that alone, its label in its tooltip, and what still doesn't fit goes on another line.

use std::cell::Cell;

use rune::{El, Tx, row};

use crate::app_state::AppState;

thread_local! {
    static ICONS_ONLY: Cell<bool> = const { Cell::new(false) };
}

/// Whether the buttons being built now have no room for their labels.
pub fn icons_only() -> bool {
    ICONS_ONLY.get()
}

/// Builds a button whose label stays on it whatever the room: what it says is the state it is in.
pub fn keep_label(build: impl FnOnce() -> El) -> El {
    with_icons_only(false, build)
}

/// Builds buttons as icons alone, for a row that never has room for their labels.
pub fn as_icons(build: impl FnOnce() -> El) -> El {
    with_icons_only(true, build)
}

fn with_icons_only(on: bool, build: impl FnOnce() -> El) -> El {
    let outer = ICONS_ONLY.replace(on);
    let built = build();
    ICONS_ONLY.set(outer);
    built
}

/// The icon a button gets in place of its label, where there is no room for that.
pub fn narrow_icon(name: &'static str) -> Option<&'static str> {
    icons_only().then_some(name)
}

/// `wide` beside its label and `narrow` in place of it, for buttons of one row that share an icon.
pub fn icon_or_narrow(wide: &'static str, narrow: &'static str) -> Option<&'static str> {
    Some(if icons_only() { narrow } else { wide })
}

/// The row's width with its labels on, once it has been laid out with them, and the room it has.
fn labels_fit(need: Option<f32>, room: Option<f32>) -> bool {
    match (need, room) {
        (Some(need), Some(room)) => need <= room + 0.5,
        // Not measured yet: the labels have to be laid out once to know how wide they are.
        _ => true,
    }
}

/// Lays out `build`'s row across the width there is. `key` names the row among all that show.
/// Text in it that may be cut short needs a width of its own (`.w(0.0).grow(1.0).min_w(..)`):
/// its full length counts otherwise.
pub fn fit_row(s: &AppState, key: &str, build: impl FnOnce() -> El) -> El {
    // The theme's fonts and the language change how wide the labels are.
    let need_key = format!("fit/{key}/{}/{}", s.client.theme, crate::i18n::language());
    let room_key = format!("fit/{key}/room");
    let labels = labels_fit(
        s.dynamic_widths.get(&need_key).copied(),
        s.dynamic_widths.get(&room_key).copied(),
    );

    let content = with_icons_only(!labels, build);

    let content = if labels {
        // As wide as its labels need, and so past the room there is when they don't fit.
        content.grow(1.0).on_layout_tx(measured(need_key))
    } else {
        content.w_full().min_w(0.0).flex_wrap()
    };
    row()
        .w_full()
        .min_w(0.0)
        .on_layout_tx(measured(room_key))
        .child(content)
}

fn measured(key: String) -> impl Fn(&mut AppState, [f32; 4], &mut Tx) {
    move |s, [_, _, w, _], tx| {
        if s.dynamic_widths.get(&key).is_some_and(|had| (had - w).abs() <= 0.5) {
            // Only moved, as it does on every frame of a scroll.
            tx.live_only();
        } else {
            s.dynamic_widths.insert(key.clone(), w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_go_only_once_they_are_known_not_to_fit() {
        assert!(labels_fit(None, None));
        assert!(labels_fit(None, Some(200.0)));
        assert!(labels_fit(Some(200.0), Some(200.0)));
        assert!(!labels_fit(Some(240.0), Some(200.0)));
    }
}

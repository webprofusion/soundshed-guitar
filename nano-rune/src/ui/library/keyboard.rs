//! The keys of the library page's list (`models/rowEvents.ts`): the arrows move over rows, packs
//! and folders, Enter hears or opens one, Space ticks it, and the menu key opens its menu.

use rune::{Key, KeyEvent};

use super::listing::{Line, Listing};
use super::row_view::{can_check, set_checked, toggle_pack};
use super::{Surface, actions, list, listing, open_folder, query, view};
use crate::app_state::AppState;

/// Where an arrow, Home or End leads among `count` lines, the first press leading to the first.
fn target(key: &Key, at: Option<usize>, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }

    let last = count - 1;
    Some(match key {
        Key::Home => 0,
        Key::End => last,
        Key::Down => at.map_or(0, |i| (i + 1).min(last)),
        Key::Up => at.map_or(0, |i| i.saturating_sub(1)),
        _ => return None,
    })
}

fn stops(all: &Listing) -> Vec<(String, &Line)> {
    all.lines
        .iter()
        .filter_map(|l| all.line_key(l).map(|k| (k, l)))
        .collect()
}

pub fn on_key(s: &mut AppState, ev: &KeyEvent) -> bool {
    let on = Surface::Page;

    if query::shown(s) != Some(on)
        || ev.mods.alt
        || ev.mods.ctrl
        || ev.mods.cmd
        || s.text_focused
        || s.has_active_text_input()
        || s.is_heavy_modal_open()
        || s.confirm_modal.is_some()
        || s.dropdown.is_some()
        || s.lib_ui.popover.is_some()
        || view::dialog_open(s)
    {
        return false;
    }

    let all = listing(s, on);
    let lines = stops(&all);
    let marked = list(s, on).highlight.clone();
    let at = marked.and_then(|m| lines.iter().position(|l| l.0 == m));

    if let Some(to) = target(&ev.key, at, lines.len()) {
        let anchor = list(s, on).anchor.clone();
        view::reveal(s, on, &lines[to].0);

        // Space with Shift ticks from the row last touched, which moving about leaves alone.
        if anchor.is_some() {
            super::list_mut(s, on).anchor = anchor;
        }

        return true;
    }

    let Some((key, line)) = at.map(|i| &lines[i]) else {
        return false;
    };

    match (&ev.key, line) {
        (Key::Enter, Line::Row { at, .. }) => {
            if all.rows[*at].is_available() {
                view::listen(s, on, &all.rows[*at]);
            }
        }
        (Key::Enter, Line::Dir { path, .. }) => open_folder(s, on, path),
        (Key::Enter, Line::Pack(p)) => toggle_pack(s, on, &p.key, !p.open),
        (Key::Text(t), Line::Row { at, .. }) if t == " " => {
            if can_check(&all.rows[*at]) {
                let now = !s.tones_lib_selected.contains(key);
                set_checked(s, key, now, ev.mods.shift);
            }
        }
        (Key::Function(10), Line::Row { at, .. }) if ev.mods.shift => {
            let menu_key = format!("{}/menu/{key}", on.prefix());
            let anchor = super::chrome::anchor_of(s, &menu_key);
            actions::row_menu(s, on, &all.rows[*at]).open(s, &menu_key, anchor);
        }
        _ => return false,
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_stop_at_the_ends() {
        assert_eq!(target(&Key::Down, None, 4), Some(0));
        assert_eq!(target(&Key::Down, Some(3), 4), Some(3));
        assert_eq!(target(&Key::Up, Some(0), 4), Some(0));
        assert_eq!(target(&Key::End, Some(1), 4), Some(3));
        assert_eq!(target(&Key::Home, Some(2), 4), Some(0));
        assert_eq!(target(&Key::Enter, Some(2), 4), None);
        assert_eq!(target(&Key::Down, None, 0), None);
    }
}

//! Keeps the field being typed in clear of a phone's on-screen keyboard.

use crate::app_state::AppState;
use crate::ui::dialog::APP;
use rune::Cx;

/// How far up the app moves so the on-screen keyboard doesn't cover the field being typed in. On a
/// phone held sideways it leaves too little height to lay the view out in instead.
pub(super) fn keyboard_shift(s: &AppState, cx: &Cx<AppState>, safe_top: f32) -> f32 {
    let keyboard = cx.keyboard_inset_target();

    if keyboard <= 0.0 {
        return 0.0;
    }

    match cx.caret(APP) {
        // Both are as last drawn, so what is left is where the field is without the move.
        Some([_, y, _, h]) => shift_above_keyboard(y - s.app_top, h, s.viewport[1] - keyboard, safe_top),
        None => -s.app_top,
    }
}

/// Moves a cursor `h` tall at `y` clear of the keyboard at `keyboard_top`, with its field's lower
/// edge, but never above `safe_top`.
fn shift_above_keyboard(y: f32, h: f32, keyboard_top: f32, safe_top: f32) -> f32 {
    const MARGIN: f32 = 16.0;
    (y + h + MARGIN - keyboard_top).min(y - safe_top - MARGIN).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::shift_above_keyboard;
    use crate::app_state::AppState;
    use crate::model::Page;
    use crate::ui::shell::view;
    use rune::{Env, Runtime};

    /// The app on a phone held sideways, with the system's bars around it.
    fn phone(edit: impl FnOnce(&mut AppState)) -> Runtime<AppState> {
        let mut s = AppState::for_ui_tests();
        s.viewport = [800.0, 360.0];
        edit(&mut s);
        let mut rt = Runtime::new(s, view, (800.0, 360.0), Env::new(true, 1.0));
        rt.set_safe_area([24.0, 60.0, 0.0, 27.0]);

        for _ in 0..4 {
            rt.frame(1.0 / 60.0);
        }

        rt
    }

    #[test]
    fn the_field_being_typed_in_stays_above_the_keyboard() {
        let mut rt = phone(|s| s.page = Page::Tones);
        // The search is on the page's bar, which only a keyboard as tall as this one covers.
        let (x, y) = (425.0, rt.find("com/section").unwrap().1);
        assert!(y > 70.0, "{y}");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.set_keyboard_inset(290.0);

        // It settles there, rather than going back and forth.
        for i in 0..6 {
            rt.frame(1.0 / 60.0);
            let (_, y) = rt.find("com/section").unwrap();
            assert!(i < 3 || (24.0..70.0).contains(&y), "frame {i}: {y}");
        }

        rt.set_keyboard_inset(0.0);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.find("com/section").unwrap().1, y);
    }

    #[test]
    fn menus_open_clear_of_the_systems_buttons() {
        let rt = phone(|_| {});
        let (x, _) = crate::ui::widgets::anchored_popover_pos(&rt.state, "none", 230.0, 140.0, false, 700.0, 86.0);
        assert_eq!(x + 230.0 + 8.0, 740.0);
    }

    #[test]
    fn a_drop_down_ends_clear_of_the_systems_buttons() {
        let mut rt = phone(|s| s.page = Page::Tones);
        // The "..." at the right end of a page's bar.
        let (x, y) = rt.find("com/more").unwrap();
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);

        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }

        // A menu is at least 160 wide, and its lines are in the middle of it.
        let (middle, _) = rt.find("dd/com/more/0").expect("the menu is drawn");
        let edge = rt.state.right_edge();
        assert_eq!(edge, 740.0);
        assert!(middle <= edge - 8.0 - 80.0, "{middle}");
    }

    #[test]
    fn the_keyboard_moves_the_app_only_as_far_as_the_field_needs() {
        // A field the keyboard doesn't reach stays put.
        assert_eq!(shift_above_keyboard(40.0, 16.0, 160.0, 24.0), 0.0);
        // One under it comes to just above it.
        assert_eq!(shift_above_keyboard(190.0, 16.0, 160.0, 24.0), 62.0);
        // A keyboard that leaves next to nothing doesn't push the field off the top.
        assert_eq!(shift_above_keyboard(190.0, 16.0, 40.0, 24.0), 150.0);
    }
}

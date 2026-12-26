//! What Escape and the keyboard do in dialogs, on the app as it is drawn.

use super::*;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

struct Drawn {
    rt: Runtime<AppState>,
    now: f64,
}

impl Drawn {
    fn new() -> Self {
        let mut s = AppState::for_ui_tests();
        s.viewport = [1280.0, 820.0];
        s.client.active_preset_dirty = false;
        let rt = Runtime::new(s, crate::ui::shell::view, (1280.0, 820.0), Env::new(true, 1.0));
        let mut drawn = Self { rt, now: 0.0 };
        drawn.settle();
        drawn
    }

    fn settle(&mut self) {
        for _ in 0..30 {
            self.now += 1.0 / 60.0;
            self.rt.frame(self.now);
        }
    }

    fn change(&mut self, f: impl FnOnce(&mut AppState)) {
        self.rt.update(|s, _| f(s));
        self.settle();
    }

    fn key(&mut self, key: Key) {
        self.rt.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        self.settle();
    }
}

#[test]
fn escape_closes_only_what_is_on_top() {
    let mut d = Drawn::new();
    d.change(|s| s.metronome_modal_open = true);
    d.change(|s| s.midi_modal_open = true);
    d.key(Key::Escape);
    assert!(!(d.rt.state.metronome_modal_open && d.rt.state.midi_modal_open));
    assert!(d.rt.state.metronome_modal_open || d.rt.state.midi_modal_open);
    d.key(Key::Escape);
    assert!(!d.rt.state.metronome_modal_open && !d.rt.state.midi_modal_open);
}

#[test]
fn escape_from_a_changed_save_dialog_asks_first() {
    let mut d = Drawn::new();
    d.change(|s| crate::ui::open_save_modal(s, true));
    d.key(Key::Escape);
    assert!(!d.rt.state.save_preset_modal_open, "nothing was changed");

    d.change(|s| crate::ui::open_save_modal(s, true));

    for c in "mine".chars() {
        d.rt.key(KeyEvent {
            key: Key::Text(c.to_string()),
            mods: Mods::default(),
        });
    }

    d.settle();
    assert_eq!(
        d.rt.state.save_preset_name.text, "mine",
        "the name has the keyboard, all selected"
    );
    d.key(Key::Escape);
    assert!(d.rt.state.save_preset_modal_open && d.rt.state.confirm_modal.is_some());
    d.key(Key::Escape);
    assert!(d.rt.state.save_preset_modal_open && d.rt.state.confirm_modal.is_none());
    assert_eq!(d.rt.state.save_preset_name.text, "mine");
}

#[test]
fn enter_and_space_do_not_close_a_dialog_just_opened() {
    for key in [Key::Enter, Key::Text(" ".into())] {
        let mut d = Drawn::new();
        d.change(|s| s.metronome_modal_open = true);
        assert!(d.rt.find("metro/close").is_some());
        d.key(key);
        assert!(d.rt.state.metronome_modal_open);
    }
}

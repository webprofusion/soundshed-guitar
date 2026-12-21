//! Level displays that follow the engine without rebuilding the view.
//!
//! The engine sends levels 10-30 times a second. Rebuilding the whole view for each one costs a
//! frame's worth of work to move a few meters, so a display registers here instead: the view
//! gives it a key and a closure from the levels to what it draws, and gets back a Rune live
//! value to bind. When levels arrive, [`LiveLevels::update`] runs the closures and Rune repaints
//! only the elements whose value changed.
//!
//! A view that needs the levels in its structure reads them through `AppState::levels` or
//! `AppState::dsp_perf`, which note that this view has to be rebuilt when they change.

use crate::model::TelemetryState;
use rune::{Color, Live, LiveShape, LiveText, Shape};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

type ShapeDisplayFn = Box<dyn Fn(&TelemetryState, Shape) -> Shape>;
type TextDisplayFn = Box<dyn Fn(&TelemetryState) -> String>;
type ColorDisplayFn = Box<dyn Fn(&TelemetryState) -> Color>;

enum Display {
    Shape(LiveShape, ShapeDisplayFn),
    Text(LiveText, TextDisplayFn),
    Color(Live<Color>, ColorDisplayFn),
}

impl Display {
    /// Equal values wake nothing.
    fn refresh(&self, levels: &TelemetryState) {
        match self {
            Display::Shape(live, draw) => {
                live.update(|buffer| draw(levels, buffer));
            }
            Display::Text(live, label) => {
                let next = label(levels);

                if *live.get() != *next {
                    live.set(next);
                }
            }
            Display::Color(live, colour) => {
                live.set(colour(levels));
            }
        }
    }
}

struct Entry {
    display: Display,
    /// The view build that last asked for it.
    build: u64,
}

#[derive(Default)]
pub struct LiveLevels {
    entries: RefCell<HashMap<String, Entry>>,
    build: Cell<u64>,
    read_by_view: Cell<bool>,
}

impl LiveLevels {
    /// Starts a view build: displays it doesn't ask for again are dropped at the next update.
    pub fn begin_view(&self) {
        self.build.set(self.build.get() + 1);
        self.read_by_view.set(false);
    }

    /// Notes that the view being built reads the levels itself.
    pub fn note_view_read(&self) {
        self.read_by_view.set(true);
    }

    /// Whether the last view build read the levels itself, so a change needs a rebuild.
    pub fn read_by_view(&self) -> bool {
        self.read_by_view.get()
    }

    /// Repaints what changed, without a view build.
    pub fn update(&self, levels: &TelemetryState) {
        let build = self.build.get();
        let mut entries = self.entries.borrow_mut();
        entries.retain(|_, e| e.build == build);

        for entry in entries.values() {
            entry.display.refresh(levels);
        }
    }

    /// A shape drawn from the levels, for `rune::canvas_live`.
    pub fn shape(
        &self,
        key: &str,
        levels: &TelemetryState,
        draw: impl Fn(&TelemetryState, Shape) -> Shape + 'static,
    ) -> LiveShape {
        let kept = self.take(key, |d| match d {
            Display::Shape(live, _) => Some(live.clone()),
            _ => None,
        });
        let live = kept.unwrap_or_default();
        self.put(key, levels, Display::Shape(live.clone(), Box::new(draw)));
        live
    }

    /// A label made from the levels, for `El::live_text` on a box of fixed size.
    pub fn text(
        &self,
        key: &str,
        levels: &TelemetryState,
        label: impl Fn(&TelemetryState) -> String + 'static,
    ) -> LiveText {
        let kept = self.take(key, |d| match d {
            Display::Text(live, _) => Some(live.clone()),
            _ => None,
        });
        let live = kept.unwrap_or_else(|| LiveText::new(label(levels)));
        self.put(key, levels, Display::Text(live.clone(), Box::new(label)));
        live
    }

    /// A colour chosen from the levels, for `El::live_fill` and `El::live_shadow`.
    pub fn color(
        &self,
        key: &str,
        levels: &TelemetryState,
        colour: impl Fn(&TelemetryState) -> Color + 'static,
    ) -> Live<Color> {
        let kept = self.take(key, |d| match d {
            Display::Color(live, _) => Some(live.clone()),
            _ => None,
        });
        let live = kept.unwrap_or_else(|| Live::new(colour(levels)));
        self.put(key, levels, Display::Color(live.clone(), Box::new(colour)));
        live
    }

    fn take<T>(&self, key: &str, live: impl Fn(&Display) -> Option<T>) -> Option<T> {
        self.entries.borrow().get(key).and_then(|e| live(&e.display))
    }

    fn put(&self, key: &str, levels: &TelemetryState, display: Display) {
        // The closure is the newest build's, so a theme or selection change shows at once.
        display.refresh(levels);
        let entry = Entry {
            display,
            build: self.build.get(),
        };
        let mut entries = self.entries.borrow_mut();

        match entries.get_mut(key) {
            Some(e) => *e = entry,
            None => {
                entries.insert(key.to_string(), entry);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(peak_db: f64) -> TelemetryState {
        let mut t = TelemetryState::default();
        t.input.peak_db = peak_db;
        t
    }

    #[test]
    fn a_display_follows_the_levels_and_keeps_its_handle_across_builds() {
        let live = LiveLevels::default();
        live.begin_view();
        let first = live.text("in", &at(-20.0), |t| format!("{:.0}", t.input.peak_db));
        assert_eq!(&*first.get(), "-20");
        live.update(&at(-6.0));
        assert_eq!(&*first.get(), "-6");

        live.begin_view();
        let second = live.text("in", &at(-6.0), |t| format!("{:.0} dB", t.input.peak_db));
        assert_eq!(&*second.get(), "-6 dB");
        assert_eq!(&*first.get(), "-6 dB");
    }

    #[test]
    fn a_display_the_view_stopped_building_is_dropped() {
        let live = LiveLevels::default();
        live.begin_view();
        let gone = live.text("in", &at(-20.0), |t| format!("{:.0}", t.input.peak_db));
        live.begin_view();
        live.update(&at(-6.0));
        assert_eq!(&*gone.get(), "-20");
        assert!(live.entries.borrow().is_empty());
    }

    #[test]
    fn a_view_read_lasts_until_the_next_build() {
        let live = LiveLevels::default();
        live.begin_view();
        assert!(!live.read_by_view());
        live.note_view_read();
        assert!(live.read_by_view());
        live.begin_view();
        assert!(!live.read_by_view());
    }
}

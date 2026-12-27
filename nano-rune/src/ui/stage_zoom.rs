//! In a large window the signal chain and the effect panel are drawn larger, as the web UI's are
//! (`stageZoom.ts`): 1 at the default window and about 1.35 at 1920x1080. The panel goes on to 2. The
//! chain stops at 1.6, past which its cards are larger than they need to be, and goes down to 0.85 in a
//! window smaller than the default, before the compact layout takes over; its text keeps its size
//! there (`Theme::with_text_held`). It comes on top of the UI zoom, and nothing is saved.
//!
//! What is inside is laid out in a smaller window and drawn at the scale. There a rect from
//! `on_layout` and a `Drag`'s `x` and `y` are in the smaller window's points, and a `Drag`'s `dx` and
//! `dy` are not: divide those by [`StageZoom::drawn`]. `on_drawn_layout` gives a rect in the window.

use crate::app_state::AppState;
#[cfg(test)]
use crate::theme::Theme;
use rune::{El, Tx, el};
use std::collections::HashMap;

/// The window the chain and the panel are drawn at their own size in.
const BASE: [f32; 2] = [1200.0, 850.0];
/// The header, the control bar and the footer, which do not grow.
const FIXED_HEIGHT: f32 = 212.0;
/// The least and the most each is drawn at.
const PANEL: [f32; 2] = [1.0, 2.0];
const CHAIN: [f32; 2] = [0.85, 1.6];
/// A window being resized steps through few sizes.
const STEP: f32 = 0.05;

#[derive(Default)]
pub struct StageZoom {
    /// The chain's height, as laid out.
    chain_h: f32,
    /// The room for the effect panel, in the window.
    panel: [f32; 2],
    /// How large each panel has been drawn without its needing to scroll, by what it shows.
    fits: HashMap<String, Fit>,
    /// The size the effect panel is drawn at now.
    drawn: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    room: [i32; 2],
    height: f32,
    zoom: f32,
}

impl StageZoom {
    /// What a drag's `dx` and `dy` in the effect panel are divided by.
    pub fn drawn(&self) -> f32 {
        self.drawn.max(1.0)
    }
}

fn snap(zoom: f32, [min, max]: [f32; 2]) -> f32 {
    let steps = (zoom.min(max) / STEP + 1e-3).floor();
    (steps * STEP).max(min)
}

fn zoom_for(viewport: [f32; 2], range: [f32; 2]) -> f32 {
    let room = (viewport[0] / BASE[0]).min((viewport[1] - FIXED_HEIGHT) / (BASE[1] - FIXED_HEIGHT));
    snap(room, range)
}

impl AppState {
    /// The scale the signal chain is drawn at.
    pub fn chain_zoom(&self) -> f32 {
        if self.is_wide() {
            zoom_for(self.viewport, CHAIN)
        } else {
            1.0
        }
    }

    /// The scale the window has room to draw the effect panel at.
    fn stage_zoom(&self) -> f32 {
        if self.is_wide() {
            zoom_for(self.viewport, PANEL)
        } else {
            1.0
        }
    }

    /// The panel's size. One that would need scrolling takes the largest size that fits.
    pub fn panel_zoom(&self) -> f32 {
        let zoom = self.stage_zoom();

        if zoom <= 1.0 {
            return 1.0;
        }

        let room = self.stage_zoom.panel;

        match self.stage_zoom.fits.get(&panel_key(self)) {
            Some(fit) if fit.room == whole(room) => fit.zoom.min(zoom),
            Some(fit) if room[1] > 0.0 => snap(room[1] / fit.height.max(1.0), PANEL).min(zoom),
            _ => zoom,
        }
    }
}

fn whole(room: [f32; 2]) -> [i32; 2] {
    [room[0].round() as i32, room[1].round() as i32]
}

/// What the panel shows, as far as its height goes.
fn panel_key(s: &AppState) -> String {
    format!("{}/{}", s.selected_node_id, s.effect_tab_advanced)
}

/// The signal chain at its size for this window.
pub fn zoomed_chain(s: &AppState, chain: El) -> El {
    let zoom = s.chain_zoom();

    if zoom == 1.0 {
        return chain;
    }

    let inner = scaled(zoom)
        .w(s.viewport[0] / zoom)
        .child(chain)
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            if (s.stage_zoom.chain_h - r[3]).abs() > 0.5 {
                s.stage_zoom.chain_h = r[3];
            } else {
                tx.live_only();
            }
        });
    el().key("stage/chain")
        .w_full()
        .h(s.stage_zoom.chain_h * zoom)
        .clip_soft(0.0)
        .child(inner)
}

/// The effect panel at its size for this window.
pub fn zoomed_panel(s: &AppState, panel: El) -> El {
    let zoom = s.panel_zoom();
    let measured = move |s: &mut AppState, r: [f32; 4], tx: &mut Tx| {
        let room = [r[2], r[3]];
        let known = whole(s.stage_zoom.panel) == whole(room) && s.stage_zoom.drawn == zoom;
        (s.stage_zoom.panel, s.stage_zoom.drawn) = (room, zoom);

        if known {
            tx.live_only();
        }
    };

    if s.stage_zoom() <= 1.0 {
        return panel.on_layout_tx(measured);
    }

    let [w, h] = s.stage_zoom.panel;
    let (w, h) = if h > 0.0 {
        (w, h)
    } else {
        (s.viewport[0], s.viewport[1] * 0.5)
    };
    el().key("stage/panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_soft(0.0)
        .on_layout_tx(measured)
        .child(scaled(zoom).size(w / zoom, h / zoom).child(panel.h_full()))
}

fn scaled(zoom: f32) -> El {
    el().absolute(0.0, 0.0).origin(0.0, 0.0).scale_xy(zoom, zoom)
}

/// Keeps how high the panel's content is, which is what may keep the panel from its full size.
pub fn measure_content(s: &AppState, content: El, padding: f32) -> El {
    if s.stage_zoom() <= 1.0 {
        return content;
    }

    let (key, zoom) = (panel_key(s), s.panel_zoom());
    content.on_layout_tx(move |s: &mut AppState, r, tx: &mut Tx| {
        let room = s.stage_zoom.panel;
        let before = s.stage_zoom.fits.get(&key).copied();
        let next = fitted(before, room, r[3] + padding, zoom);

        if before == Some(next) {
            tx.live_only();
            return;
        }

        if s.stage_zoom.fits.len() > 64 {
            s.stage_zoom.fits.clear();
        }

        s.stage_zoom.fits.insert(key.clone(), next);

        if next.zoom == zoom {
            tx.live_only();
        }
    })
}

/// The size for content that came out `height` high at `zoom`. Smaller content also has more room
/// across, so it can come out lower than it was: for the same room the size only ever goes down.
fn fitted(before: Option<Fit>, room: [f32; 2], height: f32, zoom: f32) -> Fit {
    let fits = if room[1] > 0.0 && height * zoom > room[1] + 0.5 {
        snap(room[1] / height, PANEL)
    } else {
        zoom
    };
    let room = whole(room);

    let zoom = match before {
        Some(fit) if fit.room == room => fit.zoom.min(fits),
        _ => fits,
    };

    Fit { room, height, zoom }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stage_grows_with_the_window_as_the_web_ui_does() {
        let near = |viewport, wanted: f32| {
            let got = zoom_for(viewport, PANEL);
            assert!((got - wanted).abs() < 0.001, "{viewport:?}: {got}");
        };
        near([1200.0, 850.0], 1.0);
        near([1920.0, 1080.0], 1.35);
        near([2560.0, 1440.0], 1.9);
        near([3840.0, 2160.0], 2.0);
        near([1920.0, 700.0], 1.0);
        near([1000.0, 1440.0], 1.0);
        near([0.0, 0.0], 1.0);

        let mut s = AppState::for_ui_tests();
        s.viewport = [900.0, 1400.0];
        assert_eq!(
            (s.chain_zoom(), s.panel_zoom()),
            (1.0, 1.0),
            "a small window has its own layout"
        );
    }

    #[test]
    fn the_chain_stops_growing_before_the_panel_and_shrinks_a_little() {
        let near = |viewport, wanted: f32| {
            let got = zoom_for(viewport, CHAIN);
            assert!((got - wanted).abs() < 0.001, "{viewport:?}: {got}");
        };
        near([1200.0, 850.0], 1.0);
        near([1920.0, 1080.0], 1.35);
        near([2560.0, 1440.0], 1.6);
        near([3840.0, 2160.0], 1.6);
        near([1100.0, 850.0], 0.9);
        near([1200.0, 790.0], 0.9);
        near([981.0, 621.0], 0.85);

        // Its text comes out as large as it is at the chain's own size.
        let theme = Theme::by_name("dark");
        let held = theme.with_text_held(0.85);
        let size = |t: &Theme| t.ui_font(11.0, 600.0).size;
        assert!((size(&held) * 0.85 - size(&theme)).abs() < 0.001);
        assert_eq!(size(&theme.with_text_held(1.6)), size(&theme));
    }

    #[test]
    fn a_tall_panel_takes_the_largest_size_that_fits_and_settles_there() {
        let room = [1920.0, 700.0];
        let low = fitted(None, room, 400.0, 1.35);
        assert_eq!(low.zoom, 1.35);

        let tall = fitted(None, room, 600.0, 1.35);
        assert!((tall.zoom - 1.15).abs() < 0.001);
        // With more room across it came out lower, and would fit larger: it stays.
        let again = fitted(Some(tall), room, 560.0, tall.zoom);
        assert_eq!(again.zoom, tall.zoom);
        // Never smaller than its own size, which then scrolls.
        assert_eq!(fitted(None, room, 5000.0, 1.35).zoom, 1.0);
        // Another room starts again.
        assert_eq!(fitted(Some(tall), [1920.0, 900.0], 560.0, 1.35).zoom, 1.35);
    }

    #[test]
    fn a_panel_seen_before_opens_at_its_size() {
        let mut s = AppState::for_ui_tests();
        s.viewport = [1920.0, 1080.0];
        assert_eq!(s.panel_zoom(), s.stage_zoom());
        s.stage_zoom.panel = [1920.0, 700.0];
        let fit = fitted(None, s.stage_zoom.panel, 600.0, 1.35);
        s.stage_zoom.fits.insert(panel_key(&s), fit);
        assert_eq!(s.panel_zoom(), fit.zoom);
        s.stage_zoom.panel = [1920.0, 640.0];
        assert!((s.panel_zoom() - 1.05).abs() < 0.001);
    }
}

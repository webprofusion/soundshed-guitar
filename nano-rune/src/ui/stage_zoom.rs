//! In a large window the signal chain and the effect panel are drawn larger, as the web UI's are
//! (`stageZoom.ts`): 1 at the default window, and the same for both up to the player's one limit
//! (Settings > User Interface, 1.3 unless changed, 2 at most). In a window smaller than the default only
//! the chain shrinks, to 0.85, before the compact layout takes over; its text keeps its size there
//! (`Theme::with_text_held`). It comes on top of the UI zoom.
//!
//! What is inside is laid out in a smaller window and drawn at the scale. There a rect from
//! `on_layout` and a `Drag`'s `x` and `y` are in the smaller window's points, and a `Drag`'s `dx` and
//! `dy` are not: divide those by [`StageZoom::drawn`]. `on_drawn_layout` gives a rect in the window.

use crate::app_config;
use crate::app_state::AppState;
#[cfg(test)]
use crate::theme::Theme;
use rune::{El, Tx, el};
use std::collections::HashMap;

/// The window the chain and the panel are drawn at their own size in.
const BASE: [f32; 2] = [1200.0, 850.0];
/// The header, the control bar and the footer, which do not grow.
const FIXED_HEIGHT: f32 = 212.0;
/// The least each is drawn at, and the most the limit goes to.
const PANEL_MIN: f32 = 1.0;
const CHAIN_MIN: f32 = 0.85;
const MAX: f32 = 2.0;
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

fn snap(zoom: f32, min: f32) -> f32 {
    let steps = (zoom / STEP + 1e-3).floor();
    (steps * STEP).max(min)
}

impl AppState {
    /// The most a large window enlarges the chain and the effect panel, in percent.
    pub fn stage_max_zoom(&self) -> i32 {
        let percent = self.client.ext.setting_f64(
            app_config::UI_STAGE_ZOOM_MAX,
            f64::from(app_config::UI_STAGE_ZOOM_MAX_DEFAULT),
        );
        percent.clamp(100.0, f64::from(MAX) * 100.0) as i32
    }

    fn zoom_for(&self, min: f32) -> f32 {
        let [w, h] = self.viewport;
        let room = (w / BASE[0]).min((h - FIXED_HEIGHT) / (BASE[1] - FIXED_HEIGHT));
        snap(room.min(self.stage_max_zoom() as f32 / 100.0), min)
    }

    /// The scale the signal chain is drawn at.
    pub fn chain_zoom(&self) -> f32 {
        if self.is_wide() { self.zoom_for(CHAIN_MIN) } else { 1.0 }
    }

    /// The scale the window has room to draw the effect panel at.
    fn stage_zoom(&self) -> f32 {
        if self.is_wide() { self.zoom_for(PANEL_MIN) } else { 1.0 }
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
            Some(fit) if room[1] > 0.0 => snap(room[1] / fit.height.max(1.0), PANEL_MIN).min(zoom),
            _ => zoom,
        }
    }
}

fn whole(room: [f32; 2]) -> [i32; 2] {
    [room[0].round() as i32, room[1].round() as i32]
}

/// What the panel shows, as far as its height goes, and the limit its size was found under: a size
/// only ever goes down, so a raised limit starts again.
fn panel_key(s: &AppState) -> String {
    format!(
        "{}/{}/{}",
        s.selected_node_id,
        s.effect_tab_advanced,
        s.stage_max_zoom()
    )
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
        snap(room[1] / height, PANEL_MIN)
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

    fn with_limit(percent: i32) -> AppState {
        let mut s = AppState::for_ui_tests();
        s.client
            .ext
            .app_settings
            .insert(app_config::UI_STAGE_ZOOM_MAX.to_string(), serde_json::json!(percent));
        s
    }

    /// The chain's size and the panel's in a window.
    fn expect(s: &mut AppState, viewport: [f32; 2], chain: f32, panel: f32) {
        s.viewport = viewport;
        let got = (s.zoom_for(CHAIN_MIN), s.zoom_for(PANEL_MIN));
        assert!(
            (got.0 - chain).abs() < 0.001 && (got.1 - panel).abs() < 0.001,
            "{viewport:?}: {got:?}"
        );
    }

    #[test]
    fn the_stage_grows_with_the_window_as_the_web_ui_does() {
        let mut s = with_limit(200);
        expect(&mut s, [1200.0, 850.0], 1.0, 1.0);
        expect(&mut s, [1920.0, 1080.0], 1.35, 1.35);
        expect(&mut s, [2560.0, 1440.0], 1.9, 1.9);
        expect(&mut s, [3840.0, 2160.0], 2.0, 2.0);

        s.viewport = [900.0, 1400.0];
        assert_eq!(
            (s.chain_zoom(), s.panel_zoom()),
            (1.0, 1.0),
            "a small window has its own layout"
        );
    }

    #[test]
    fn only_the_chain_shrinks_in_a_small_window() {
        let mut s = AppState::for_ui_tests();
        expect(&mut s, [1100.0, 850.0], 0.9, 1.0);
        expect(&mut s, [1200.0, 790.0], 0.9, 1.0);
        expect(&mut s, [981.0, 621.0], 0.85, 1.0);
        expect(&mut s, [0.0, 0.0], 0.85, 1.0);

        // Its text comes out as large as it is at the chain's own size.
        let theme = Theme::by_name("dark");
        let held = theme.with_text_held(0.85);
        let size = |t: &Theme| t.ui_font(11.0, 600.0).size;
        assert!((size(&held) * 0.85 - size(&theme)).abs() < 0.001);
        assert_eq!(size(&theme.with_text_held(1.3)), size(&theme));
    }

    #[test]
    fn one_limit_stops_both() {
        let large = [3840.0, 2160.0];
        expect(&mut AppState::for_ui_tests(), large, 1.3, 1.3);
        expect(&mut with_limit(110), large, 1.1, 1.1);
        expect(&mut with_limit(100), large, 1.0, 1.0);
        expect(&mut with_limit(100), [1100.0, 850.0], 0.9, 1.0);
        expect(&mut with_limit(20), large, 1.0, 1.0);
        expect(&mut with_limit(500), large, 2.0, 2.0);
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

//! The surface the layout lies on in the designer: how much of it shows, and moving about on it by
//! dragging, the wheel or two fingers.

use super::layout_geometry::{Area, View, stepped_zoom};
use super::*;
use crate::app_state::{LayoutDesignerState, LayoutPick};
use rune::{MagnifyEvent, PointerPress, WheelEvent};

pub(super) const SURFACE: &str = "ld/stage";
/// How far a press moves before it drags, in window points.
pub(super) const DRAG_START: f32 = 3.0;

/// The layout as it is shown now.
pub(super) fn view(ld: &LayoutDesignerState) -> View {
    let now = View {
        room: [ld.room[2], ld.room[3]],
        size: canvas_size(&ld.doc).map(|v| v as f32),
        zoom: ld.zoom,
        pan: ld.pan,
    };

    if ld.fitted {
        View {
            zoom: now.whole(),
            pan: [0.0; 2],
            ..now
        }
    } else {
        now.panned(ld.pan)
    }
}

fn show(ld: &mut LayoutDesignerState, next: View) {
    ld.fitted = false;
    ld.zoom = next.zoom;
    ld.pan = next.pan;
}

pub(super) fn fit_view(s: &mut AppState) {
    s.layout_designer.fitted = true;
}

/// Changes the zoom about the middle of the surface.
pub(super) fn set_zoom(s: &mut AppState, zoom: f32) {
    let now = view(&s.layout_designer);
    show(&mut s.layout_designer, now.zoomed(zoom, now.room.map(|v| v * 0.5)));
}

pub(super) fn step_zoom(s: &mut AppState, up: bool) {
    set_zoom(s, stepped_zoom(view(&s.layout_designer).zoom, up));
}

/// The part of the layout that shows, where a rectangle is put in the middle of.
pub(super) fn shown_area(ld: &LayoutDesignerState) -> Area {
    view(ld).shown()
}

fn zoom_by(s: &mut AppState, by: f32, about: [f32; 2]) {
    let now = view(&s.layout_designer);
    show(&mut s.layout_designer, now.zoomed(now.zoom * by, about));
}

fn pan_to(s: &mut AppState, to: [f32; 2]) {
    let now = view(&s.layout_designer);
    show(&mut s.layout_designer, now.panned(to));
}

/// What is under a point of the surface that no element takes: the front background, or the layout.
fn under(ld: &LayoutDesignerState, at: [f32; 2]) -> LayoutPick {
    let now = view(ld);
    let p = now.layout_point(at);
    let inside = (0..2).all(|i| (0.0..=now.size[i]).contains(&p[i]));
    let top = || {
        let layers = ld.doc["backgrounds"].as_array()?;
        (0..layers.len()).max_by_key(|i| layers[*i]["layerIndex"].as_i64().unwrap_or(0))
    };
    inside
        .then(top)
        .flatten()
        .map_or(LayoutPick::Layout, LayoutPick::Background)
}

/// `canvas` on the surface, which it can be moved about on.
pub(super) fn build_surface(s: &AppState, theme: &Theme, canvas: El) -> El {
    let ld = &*s.layout_designer;
    let origin = view(ld).origin();
    let surface = el()
        .key(SURFACE)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(theme.surface())
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            if s.layout_designer.room == r {
                tx.live_only();
            } else {
                s.layout_designer.room = r;
            }
        })
        .on_wheel(|s: &mut AppState, ev: WheelEvent, _: &mut Tx| {
            if ev.mods.ctrl || ev.mods.cmd {
                zoom_by(s, 1.2_f32.powf(ev.dy / 100.0), [ev.x, ev.y]);
            } else {
                let now = view(&s.layout_designer).pan;
                pan_to(s, [now[0] - ev.dx, now[1] - ev.dy]);
            }

            true
        })
        .on_magnify(|s: &mut AppState, ev: MagnifyEvent, _: &mut Tx| {
            zoom_by(s, (1.0 + ev.delta).max(0.1), [ev.x, ev.y]);
            true
        })
        .on_drag(|s: &mut AppState, d: &mut Drag, _: &mut Tx| match d.phase {
            Phase::Down => {
                commit_fields(s);
                s.layout_designer.pan_from = None;
            }
            Phase::Move => {
                let ld = &mut *s.layout_designer;

                if ld.pan_from.is_some() || d.dx.abs().max(d.dy.abs()) >= DRAG_START {
                    let from = *ld.pan_from.get_or_insert(view(ld).pan);
                    pan_to(s, [from[0] - d.dx, from[1] - d.dy]);
                }
            }
            Phase::Up => {
                let panned = s.layout_designer.pan_from.take();

                match panned {
                    Some(from) if d.cancelled() => pan_to(s, from),
                    None if !d.cancelled() && !s.layout_designer.preview => {
                        let pick = under(&s.layout_designer, [d.x, d.y]);
                        select(s, pick);
                    }
                    _ => {}
                }
            }
        });
    let surface = if ld.preview {
        surface
    } else {
        surface.on_secondary_press(|s: &mut AppState, at: PointerPress, _: &mut Tx| {
            let room = s.layout_designer.room;
            let pick = under(&s.layout_designer, [at.x - room[0], at.y - room[1]]);
            open_element_menu(s, pick, [at.x, at.y]);
        })
    };
    surface.child(canvas.absolute(origin[0].round(), origin[1].round()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn designer() -> AppState {
        let mut s = AppState::for_tests();
        s.layout_designer.doc = json!({
            "dimensions": { "width": 1000, "height": 400 },
            "backgrounds": [{ "layerIndex": 1 }, { "layerIndex": 0 }]
        });
        s.layout_designer.room = [10.0, 20.0, 548.0, 448.0];
        s
    }

    #[test]
    fn it_opens_whole_and_fits_again_until_it_is_zoomed() {
        let mut s = designer();
        assert_eq!(view(&s.layout_designer).zoom, 0.5);
        s.layout_designer.room[2] = 1048.0;
        assert_eq!(view(&s.layout_designer).zoom, 1.0);
        step_zoom(&mut s, true);
        assert_eq!(view(&s.layout_designer).zoom, 1.25);
        s.layout_designer.room[2] = 548.0;
        assert_eq!(view(&s.layout_designer).zoom, 1.25);
        fit_view(&mut s);
        assert_eq!(view(&s.layout_designer).zoom, 0.5);
    }

    #[test]
    fn a_press_finds_the_front_background_or_the_layout() {
        let s = designer();
        assert_eq!(under(&s.layout_designer, [270.0, 220.0]), LayoutPick::Background(0));
        assert_eq!(under(&s.layout_designer, [4.0, 4.0]), LayoutPick::Layout);
    }
}

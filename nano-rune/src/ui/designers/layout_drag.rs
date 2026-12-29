//! Dragging on the designer's surface: moving what is on the layout, and sizing rectangles, the
//! standard controls' box and the selectors' names.

use super::layout_element_props::{clamped_control_width, set_control_width};
use super::layout_geometry::{Area, Snapping, moved, resized};
use super::layout_viewport::DRAG_START;
use super::*;
use crate::app_state::{LayoutDesignerState, LayoutPick};
use rune::PointerPress;

pub(super) const MIN_OVERLAY: f64 = 16.0;

/// What a drag at `zoom` is held at; nothing while it is placed `freely`.
fn snapping(ld: &LayoutDesignerState, pick: LayoutPick, zoom: f32, freely: bool) -> Snapping {
    if freely {
        return Snapping::default();
    }

    let grid = ld.show_grid.then(|| grid_size(&ld.doc));
    Snapping::to(canvas_size(&ld.doc), &areas(ld, &ld.doc, Some(pick)), grid, zoom)
}

/// Puts what is picked `by` from where its drag started.
fn move_picked(ld: &mut LayoutDesignerState, pick: LayoutPick, by: [f64; 2], zoom: f32, freely: bool) {
    let Some(from) = &ld.drag_from else { return };
    let was = Area::new(position(from, pick), ld.drag_size);
    let (at, guides) = moved(was, by, canvas_size(from), &snapping(ld, pick, zoom, freely));
    ld.guides = guides;
    set_position(&mut ld.doc, pick, at);
}

/// Moves one corner of a rectangle, or of the standard controls' box, with the opposite one held.
fn size_picked(
    ld: &mut LayoutDesignerState,
    pick: LayoutPick,
    corner: [bool; 2],
    by: [f64; 2],
    zoom: f32,
    freely: bool,
) {
    let Some(from) = &ld.drag_from else { return };
    let was = Area::new(position(from, pick), ld.drag_size);
    let whole = canvas_size(from);
    let (to, guides) = resized(was, corner, by, MIN_OVERLAY, whole, &snapping(ld, pick, zoom, freely));
    ld.guides = guides;

    if to == was {
        ld.doc = from.clone();
        return;
    }

    set_position(&mut ld.doc, pick, to.at);

    let ptr = match pick {
        LayoutPick::StandardControls => "/defaultControlsArea".to_string(),
        _ => format!("{}/size", pick_ptr(pick)),
    };

    put(&mut ld.doc, &ptr, Some(size_json(to.size)));
}

/// The part of an element's key that says what it is.
pub(super) fn pick_key(pick: LayoutPick) -> String {
    match pick {
        LayoutPick::Layout => "layout/0".to_string(),
        LayoutPick::StandardControls => "std/0".to_string(),
        LayoutPick::Control(i) => format!("ctrl/{i}"),
        LayoutPick::Label(i) => format!("lbl/{i}"),
        LayoutPick::Overlay(i) => format!("ov/{i}"),
        LayoutPick::Background(i) => format!("bg/{i}"),
    }
}

/// The box an element is picked and dragged by, where it is on the layout, with an outline: faint
/// under the pointer, strong for the one that is picked, and always there for one that is `hidden`.
pub(super) fn drag_box(
    ld: &LayoutDesignerState,
    area: Area,
    pick: LayoutPick,
    k: f32,
    hidden: bool,
    theme: &Theme,
) -> El {
    let picked = ld.selected == pick;
    let ink = if picked {
        theme.accent()
    } else if hidden {
        set_alpha(theme.text(), 0.55)
    } else {
        Color::TRANSPARENT
    };
    el().key(format!("ld/{}", pick_key(pick)))
        .absolute(area.at[0].round() as f32, area.at[1].round() as f32)
        .size(area.size[0].max(12.0) as f32, area.size[1].max(12.0) as f32)
        .radius(3.0 / k)
        .border(if picked { 2.0 } else { 1.0 } / k, ink)
        .hover_border(if picked { ink } else { set_alpha(theme.accent(), 0.7) })
        .cursor(Cursor::Grab)
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => begin_drag(s, pick),
            Phase::Move => {
                // Once it has moved, it goes back to where it was when the pointer does.
                if d.data > 0.0 || d.dx.abs().max(d.dy.abs()) >= DRAG_START {
                    d.data = 1.0;
                    let by = [f64::from(d.dx / k), f64::from(d.dy / k)];
                    move_picked(&mut s.layout_designer, pick, by, k, tx.mods().alt);
                }
            }
            Phase::Up => {
                end_drag(&mut s.layout_designer, d.cancelled());

                // On the release: the press itself would take the focus from the field.
                if let LayoutPick::Label(i) = pick
                    && d.clicks == 2
                    && !d.cancelled()
                {
                    let words = str_at(&s.layout_designer.doc, &format!("/textLabels/{i}/text")).to_string();
                    s.layout_designer.label_edit = Some((i, TextEdit::new(words)));
                    tx.focus("ld/label-edit", true);
                }
            }
        })
        .on_secondary_press(move |s: &mut AppState, at: PointerPress, _: &mut Tx| {
            open_element_menu(s, pick, [at.x, at.y]);
        })
}

/// Handles on the corners of what is picked, which size it.
pub(super) fn corners(area: Area, pick: LayoutPick, k: f32, theme: &Theme) -> impl Iterator<Item = El> {
    let theme = *theme;
    [[true, true], [false, true], [true, false], [false, false]]
        .into_iter()
        .map(move |[left, top]| {
            let at = |i: usize, low: bool| (area.at[i] + if low { 0.0 } else { area.size[i] }) as f32;
            let side = |on: bool, yes: &'static str, no: &'static str| if on { yes } else { no };
            handle(at(0, left), at(1, top), k, &theme)
                .key(format!(
                    "ld/{}/{}{}",
                    pick_key(pick),
                    side(top, "t", "b"),
                    side(left, "l", "r")
                ))
                .cursor(if left == top {
                    Cursor::ResizeNwse
                } else {
                    Cursor::ResizeNesw
                })
                .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                    Phase::Down => begin_drag(s, pick),
                    Phase::Move => {
                        if d.data > 0.0 || d.dx.abs().max(d.dy.abs()) >= DRAG_START {
                            d.data = 1.0;
                            let by = [f64::from(d.dx / k), f64::from(d.dy / k)];
                            size_picked(&mut s.layout_designer, pick, [left, top], by, k, tx.mods().alt);
                        }
                    }
                    Phase::Up => end_drag(&mut s.layout_designer, d.cancelled()),
                })
        })
}

/// A handle with its middle at `x`, `y`: small to look at, and larger to take hold of.
fn handle(x: f32, y: f32, k: f32, theme: &Theme) -> El {
    let (d, reach) = (10.0 / k, 20.0 / k);
    el().absolute(x - reach * 0.5, y - reach * 0.5)
        .size(reach, reach)
        .center()
        .child(
            el().size(d, d)
                .radius(2.0 / k)
                .fill(theme.accent())
                .border(1.0 / k, Color::WHITE)
                .inert(),
        )
}

/// The handle on a selector's right edge that sets the room for its name.
pub(super) fn width_handle(area: Area, i: usize, k: f32, theme: &Theme) -> El {
    let ptr = format!("/controls/{i}");
    let (x, y) = (area.at[0] + area.size[0], area.at[1] + area.size[1] * 0.5);
    handle(x as f32, y as f32, k, theme)
        .key(format!("ld/ctrl/{i}/w"))
        .help(tr("layouts.dragToSetTheWidth"))
        .cursor(Cursor::ResizeEw)
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {
                begin_drag(s, LayoutPick::Control(i));
                let drawn = s.layout_designer.sizes.get(&LayoutPick::Control(i));
                d.data = drawn.map_or(0.0, |w| w[0]);
            }
            Phase::Move if d.dx.abs() >= DRAG_START => {
                let ld = &mut *s.layout_designer;
                let w = f64::from(d.data + d.dx / k);

                let w = match grid_size(&ld.doc) {
                    g if ld.show_grid && !tx.mods().alt => (w / g).round() * g,
                    _ => w,
                };

                let w = clamped_control_width(&ld.doc, &ptr, w);
                set_control_width(&mut ld.doc, &ptr, Some(w));
            }
            Phase::Move => {}
            Phase::Up => end_drag(&mut s.layout_designer, d.cancelled()),
        })
}

/// A size measured in the window, zoom and all, in the layout's pixels: the canvas's width there
/// tells how much that is.
fn in_layout_pixels(ld: &LayoutDesignerState, size: [f32; 2]) -> [f32; 2] {
    let whole = canvas_size(&ld.doc)[0] as f32;
    let per = if ld.canvas_w > 0.0 { whole / ld.canvas_w } else { 1.0 };
    size.map(|v| v * per)
}

/// Keeps how wide the standard controls' groups are, which can be less than they have room for.
pub(super) fn groups_measured(s: &mut AppState, r: [f32; 4], tx: &mut Tx) {
    let ld = &mut s.layout_designer;
    let width = in_layout_pixels(ld, [r[2], r[3]])[0];

    if ld.groups_w.is_some_and(|had| (had - width).abs() < 0.5) {
        tx.live_only();
    } else {
        ld.groups_w = Some(width);
    }
}

/// Keeps the size something is drawn at, for the limits, the guides and aligning.
pub(super) fn measured(pick: LayoutPick) -> impl Fn(&mut AppState, [f32; 4], &mut Tx) {
    move |s, r, tx| {
        let ld = &mut s.layout_designer;
        let size = in_layout_pixels(ld, [r[2], r[3]]);

        if ld
            .sizes
            .get(&pick)
            .is_some_and(|had| (had[0] - size[0]).abs() < 0.5 && (had[1] - size[1]).abs() < 0.5)
        {
            tx.live_only();
        } else {
            ld.sizes.insert(pick, size);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn designer() -> LayoutDesignerState {
        let doc = json!({
            "dimensions": { "width": 400, "height": 300 },
            "controls": [{ "paramKey": "gain", "position": { "x": 100, "y": 200 } }],
            "overlays": [{ "position": { "x": 40, "y": 40 }, "size": { "width": 160, "height": 100 } }],
        });
        let mut ld = LayoutDesignerState {
            doc,
            ..Default::default()
        };
        ld.sizes.insert(LayoutPick::Control(0), [60.0, 70.0]);
        ld
    }

    #[test]
    fn a_drag_stays_on_the_canvas_by_the_drawn_size_and_goes_free_with_alt() {
        let mut ld = designer();
        let (rect, knob) = (LayoutPick::Overlay(0), LayoutPick::Control(0));
        hold(&mut ld, rect);
        move_picked(&mut ld, rect, [23.0, 13.0], 1.0, false);
        // Across to the grid, and down until its foot is at the canvas's middle.
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 64, "y": 50 }));
        move_picked(&mut ld, rect, [23.0, 13.0], 1.0, true);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 63, "y": 53 }));
        move_picked(&mut ld, rect, [999.0, -999.0], 1.0, false);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 240, "y": 0 }));
        hold(&mut ld, knob);
        move_picked(&mut ld, knob, [999.0, 999.0], 1.0, false);
        assert_eq!(ld.doc["controls"][0]["position"], json!({ "x": 340, "y": 230 }));
    }

    #[test]
    fn with_the_grid_off_a_drag_still_lines_up_with_the_others() {
        let mut ld = designer();
        ld.show_grid = false;
        hold(&mut ld, LayoutPick::Overlay(0));
        move_picked(&mut ld, LayoutPick::Overlay(0), [57.0, 3.0], 1.0, false);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 100, "y": 43 }));
        assert_eq!(ld.guides, [Some(100.0), None]);
        end_drag(&mut ld, true);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 40, "y": 40 }));
        assert_eq!(ld.guides, [None; 2]);
    }

    #[test]
    fn a_corner_of_the_standard_controls_gives_them_a_box() {
        let mut ld = designer();
        let block = LayoutPick::StandardControls;
        ld.doc["useDefaultControls"] = json!(true);
        ld.sizes.insert(block, [400.0, 200.0]);
        ld.groups_w = Some(300.0);
        hold(&mut ld, block);
        size_picked(&mut ld, block, [false; 2], [0.2, 0.0], 1.0, true);
        assert!(ld.doc.get("defaultControlsArea").is_none());
        // They wrap as the box gets narrower, which must not change what the drag started from.
        ld.sizes.insert(block, [100.0, 600.0]);
        size_picked(&mut ld, block, [false; 2], [20.0, -30.0], 1.0, true);
        assert_eq!(ld.doc["defaultControlsArea"], json!({ "width": 320, "height": 170 }));
        assert!(ld.doc.get("defaultControlsOffset").is_none());
        end_drag(&mut ld, false);
        assert_eq!(drawn_size(&ld, &ld.doc, block), [320.0, 170.0]);
        hold(&mut ld, block);
        move_picked(&mut ld, block, [30.0, 999.0], 1.0, true);
        assert_eq!(ld.doc["defaultControlsOffset"], json!({ "x": 30, "y": 130 }));
    }
}

//! Where things go on the layout designer's surface: how the layout is shown on it, and the limits,
//! guides, grid and free places of what is on the layout. Numbers only, with no state or drawing.

pub(super) const ZOOM_RANGE: (f32, f32) = (0.25, 3.0);
const ZOOM_STEP: f32 = 0.25;
/// The room left round the layout on the surface, in window points.
const MARGIN: f32 = 24.0;
/// How near an edge or a centre comes to a line, in window points, for it to be held there.
const GUIDE_REACH: f64 = 5.0;
/// Kept free round an element that is given a place.
const CLEARANCE: f64 = 8.0;

/// A box on the layout, in its own pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Area {
    pub at: [f64; 2],
    pub size: [f64; 2],
}

impl Area {
    pub fn new(at: [f64; 2], size: [f64; 2]) -> Self {
        Self { at, size }
    }

    fn overlaps(&self, other: &Self) -> bool {
        (0..2).all(|i| self.at[i] < other.at[i] + other.size[i] && other.at[i] < self.at[i] + self.size[i])
    }
}

// ── The surface ─────────────────────────────────────────────────────────────────

/// A layout of `size` shown at `zoom` on a surface of `room`, `pan` points along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct View {
    pub room: [f32; 2],
    pub size: [f32; 2],
    pub zoom: f32,
    pub pan: [f32; 2],
}

impl View {
    /// How far along the layout can be moved: not at all while there is room for all of it.
    fn most_pan(&self, i: usize) -> f32 {
        (self.size[i] * self.zoom + MARGIN * 2.0 - self.room[i]).max(0.0)
    }

    pub fn panned(mut self, to: [f32; 2]) -> Self {
        self.pan = [0, 1].map(|i| to[i].clamp(0.0, self.most_pan(i)));
        self
    }

    /// The layout's top left corner on the surface.
    pub fn origin(&self) -> [f32; 2] {
        [0, 1].map(|i| {
            let most = self.most_pan(i);

            if most > 0.0 {
                MARGIN - self.pan[i].clamp(0.0, most)
            } else {
                ((self.room[i] - self.size[i] * self.zoom) * 0.5).max(0.0)
            }
        })
    }

    /// The point of the layout at a point of the surface.
    pub fn layout_point(&self, at: [f32; 2]) -> [f32; 2] {
        let origin = self.origin();
        [0, 1].map(|i| (at[i] - origin[i]) / self.zoom)
    }

    /// At another zoom, with the point of the layout at `about` still there.
    pub fn zoomed(self, zoom: f32, about: [f32; 2]) -> Self {
        let held = self.layout_point(about);
        let next = Self {
            zoom: zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1),
            ..self
        };
        next.panned([0, 1].map(|i| MARGIN - (about[i] - held[i] * next.zoom)))
    }

    /// The zoom that shows all of the layout, no larger than its own size.
    pub fn whole(&self) -> f32 {
        let fit = (0..2)
            .map(|i| (self.room[i] - MARGIN * 2.0) / self.size[i].max(1.0))
            .fold(f32::INFINITY, f32::min);
        ((fit * 20.0).floor() / 20.0).clamp(ZOOM_RANGE.0, 1.0)
    }

    /// The part of the layout that shows.
    pub fn shown(&self) -> Area {
        let from = self.layout_point([0.0; 2]);
        let to = self.layout_point(self.room);
        let at = [0, 1].map(|i| f64::from(from[i].clamp(0.0, self.size[i])));
        let end = [0, 1].map(|i| f64::from(to[i].clamp(0.0, self.size[i])));
        Area::new(at, [end[0] - at[0], end[1] - at[1]])
    }
}

/// The next whole step of zoom from `zoom`.
pub(super) fn stepped_zoom(zoom: f32, up: bool) -> f32 {
    let steps = zoom / ZOOM_STEP;
    let next = if up {
        (steps + 0.01).floor() + 1.0
    } else {
        (steps - 0.01).ceil() - 1.0
    };
    (next * ZOOM_STEP).clamp(ZOOM_RANGE.0, ZOOM_RANGE.1)
}

// ── Limits, guides and the grid ─────────────────────────────────────────────────

/// `v` held so that something `size` long stays on a layout `whole` long. What is off the layout
/// already, as after the layout was made smaller, stays where it `was` or comes back.
pub(super) fn held(v: f64, was: f64, size: f64, whole: f64) -> f64 {
    v.clamp(was.min(0.0), (whole - size).floor().max(was).max(0.0))
}

/// What a drag lines things up with.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Snapping {
    /// The grid's step, while it is on.
    pub grid: Option<f64>,
    /// The lines to be held at, across and down.
    pub lines: [Vec<f64>; 2],
    /// How near to them, in the layout's pixels.
    pub reach: f64,
}

impl Snapping {
    /// Lined up with the edges and centres of the layout and of the `others` on it.
    pub fn to(whole: [f64; 2], others: &[Area], grid: Option<f64>, zoom: f32) -> Self {
        let lines = [0, 1].map(|i| {
            others
                .iter()
                .chain([&Area::new([0.0; 2], whole)])
                .flat_map(|a| [a.at[i], a.at[i] + a.size[i] * 0.5, a.at[i] + a.size[i]])
                .collect()
        });
        Self {
            grid,
            lines,
            reach: GUIDE_REACH / f64::from(zoom.max(0.01)),
        }
    }

    /// Where `v` goes on one axis, and the line it is held at. `parts` are the points of the
    /// element, from `v`, that can be held at one.
    fn place(&self, axis: usize, v: f64, parts: &[f64]) -> (f64, Option<f64>) {
        let nearest = self.lines[axis]
            .iter()
            .flat_map(|line| parts.iter().map(move |part| (line - part - v, *line)))
            .filter(|(off, _)| off.abs() <= self.reach)
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));

        match (nearest, self.grid) {
            (Some((off, line)), _) => ((v + off).round(), Some(line)),
            (None, Some(step)) => ((v / step).round() * step, None),
            (None, None) => (v.round(), None),
        }
    }
}

/// Where `from` goes when it is dragged `by`, and the lines it is held at.
pub(super) fn moved(from: Area, by: [f64; 2], whole: [f64; 2], to: &Snapping) -> ([f64; 2], [Option<f64>; 2]) {
    let mut at = from.at;
    let mut guides = [None; 2];

    for i in 0..2 {
        // Not dragged this way, it stays, on the grid or off it.
        if by[i].abs() < 0.5 {
            continue;
        }

        let size = from.size[i];
        let (v, line) = to.place(i, from.at[i] + by[i], &[0.0, size * 0.5, size]);
        at[i] = held(v, from.at[i], size, whole[i]);
        guides[i] = line.filter(|_| at[i] == v);
    }

    (at, guides)
}

/// `from` with one corner dragged `by`, the opposite one held. `corner` says whether that is its left
/// and its top edge.
pub(super) fn resized(
    from: Area,
    corner: [bool; 2],
    by: [f64; 2],
    least: f64,
    whole: [f64; 2],
    to: &Snapping,
) -> (Area, [Option<f64>; 2]) {
    let mut out = from;
    let mut guides = [None; 2];

    for i in 0..2 {
        if by[i].abs() < 0.5 {
            continue;
        }

        let (low, high) = (from.at[i], from.at[i] + from.size[i]);
        let edge = if corner[i] { low } else { high };
        let (v, line) = to.place(i, edge + by[i], &[0.0]);
        let held = if corner[i] {
            v.min(high - least).max(low.min(0.0))
        } else {
            v.min(whole[i].max(high)).max(low + least)
        };
        guides[i] = line.filter(|_| held == v);
        out.at[i] = if corner[i] { held } else { low };
        out.size[i] = if corner[i] { high - held } else { held - low };
    }

    (out, guides)
}

/// The corner of an element of `size` at an edge or the middle of the layout.
pub(super) fn aligned(edge: &str, at: [f64; 2], size: [f64; 2], whole: [f64; 2]) -> [f64; 2] {
    let middle = |i: usize| ((whole[i] - size[i]) * 0.5).round().max(0.0);
    let end = |i: usize| (whole[i] - size[i]).floor().max(0.0);

    match edge {
        "left" => [0.0, at[1]],
        "center" => [middle(0), at[1]],
        "right" => [end(0), at[1]],
        "top" => [at[0], 0.0],
        "middle" => [at[0], middle(1)],
        _ => [at[0], end(1)],
    }
}

/// The first place on the grid, along the rows from the top left, where something of `size` covers
/// none of what is `taken`. With none left it is the middle of the layout, a little further on for
/// each that is there already.
pub(super) fn free_place(size: [f64; 2], taken: &[Area], whole: [f64; 2], step: f64) -> [f64; 2] {
    let on_grid = |v: f64| (v / step).round() * step;

    // Nearer to the edges, then to the others, only when there is no room further off.
    for (margin, clear) in [(16.0, CLEARANCE), (8.0, CLEARANCE), (0.0, CLEARANCE), (0.0, 0.0)] {
        let margin = on_grid(margin);
        let around = |at: [f64; 2]| Area::new(at.map(|v| v - clear), size.map(|v| v + clear * 2.0));
        let fits = |v: f64, i: usize| v + size[i] <= whole[i] - margin + 0.5;
        let mut y = margin;

        while fits(y, 1) {
            let mut x = margin;

            while fits(x, 0) {
                if !taken.iter().any(|t| t.overlaps(&around([x, y]))) {
                    return [x, y];
                }

                x += step;
            }

            y += step;
        }
    }

    let middle = |n: f64| {
        [0, 1].map(|i| {
            let last = (whole[i] - size[i]).floor().max(0.0);
            (on_grid((whole[i] - size[i]) * 0.5) + n * step * 2.0).clamp(0.0, last)
        })
    };
    (0..16)
        .map(|n| middle(f64::from(n)))
        .find(|at| !taken.iter().any(|t| t.at == *at))
        .unwrap_or_else(|| middle(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: [f64; 2] = [400.0, 300.0];

    fn area(x: f64, y: f64, w: f64, h: f64) -> Area {
        Area::new([x, y], [w, h])
    }

    #[test]
    fn a_strip_with_no_room_for_the_whole_margin_is_used_before_the_middle() {
        let taken = [area(40.0, 64.0, 320.0, 148.0)];
        assert_eq!(free_place([180.0, 48.0], &taken, [400.0, 280.0], 8.0), [8.0, 8.0]);
        assert_eq!(free_place([180.0, 64.0], &taken, [400.0, 280.0], 8.0), [0.0, 0.0]);
    }

    #[test]
    fn a_layout_with_room_is_centred_and_a_larger_one_is_panned_to_its_edges() {
        let v = View {
            room: [500.0, 400.0],
            size: [400.0, 300.0],
            zoom: 1.0,
            pan: [0.0; 2],
        };
        assert_eq!(v.origin(), [50.0, 50.0]);
        assert_eq!(v.panned([90.0, 90.0]).pan, [0.0; 2]);
        let near = View { zoom: 2.0, ..v };
        assert_eq!(near.origin(), [MARGIN, MARGIN]);
        let far = near.panned([9999.0, 9999.0]);
        assert_eq!(far.origin()[0] + 800.0, 500.0 - MARGIN);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let v = View {
            room: [500.0, 400.0],
            size: [1000.0, 800.0],
            zoom: 1.0,
            pan: [200.0, 150.0],
        };
        let about = [250.0, 180.0];
        let was = v.layout_point(about);

        for zoom in [1.3, 2.0, 3.0] {
            let now = v.zoomed(zoom, about).layout_point(about);
            assert!(
                (now[0] - was[0]).abs() < 0.01 && (now[1] - was[1]).abs() < 0.01,
                "{zoom}"
            );
        }

        assert_eq!(v.zoomed(99.0, about).zoom, 3.0);
    }

    #[test]
    fn a_layout_is_shown_whole_at_no_more_than_its_size() {
        let v = |w: f32, h: f32| View {
            room: [548.0, 448.0],
            size: [w, h],
            zoom: 1.0,
            pan: [0.0; 2],
        };
        assert_eq!(v(400.0, 280.0).whole(), 1.0);
        assert_eq!(v(1000.0, 400.0).whole(), 0.5);
        assert_eq!(v(9000.0, 400.0).whole(), 0.25);
        let near = View {
            zoom: 2.0,
            ..v(1000.0, 400.0)
        }
        .panned([MARGIN, MARGIN]);
        assert_eq!(near.shown(), area(0.0, 0.0, 274.0, 224.0));
    }

    #[test]
    fn zoom_steps_go_to_the_next_quarter() {
        assert_eq!(stepped_zoom(1.0, true), 1.25);
        assert_eq!(stepped_zoom(1.0, false), 0.75);
        assert_eq!(stepped_zoom(0.85, true), 1.0);
        assert_eq!(stepped_zoom(0.85, false), 0.75);
        assert_eq!((stepped_zoom(3.0, true), stepped_zoom(0.25, false)), (3.0, 0.25));
    }

    #[test]
    fn nothing_leaves_the_layout_and_what_is_off_it_is_not_thrown_about() {
        assert_eq!(held(390.0, 10.0, 47.6, 400.0), 352.0);
        assert_eq!(held(-5.0, 10.0, 48.0, 400.0), 0.0);
        // Off a layout that was made smaller: it stays, and goes no further out.
        assert_eq!(held(600.0, 600.0, 48.0, 400.0), 600.0);
        assert_eq!(held(610.0, 600.0, 48.0, 400.0), 600.0);
        assert_eq!(held(500.0, 600.0, 48.0, 400.0), 500.0);
        // Larger than the layout.
        assert_eq!(held(30.0, 0.0, 900.0, 400.0), 0.0);
    }

    #[test]
    fn a_drag_is_held_at_a_line_before_the_grid() {
        let others = [area(100.0, 200.0, 80.0, 50.0)];
        let to = Snapping::to(WHOLE, &others, Some(8.0), 1.0);
        let from = area(40.0, 40.0, 60.0, 20.0);
        // Its left edge nears the other's.
        assert_eq!(
            moved(from, [57.0, 3.0], WHOLE, &to),
            ([100.0, 40.0], [Some(100.0), None])
        );
        // Its centre goes to the layout's.
        assert_eq!(
            moved(from, [132.0, 0.0], WHOLE, &to),
            ([170.0, 40.0], [Some(200.0), None])
        );
        // Nothing near: the grid.
        assert_eq!(moved(from, [19.0, 0.0], WHOLE, &to), ([56.0, 40.0], [None, None]));
        // With the grid off, only the lines.
        let to = Snapping::to(WHOLE, &others, None, 1.0);
        assert_eq!(moved(from, [19.0, 0.0], WHOLE, &to), ([59.0, 40.0], [None, None]));
        assert_eq!(moved(from, [57.0, 0.0], WHOLE, &to).0, [100.0, 40.0]);
        // Placed freely, neither.
        assert_eq!(
            moved(from, [57.0, 0.0], WHOLE, &Snapping::default()),
            ([97.0, 40.0], [None; 2])
        );
    }

    #[test]
    fn a_line_is_as_near_on_the_screen_at_any_zoom() {
        let from = area(40.0, 40.0, 60.0, 20.0);
        let at = |zoom| {
            moved(
                from,
                [93.0, 0.0],
                WHOLE,
                &Snapping::to(WHOLE, &[area(130.0, 200.0, 50.0, 9.0)], None, zoom),
            )
            .0
        };
        assert_eq!(at(1.0)[0], 130.0);
        assert_eq!(at(3.0)[0], 133.0);
    }

    #[test]
    fn a_corner_holds_the_one_opposite() {
        let free = Snapping::default();
        let from = area(40.0, 40.0, 160.0, 100.0);
        let grid = Snapping {
            grid: Some(8.0),
            ..Default::default()
        };
        assert_eq!(
            resized(from, [true, true], [16.0, 16.0], 16.0, WHOLE, &grid).0,
            area(56.0, 56.0, 144.0, 84.0)
        );
        assert_eq!(
            resized(from, [true, true], [900.0, 900.0], 16.0, WHOLE, &free).0,
            area(184.0, 124.0, 16.0, 16.0)
        );
        assert_eq!(
            resized(from, [false, false], [900.0, 900.0], 16.0, WHOLE, &free).0,
            area(40.0, 40.0, 360.0, 260.0)
        );
        assert_eq!(
            resized(from, [true, false], [-900.0, 0.0], 16.0, WHOLE, &free).0,
            area(0.0, 40.0, 200.0, 100.0)
        );
        // The edge that moves is held at a line too.
        let to = Snapping::to(WHOLE, &[], None, 1.0);
        let (out, guides) = resized(from, [false, true], [-3.0, 0.0], 16.0, WHOLE, &to);
        assert_eq!((out.size[0], guides[0]), (160.0, Some(200.0)));
    }

    #[test]
    fn aligning_uses_the_drawn_size() {
        let at = |edge| aligned(edge, [5.0, 6.0], [101.0, 40.0], WHOLE);
        assert_eq!(at("left"), [0.0, 6.0]);
        assert_eq!(at("center"), [150.0, 6.0]);
        assert_eq!(at("right"), [299.0, 6.0]);
        assert_eq!(at("middle"), [5.0, 130.0]);
        assert_eq!(at("bottom"), [5.0, 260.0]);
        assert_eq!(aligned("right", [5.0, 6.0], [900.0, 40.0], WHOLE), [0.0, 6.0]);
    }

    #[test]
    fn the_first_free_place_covers_nothing() {
        let size = [80.0, 72.0];
        assert_eq!(free_place(size, &[], WHOLE, 8.0), [16.0, 16.0]);
        let mut taken = Vec::new();

        for _ in 0..6 {
            let at = free_place(size, &taken, WHOLE, 8.0);
            let new = Area::new(at, size);
            assert!(!taken.iter().any(|t: &Area| t.overlaps(&new)), "{at:?}");
            assert!(at[0] + 80.0 <= 400.0 && at[1] + 72.0 <= 300.0);
            taken.push(new);
        }

        // Full: the middle, and the next one beside it.
        let full = area(0.0, 0.0, 400.0, 300.0);
        assert_eq!(free_place(size, &[full], WHOLE, 8.0), [160.0, 112.0]);
        let next = free_place(size, &[full, Area::new([160.0, 112.0], size)], WHOLE, 8.0);
        assert_eq!(next, [176.0, 128.0]);
    }
}

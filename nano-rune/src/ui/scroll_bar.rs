//! A scroll bar over the right or bottom edge of what it scrolls: shown while there is more than fits,
//! dragged by its thumb, and paged by a press on its track. It takes no room, so nothing moves when it
//! shows.

use std::cell::Cell;
use std::rc::Rc;

use rune::{Drag, El, Live, Phase, ScrollPos, ScrollSpec, Tx, el};

use crate::theme::{Theme, set_alpha};

/// The room to leave at the edge of content that would otherwise go under the bar.
pub const SCROLL_BAR_W: f32 = 11.0;
const THUMB_W: f32 = 6.0;
const EDGE: f32 = 2.0;
const MIN_THUMB: f32 = 28.0;
/// Where the bar is laid out: this far before the start of what it is in, which clips it, so it is
/// neither drawn nor in the way of a press until it is moved into view. Rune adds the padding of what
/// scrolls after anything laid out inside it, so a bar laid out in view would make room to scroll.
const AWAY: f32 = 10_000.0;

/// Down, or across.
#[derive(Clone, Copy)]
enum Axis {
    X = 0,
    Y = 1,
}

/// `along` the axis and `across` it, as x and y.
fn point(axis: Axis, along: f32, across: f32) -> [f32; 2] {
    match axis {
        Axis::X => [along, across],
        Axis::Y => [across, along],
    }
}

/// The thumb's place on a track as long as the viewport: where it starts and its length.
fn thumb(shown: f32, max: f32, offset: f32) -> (f32, f32) {
    let len = (shown * shown / (shown + max).max(1.0)).max(MIN_THUMB).min(shown);
    let top = if max > 0.0 {
        (shown - len) * (offset / max).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (top, len)
}

/// How far down the content is with the thumb's top at `top`.
fn offset_at(shown: f32, max: f32, top: f32) -> f32 {
    let travel = shown - thumb(shown, max, 0.0).1;

    if travel <= 0.0 {
        0.0
    } else {
        (top / travel * max).clamp(0.0, max)
    }
}

pub trait ScrollBar {
    /// Scrolls down, as `scroll` does, with a scroll bar over the right edge. Content that reaches
    /// that edge leaves it [`SCROLL_BAR_W`]. Needs a key first, one that nothing else in the window has:
    /// the bar finds what it scrolls by it.
    fn scroll_with_bar(self, theme: &Theme) -> Self;

    /// Scrolls across, as `scroll_x` does, with a scroll bar over the bottom edge, and by a plain
    /// mouse wheel too. The rest is as [`ScrollBar::scroll_with_bar`].
    fn scroll_x_with_bar(self, theme: &Theme) -> Self;
}

impl ScrollBar for El {
    fn scroll_with_bar(self, theme: &Theme) -> El {
        with_bar(self.scroll(ScrollSpec::default()), theme, Axis::Y)
    }

    fn scroll_x_with_bar(self, theme: &Theme) -> El {
        with_bar(self.scroll_x().scroll_x_wheel(true), theme, Axis::X)
    }
}

fn with_bar(scroller: El, theme: &Theme, axis: Axis) -> El {
    debug_assert!(
        scroller.key_ref().is_some(),
        "a scroll bar needs the key of what it scrolls"
    );
    let bar_key = format!("{}/bar", scroller.key_ref().unwrap_or_default());
    let along = axis as usize;
    // Follow the scrolling without building the view again. Each build's first layout fills them in.
    let at: Rc<Cell<ScrollPos>> = Rc::default();
    let place = Live::new([0.0, 0.0]);
    let start = Live::new([0.0, 0.0]);
    let len = Live::new(1.0);

    let follow = {
        let (at, place, start, len) = (at.clone(), place.clone(), start.clone(), len.clone());
        move |pos: ScrollPos| {
            let (shown, max) = (pos.viewport[along], pos.max[along]);
            let (from, length) = thumb(shown, max, pos.offset[along]);
            at.set(pos);
            // It scrolls with the content, and so is put back by as much.
            place.set(point(axis, if max > 0.5 { AWAY + pos.offset[along] } else { 0.0 }, 0.0));
            start.set(point(axis, from, 0.0));
            len.set(if shown > 0.0 { length / shown } else { 0.0 });
        }
    };

    let thumb_el = el()
        .key("thumb")
        .radius(THUMB_W * 0.5)
        .fill(set_alpha(theme.text(), 0.28))
        .hover_fill(set_alpha(theme.text(), 0.45))
        .live_offset(&start);

    let (track, thumb_el) = match axis {
        Axis::X => (
            el().pin(Some(-AWAY), None, None, Some(0.0)).w_full().h(SCROLL_BAR_W),
            thumb_el
                .absolute(0.0, SCROLL_BAR_W - THUMB_W - EDGE)
                .h(THUMB_W)
                .w_full()
                .origin(0.0, 0.5)
                .live_w_frac(&len),
        ),
        Axis::Y => (
            el().pin(None, Some(-AWAY), Some(0.0), Some(AWAY)).w(SCROLL_BAR_W),
            thumb_el
                .absolute(SCROLL_BAR_W - THUMB_W - EDGE, 0.0)
                .w(THUMB_W)
                .h_full()
                .origin(0.5, 0.0)
                .live_h_frac(&len),
        ),
    };

    let track = track
        .key(bar_key.clone())
        .paint_order(1)
        .live_offset(&place)
        .on_drag_any(move |d: &mut Drag, tx: &mut Tx| {
            tx.live_only();
            let pos = at.get();
            let (shown, max) = (pos.viewport[along], pos.max[along]);

            if max <= 0.5 {
                return;
            }

            let (from, length) = thumb(shown, max, pos.offset[along]);
            let pointer = [d.x, d.y][along];

            match d.phase {
                Phase::Down if (from..=from + length).contains(&pointer) => d.data = pointer - from,
                Phase::Down => {
                    // Beside the thumb: a page that way, and a drag from here does no more.
                    d.data = f32::NAN;
                    let page = if pointer < from { -shown } else { shown };
                    let [x, y] = point(axis, (pos.offset[along] + page * 0.9).clamp(0.0, max), 0.0);
                    tx.scroll_to(bar_key.as_str(), x, y);
                }
                Phase::Move if d.data.is_finite() => {
                    let [x, y] = point(axis, offset_at(shown, max, pointer - d.data), 0.0);
                    tx.scroll_to_instant(bar_key.as_str(), x, y);
                }
                _ => {}
            }
        })
        .child(thumb_el);

    scroller.chain_scroll_offset(follow).child(track)
}

#[cfg(test)]
mod tests {
    use rune::{Cx, Env, Runtime, WheelEvent, col, row};

    use super::*;

    #[test]
    fn the_thumb_is_as_long_as_what_shows_and_reaches_both_ends() {
        assert_eq!(thumb(200.0, 600.0, 0.0), (0.0, 50.0));
        assert_eq!(thumb(200.0, 600.0, 600.0), (150.0, 50.0));
        // Never too short to take hold of.
        assert_eq!(thumb(200.0, 20_000.0, 20_000.0), (200.0 - MIN_THUMB, MIN_THUMB));
        // All of it shows.
        assert_eq!(thumb(200.0, 0.0, 0.0), (0.0, 200.0));
    }

    #[test]
    fn dragging_the_thumb_takes_the_content_with_it() {
        assert_eq!(offset_at(200.0, 600.0, 75.0), 300.0);
        assert_eq!(offset_at(200.0, 600.0, 900.0), 600.0);
        assert_eq!(offset_at(200.0, 600.0, -9.0), 0.0);
        assert_eq!(offset_at(200.0, 0.0, 10.0), 0.0);
    }

    #[derive(Default)]
    struct Lists {
        rows: usize,
        pressed: usize,
    }

    /// Two lists, one over the other, each 200 x 100.
    fn lists(s: &Lists, _: &mut Cx<Lists>) -> El {
        let list = |name: &str| {
            let rows = (0..s.rows).map(|i| {
                el().key(format!("{name}/{i}"))
                    .w_full()
                    .h(20.0)
                    .on_press(|s: &mut Lists| s.pressed += 1)
            });
            col()
                .key(name)
                .w(200.0)
                .h(100.0)
                .scroll_with_bar(&Theme::by_name("dark"))
                .child(col().w_full().children(rows))
        };
        col().child(list("a")).child(list("b"))
    }

    fn runtime(rows: usize) -> Runtime<Lists> {
        let mut rt = Runtime::new(Lists { rows, pressed: 0 }, lists, (200.0, 200.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.1);
        rt
    }

    fn y(rt: &Runtime<Lists>, key: &str) -> Option<f32> {
        rt.find(key).map(|(_, y)| y)
    }

    const X: f32 = 200.0 - EDGE - THUMB_W * 0.5;

    #[test]
    fn a_long_list_is_scrolled_by_its_own_bar() {
        let mut rt = runtime(40);
        assert_eq!(y(&rt, "b/0"), Some(110.0));

        // The second list's thumb, taken to the end of its track.
        rt.pointer_down(X, 105.0);
        rt.frame(0.2);
        rt.pointer_move(X, 199.0);
        rt.frame(0.3);
        rt.pointer_up(X, 199.0);
        rt.frame(0.4);
        assert_eq!(y(&rt, "b/39"), Some(190.0));
        assert_eq!(y(&rt, "a/0"), Some(10.0));

        // A press above it, where the bar still is, goes back a page.
        rt.pointer_down(X, 105.0);
        rt.pointer_up(X, 105.0);

        for i in 0..60 {
            rt.frame(0.5 + f64::from(i) * 0.05);
        }

        assert_eq!(y(&rt, "b/39"), Some(280.0));
        assert_eq!(rt.state.pressed, 0);
    }

    #[test]
    fn the_bar_adds_nothing_to_scroll_and_is_out_of_the_way_of_a_list_that_fits() {
        let mut rt = runtime(5);
        rt.pointer_down(X, 90.0);
        rt.pointer_up(X, 90.0);
        rt.frame(0.5);
        assert_eq!(y(&rt, "a/0"), Some(10.0));
        assert_eq!(rt.state.pressed, 1);
    }

    /// A padded list, 200 x 100, with `s.rows` rows of 20.
    fn padded(s: &Lists, _: &mut Cx<Lists>) -> El {
        let rows = (0..s.rows).map(|i| el().key(format!("p/{i}")).w_full().h(20.0));
        col().child(
            col()
                .key("p")
                .w(200.0)
                .h(100.0)
                .padding(10.0)
                .scroll_with_bar(&Theme::by_name("dark"))
                .child(col().w_full().children(rows)),
        )
    }

    #[test]
    fn the_bar_adds_nothing_to_scroll_in_a_padded_list() {
        for (rows, past) in [(3, 0.0), (4, 0.0), (10, 120.0)] {
            let mut rt = Runtime::new(Lists { rows, pressed: 0 }, padded, (200.0, 100.0), Env::new(true, 1.0));
            rt.frame(0.0);
            rt.frame(0.1);
            rt.pointer_move(100.0, 50.0);

            for i in 0..40 {
                rt.wheel_event(WheelEvent::new(0.0, -100.0).precise(true));
                rt.frame(0.2 + f64::from(i) * 0.05);
            }

            assert_eq!(y(&rt, "p/0"), Some(20.0 - past), "{rows} rows");
        }
    }

    /// A row of cards 200 wide and 60 tall.
    fn strip(s: &Lists, _: &mut Cx<Lists>) -> El {
        let cards = (0..s.rows).map(|i| {
            el().key(format!("c/{i}"))
                .size(50.0, 60.0)
                .on_press(|s: &mut Lists| s.pressed += 1)
        });
        col().child(
            row()
                .key("strip")
                .w(200.0)
                .h(60.0)
                .scroll_x_with_bar(&Theme::by_name("dark"))
                .child(row().h_full().children(cards)),
        )
    }

    fn strip_runtime(rows: usize) -> Runtime<Lists> {
        let mut rt = Runtime::new(Lists { rows, pressed: 0 }, strip, (200.0, 60.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.frame(0.1);
        rt
    }

    fn x(rt: &Runtime<Lists>, key: &str) -> Option<f32> {
        rt.find(key).map(|(x, _)| x)
    }

    const Y: f32 = 60.0 - EDGE - THUMB_W * 0.5;

    #[test]
    fn a_wide_row_is_scrolled_by_its_bar_and_by_a_plain_wheel() {
        let mut rt = strip_runtime(10);
        assert_eq!(x(&rt, "c/0"), Some(25.0));

        // The thumb, taken to the end of its track.
        rt.pointer_down(5.0, Y);
        rt.frame(0.2);
        rt.pointer_move(199.0, Y);
        rt.frame(0.3);
        rt.pointer_up(199.0, Y);
        rt.frame(0.4);
        assert_eq!(x(&rt, "c/9"), Some(175.0));

        // The wheel turned up, over the cards, brings the start back.
        rt.pointer_move(100.0, 20.0);

        for i in 0..80 {
            if i < 20 {
                rt.wheel_event(WheelEvent::new(0.0, 100.0).precise(false).notch(true));
            }

            rt.frame(0.5 + f64::from(i) * 0.05);
        }

        assert_eq!(x(&rt, "c/0"), Some(25.0));
        assert_eq!(rt.state.pressed, 0);
    }

    #[test]
    fn a_row_that_fits_has_no_bar_in_the_way() {
        let mut rt = strip_runtime(3);
        rt.pointer_down(20.0, Y);
        rt.pointer_up(20.0, Y);
        rt.frame(0.5);
        assert_eq!(x(&rt, "c/0"), Some(25.0));
        assert_eq!(rt.state.pressed, 1);
    }
}

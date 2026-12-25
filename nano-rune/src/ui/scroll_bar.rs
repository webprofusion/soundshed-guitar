//! A scroll bar over the right edge of what it scrolls: shown while there is more than fits, dragged
//! by its thumb, and paged by a press on its track. It takes no room, so nothing moves when it shows.

use std::cell::Cell;
use std::rc::Rc;

use rune::{Drag, El, Live, Phase, ScrollPos, ScrollSpec, Tx, el};

use crate::theme::{Theme, set_alpha};

/// The room to leave at the right of content that would otherwise go under the bar.
pub const SCROLL_BAR_W: f32 = 11.0;
const THUMB_W: f32 = 6.0;
const EDGE: f32 = 2.0;
const MIN_THUMB: f32 = 28.0;
/// Sideways out of what it is in, which clips it: neither drawn nor in the way of a press.
const AWAY: f32 = 10_000.0;

/// The thumb's place on a track as long as the viewport: its top and its length.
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
}

impl ScrollBar for El {
    fn scroll_with_bar(self, theme: &Theme) -> El {
        debug_assert!(
            self.key_ref().is_some(),
            "a scroll bar needs the key of what it scrolls"
        );
        let bar_key = format!("{}/bar", self.key_ref().unwrap_or_default());
        // Follow the scrolling without building the view again. Each build's first layout fills them in.
        let at: Rc<Cell<ScrollPos>> = Rc::default();
        let place = Live::new([AWAY, 0.0]);
        let top = Live::new([0.0, 0.0]);
        let len = Live::new(1.0);

        let follow = {
            let (at, place, top, len) = (at.clone(), place.clone(), top.clone(), len.clone());
            move |pos: ScrollPos| {
                let (shown, max) = (pos.viewport[1], pos.max[1]);
                let (y, h) = thumb(shown, max, pos.offset[1]);
                at.set(pos);
                // It scrolls with the content, and so is put back by as much.
                place.set([if max > 0.5 { 0.0 } else { AWAY }, pos.offset[1]]);
                top.set([0.0, y]);
                len.set(if shown > 0.0 { h / shown } else { 0.0 });
            }
        };

        let track = el()
            .key(bar_key.clone())
            .pin(None, Some(0.0), Some(0.0), Some(0.0))
            .w(SCROLL_BAR_W)
            .paint_order(1)
            .live_offset(&place)
            .on_drag_any(move |d: &mut Drag, tx: &mut Tx| {
                tx.live_only();
                let pos = at.get();
                let (shown, max) = (pos.viewport[1], pos.max[1]);

                if max <= 0.5 {
                    return;
                }

                let (y, h) = thumb(shown, max, pos.offset[1]);

                match d.phase {
                    Phase::Down if (y..=y + h).contains(&d.y) => d.data = d.y - y,
                    Phase::Down => {
                        // Beside the thumb: a page that way, and a drag from here does no more.
                        d.data = f32::NAN;
                        let page = if d.y < y { -shown } else { shown };
                        tx.scroll_to(bar_key.as_str(), 0.0, (pos.offset[1] + page * 0.9).clamp(0.0, max));
                    }
                    Phase::Move if d.data.is_finite() => {
                        tx.scroll_to_instant(bar_key.as_str(), 0.0, offset_at(shown, max, d.y - d.data));
                    }
                    _ => {}
                }
            })
            .child(
                el().key("thumb")
                    .absolute(SCROLL_BAR_W - THUMB_W - EDGE, 0.0)
                    .w(THUMB_W)
                    .h_full()
                    .radius(THUMB_W * 0.5)
                    .fill(set_alpha(theme.text(), 0.28))
                    .hover_fill(set_alpha(theme.text(), 0.45))
                    .origin(0.5, 0.0)
                    .live_offset(&top)
                    .live_h_frac(&len),
            );

        self.scroll(ScrollSpec::default())
            .chain_scroll_offset(follow)
            .child(track)
    }
}

#[cfg(test)]
mod tests {
    use rune::{Cx, Env, Runtime, col};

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
}

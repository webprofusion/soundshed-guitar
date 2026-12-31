//! The signal chain laid out as the web UI (`signalPath/chainRow.ts`, `connections.css`,
//! `parallel.css`, `wrap.css`) and Nano Q (`ChainStrip.cpp`, `ChainWires.h`) draw it: the cards,
//! the cables between them, parallel blocks with their branch routes, and, when the chain is wider
//! than the window, more lines joined by one cable that runs back under each.
//!
//! Everything here is measured before it is placed: a piece carries the size it was built at, so
//! a line breaks where its pieces really end and the cable back meets both its ends.

use super::chain::{
    ChainNodeDrag, ChainStripCtx, FxLibraryDrag, ReadOnlyChainOpts, apply_fx_picker_entry_keep_open, build_node_card,
    build_readonly_node_card,
};
use crate::app_state::AppState;
use crate::chain_layout::{ChainBranch, ChainItem, build_chain_layout};
use crate::i18n::tr;
use crate::model::{GraphEdge, PickerTarget, SignalGraph};
use crate::theme::{Theme, argb, branch_colour, mix, set_alpha};
use crate::ui::scroll_bar::ScrollBar;
use crate::ui::widgets::icon_el;
use rune::{
    Color, Cursor, Curve, Drag, Easing, El, LineCap, LoopSpec, Path, Phase, ScrollSpec, Shape, canvas, col, el, row,
    spacer,
};
use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

/// The size of a chain, as cards or as icon tiles.
#[derive(Clone, Copy)]
pub(super) struct Metrics {
    pub icons: bool,
    /// A plain card's height, or a tile's.
    card: f32,
    /// A cable between two cards.
    cable: f32,
    /// From the foot of one wrapped line to the top of the next.
    line_gap: f32,
    /// Between two branches of a parallel block.
    lane_gap: f32,
    /// Inside the dashed box round the branches.
    box_pad: [f32; 2],
    /// From the splitter or mixer card to the dashed box.
    rail: f32,
    /// How far a branch route reaches in behind the splitter or mixer card.
    tuck: f32,
}

/// Inside one branch's row, round its cables and cards.
const LANE_PAD: [f32; 2] = [8.0, 4.0];
/// Outside the first and last card of a line, where the cable back turns.
const GUTTER: f32 = 14.0;
/// How far the cable back runs past a line's end before it turns.
const ROUTE_REACH: f32 = 10.0;
const ROUTE_RADIUS: f32 = 8.0;
/// Round the whole chain.
const SIDE_PAD: f32 = 12.0;
const TOP_PAD: f32 = 8.0;
const BOTTOM_PAD: f32 = 10.0;
/// Past the end of a chain that scrolls sideways, so the output card clears the floating +.
const ADD_BUTTON_ROOM: f32 = 48.0;

const CABLE_WIDTH: f32 = 3.0;
const ROUTE_WIDTH: f32 = 2.0;
/// The pulses on a live cable: one every 18 px, moving that far every 0.4 s.
const PULSE_SPACING: f32 = 18.0;
const PULSE_PERIOD: f64 = 0.4;
/// What a cable turns as signal runs through it; a branch's cables keep the branch's colour.
const HOT: u32 = 0xFF48E078;

impl Metrics {
    pub fn new(icons: bool) -> Self {
        if icons {
            Self {
                icons,
                card: super::chain::ICON_CARD_SZ,
                cable: 32.0,
                line_gap: 16.0,
                lane_gap: 4.0,
                box_pad: [2.0, 4.0],
                rail: 24.0,
                tuck: 12.0,
            }
        } else {
            Self {
                icons,
                card: super::chain::PLAIN_CARD_H,
                cable: 36.0,
                line_gap: 28.0,
                lane_gap: 4.0,
                box_pad: [3.0, 4.0],
                rail: 20.0,
                tuck: 12.0,
            }
        }
    }
}

/// Something drawn on the chain, at the size it takes.
pub(super) struct Piece {
    pub el: El,
    pub w: f32,
    pub h: f32,
}

/// The unit a line breaks by: a cable and what it leads into, so no line ends on a loose cable.
struct Segment {
    parts: Vec<El>,
    w: f32,
    h: f32,
    /// The node its cable leaves: what the cable back to this segment's line carries.
    source: String,
}

/// One line of the chain, in the chain's own coordinates.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    segments: Range<usize>,
    y: f32,
    w: f32,
    h: f32,
}

impl Line {
    /// Where its cable runs: a line centres its pieces, and each centres its own cable.
    fn middle(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

/// Breaks segments of these (width, height)s into lines no wider than `room`, or than their one
/// segment.
fn break_lines(sizes: &[(f32, f32)], room: f32, gap: f32) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();

    for (i, &(w, h)) in sizes.iter().enumerate() {
        match lines.last_mut() {
            Some(line) if line.w + w <= room => {
                line.segments.end = i + 1;
                line.w += w;
                line.h = line.h.max(h);
            }
            _ => lines.push(Line {
                segments: i..i + 1,
                y: 0.0,
                w,
                h,
            }),
        }
    }

    let mut y = 0.0;

    for line in &mut lines {
        line.y = y;
        y += line.h + gap;
    }

    lines
}

/// The turns of the cable from the end of one line round to the start of the next, where both
/// start at `left`: out, down, back between the lines, down, in (`chainRow.ts` `routePath`).
fn route_corners(from: &Line, to: &Line, left: f32) -> [[f32; 2]; 6] {
    let (out, back) = (left + from.w + ROUTE_REACH, left - ROUTE_REACH);
    let (y1, y2) = (from.middle(), to.middle());
    let between = (from.y + from.h + to.y) * 0.5;
    [
        [left + from.w, y1],
        [out, y1],
        [out, between],
        [back, between],
        [back, y2],
        [left, y2],
    ]
}

/// A line through `corners` with each turn rounded.
fn rounded_path(corners: &[[f32; 2]], radius: f32) -> Path {
    let toward = |from: [f32; 2], to: [f32; 2], by: f32| {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let len = dx.hypot(dy).max(f32::EPSILON);
        let t = (by / len).min(0.5);
        [from[0] + dx * t, from[1] + dy * t]
    };
    let mut path = Path::new().move_to(corners[0]);

    for turn in corners.windows(3) {
        path = path
            .line_to(toward(turn[1], turn[0], radius))
            .quad_to(turn[1], toward(turn[1], turn[2], radius));
    }

    path.line_to(corners[corners.len() - 1])
}

/// The chain, ready to place in its stage.
pub(super) struct Strip {
    pub el: El,
    /// The height it wants, its own padding included.
    pub h: f32,
}

/// The width of the chain's stage: the window's, less what was beside the stage when last laid out.
fn stage_width(s: &AppState) -> f32 {
    (s.viewport[0] - s.chain_stage_inset).max(120.0)
}

pub(super) fn build_strip(s: &AppState, theme: &Theme, icons: bool) -> Strip {
    let Some(preset) = &s.client.active_preset else {
        return Strip {
            el: el().w_full().h_full(),
            h: 0.0,
        };
    };
    let m = Metrics::new(icons);
    let layout = build_chain_layout(&preset.graph);
    let ctx = ChainStripCtx::from_layout(s, &layout);

    let mut segments = Vec::with_capacity(layout.items.len());

    for (i, item) in layout.items.iter().enumerate() {
        let mut segment = Segment {
            parts: Vec::new(),
            w: 0.0,
            h: 0.0,
            source: String::new(),
        };

        if let Some(edge) = i.checked_sub(1).and_then(|before| layout.edges.get(before)) {
            segment.parts.push(build_cable(s, theme, edge, None, m.cable, &m));
            segment.w = m.cable;
            segment.source = edge.from.clone();
        }

        let piece = build_item(s, theme, item, &m, &ctx);
        segment.w += piece.w;
        segment.h = piece.h;
        segment.parts.push(piece.el);
        segments.push(segment);
    }

    let stage_w = stage_width(s);
    let room = if s.chain_wrap() {
        stage_w - 2.0 * (SIDE_PAD + GUTTER)
    } else {
        f32::INFINITY
    };
    let sizes: Vec<(f32, f32)> = segments.iter().map(|g| (g.w, g.h)).collect();
    let lines = break_lines(&sizes, room, m.line_gap);
    let widest = lines.iter().map(|l| l.w).fold(0.0, f32::max);
    let (strip_w, strip_h) = (widest + 2.0 * GUTTER, lines.last().map_or(0.0, |l| l.y + l.h));

    // Every line starts at the same place, and the block of them is centred in the stage. The
    // cables back are under the cards, whose artwork stands over the space between lines.
    let mut strip = el().size(strip_w, strip_h);

    for pair in lines.windows(2) {
        let source = &segments[pair[1].segments.start].source;
        strip = strip.child(build_return_route(
            s,
            theme,
            &pair[0],
            &pair[1],
            source,
            [strip_w, strip_h],
        ));
    }

    let mut segments = segments.into_iter();

    for line in &lines {
        // A move to another line that misses what it aimed for is no flick up or down, so the line
        // takes the block and does nothing (`releasedOnAnotherLine` in `signalPathDropTargets.ts`).
        let on_line = layout.items[line.segments.clone()].to_vec();
        let mut line_el = row()
            .absolute(GUTTER, line.y)
            .size(strip_w - GUTTER, line.h)
            .center_y()
            .accepts_payload(move |_s: &AppState, payload| {
                payload
                    .downcast_ref::<ChainNodeDrag>()
                    .is_some_and(|d| !on_line.iter().any(|item| item.holds(&d.node_id)))
            })
            .on_payload_drop_as::<AppState, ChainNodeDrag>(|_s, _drag, _pt, _tx| {});

        for part in segments.by_ref().take(line.segments.len()).flat_map(|g| g.parts) {
            line_el = line_el.child(part);
        }

        strip = strip.child(line_el);
    }

    let overflows = strip_w + 2.0 * SIDE_PAD > stage_w;
    let centred = row()
        .grow(1.0)
        .center_y()
        .justify_center()
        .pl(SIDE_PAD)
        .pr(if overflows { ADD_BUTTON_ROOM } else { SIDE_PAD })
        .pt(TOP_PAD)
        .pb(BOTTOM_PAD)
        .child(strip);
    let stage = if overflows {
        row()
            .key("chain-strip/scroll-x")
            .scroll_x_with_bar(theme)
            .child(if s.chain_wrap() {
                // One parallel block wider than the stage: the lines scroll both ways.
                col()
                    .key("chain-strip/scroll-xy")
                    .h_full()
                    .scroll(ScrollSpec::default())
                    .child(centred)
            } else {
                centred.h_full()
            })
    } else {
        col()
            .key("chain-strip/scroll-y")
            .scroll_with_bar(theme)
            .child(centred.w_full())
    };
    let stage = stage
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let inset = s.viewport[0] - r[2];

            if (s.chain_stage_inset - inset).abs() > 0.5 {
                s.chain_stage_inset = inset;
            } else {
                tx.live_only();
            }
        });
    Strip {
        el: stage,
        h: strip_h + TOP_PAD + BOTTOM_PAD,
    }
}

fn build_item(s: &AppState, theme: &Theme, item: &ChainItem, m: &Metrics, ctx: &ChainStripCtx<'_>) -> Piece {
    match item {
        ChainItem::Node { node_id } => build_node_card(s, theme, node_id, m.icons, ctx),
        ChainItem::Parallel {
            split_node_id,
            join_node_id,
            branches,
            ..
        } => build_parallel_block(s, theme, split_node_id, join_node_id, branches, m, ctx),
    }
}

/// `body` shown while `source` passes signal, easing in and out over 0.3 s as the web UI's does.
/// At rest it draws nothing and its pulses sleep.
fn lit_by(s: &AppState, source: &str, body: El) -> El {
    body.live_opacity(s.signal_flow.light(source).smooth_with(Curve::tween(0.3, Easing::EASE)))
}

/// The cable from the end of one line back under it to the start of the next.
fn build_return_route(s: &AppState, theme: &Theme, from: &Line, to: &Line, source: &str, size: [f32; 2]) -> El {
    let path = rounded_path(&route_corners(from, to, GUTTER), ROUTE_RADIUS);
    let [w, h] = size;
    let drawn = |colour: Color| {
        let shape = Shape::new()
            .view_box(w, h)
            .stroke_path(&path, CABLE_WIDTH, LineCap::Round, colour);
        canvas(shape).size(w, h).absolute(0.0, 0.0)
    };
    el().size(w, h)
        .absolute(0.0, 0.0)
        .child(drawn(set_alpha(theme.cable_colour(), 0.55)))
        .child(lit_by(s, source, drawn(argb(HOT))))
}

/// A cable with its arrowhead and the + that inserts an effect there. It lights, with pulses
/// running toward what it feeds, while the node it leaves passes signal.
pub(super) fn edge_key(edge: &GraphEdge) -> String {
    format!("edge/{}:{}->{}:{}", edge.from, edge.from_port, edge.to, edge.to_port)
}

fn build_cable(s: &AppState, theme: &Theme, edge: &GraphEdge, branch: Option<Color>, w: f32, m: &Metrics) -> El {
    let h = m.card;
    let mid = h * 0.5;
    let key = edge_key(edge);
    let is_drop_hover = s.drag_hover_target.as_deref() == Some(key.as_str());
    let route = if is_drop_hover {
        theme.accent()
    } else {
        branch.unwrap_or_else(|| theme.cable_colour())
    };
    let hot = branch.unwrap_or(argb(HOT));

    let arrow = |shape: Shape, colour: Color| {
        let head = Path::new()
            .move_to([w - 5.0, mid - 3.5])
            .line_to([w - 1.5, mid])
            .line_to([w - 5.0, mid + 3.5]);
        shape.stroke_path(&head, 1.5, LineCap::Round, colour)
    };
    let line =
        |shape: Shape, width: f32, colour: Color| shape.line([1.5, mid], [w - 1.5, mid], width, LineCap::Round, colour);
    let drawn = |shape: Shape| canvas(shape.view_box(w, h)).size(w, h).absolute(0.0, 0.0);

    let rest_alpha = if is_drop_hover { 1.0 } else { 0.55 };
    let mut cable = el().key(key.clone()).size(w, h).hover_group().child(drawn(arrow(
        line(Shape::new(), CABLE_WIDTH, set_alpha(route, rest_alpha)),
        route,
    )));

    if is_drop_hover {
        cable = cable.child(
            el().w(3.0)
                .h(h * 0.72)
                .radius(1.5)
                .absolute(w * 0.5 - 1.5, h * 0.14)
                .fill(theme.accent()),
        );
    } else {
        let glow = line(line(Shape::new(), 9.0, set_alpha(hot, 0.14)), 6.0, set_alpha(hot, 0.22));
        let lit = el()
            .size(w, h)
            .absolute(0.0, 0.0)
            .child(drawn(arrow(line(glow, CABLE_WIDTH, hot), hot)))
            .child(build_pulses(w, mid, hot));
        cable = cable.child(lit_by(s, &edge.from, lit));
    }

    let (accept, drop, drop_fx, hover_key) = (edge.clone(), edge.clone(), edge.clone(), key.clone());
    cable
        .accepts_payload(move |_s: &AppState, payload| {
            payload.is::<FxLibraryDrag>()
                || payload
                    .downcast_ref::<ChainNodeDrag>()
                    .is_some_and(|d| d.node_id != accept.from && d.node_id != accept.to)
        })
        .on_payload_hover(move |s: &mut AppState, hover, _tx| {
            if hover.left() {
                if s.drag_hover_target.as_deref() == Some(hover_key.as_str()) {
                    s.drag_hover_target = None;
                }
            } else {
                s.drag_hover_target = Some(hover_key.clone());
            }
        })
        .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
            s.dragging_node_id = None;
            s.drag_hover_target = None;
            s.proto.reorder_node_to_edge(&mut s.client, &drag.node_id, &drop);
        })
        .on_payload_drop_as::<AppState, FxLibraryDrag>(move |s, drag, _pt, _tx| {
            s.drag_hover_target = None;
            apply_fx_picker_entry_keep_open(s, &PickerTarget::InsertOnEdge(drop_fx.clone()), &drag.entry);
        })
        .child(build_insert_button(s, theme, edge, route, &key, [m.cable * 0.4, mid]))
}

/// The pulses: a strip one spacing longer than the cable, sliding a spacing at a time under a
/// clip. Reduced motion holds it still.
fn build_pulses(w: f32, mid: f32, hot: Color) -> El {
    let bright = mix(hot, Color::WHITE, 0.62);
    let count = (w / PULSE_SPACING).ceil() as usize + 1;
    let strip_w = count as f32 * PULSE_SPACING;
    let mut strip = row()
        .size(strip_w, CABLE_WIDTH)
        .absolute(-PULSE_SPACING, 0.0)
        .looping(LoopSpec::slide(PULSE_PERIOD, [0.0, 0.0], [PULSE_SPACING / strip_w, 0.0]).easing(Easing::LINEAR));

    for _ in 0..count {
        strip = strip.child(el().size(PULSE_SPACING, CABLE_WIDTH).linear_gradient(
            FRAC_PI_2,
            [
                (0.0, set_alpha(bright, 0.0)),
                (0.5, bright),
                (1.0, set_alpha(bright, 0.0)),
            ],
        ));
    }

    el().size(w, CABLE_WIDTH)
        .absolute(0.0, mid - CABLE_WIDTH * 0.5)
        .clip_rounded(CABLE_WIDTH * 0.5)
        .child(strip)
}

/// The + on a cable: a small ring at rest, and the raised button while the cable is hovered
/// (`.signal-connector-wrapper::after`, `.signal-add-btn`).
fn build_insert_button(s: &AppState, theme: &Theme, edge: &GraphEdge, route: Color, key: &str, at: [f32; 2]) -> El {
    const BUTTON: f32 = 24.0;
    const RING: f32 = 11.0;
    let (insert, split) = (edge.clone(), edge.clone());
    let circle = |size: f32| el().size(size, size).radius(size * 0.5).center();
    let inset = (BUTTON - RING) * 0.5;
    let ring = circle(RING)
        .absolute(inset, inset)
        .fill(theme.bar())
        .border(1.0, set_alpha(route, 0.6))
        .group_opacity(1.0, 0.0)
        .child(icon_el(&s.assets, "ui-plus", 7.0, set_alpha(route, 0.85)));
    let raised = circle(BUTTON)
        .absolute(0.0, 0.0)
        .fill(theme.elevated())
        .border(2.0, theme.border_medium())
        .hover_fill(theme.accent())
        .hover_border(theme.accent())
        .shadow(2.0, 6.0, argb(0x55000000))
        .group_opacity(0.0, 1.0)
        .child(icon_el(&s.assets, "ui-plus", 12.0, theme.text()));
    circle(BUTTON)
        .key(format!("{key}/plus"))
        .absolute(at[0] - BUTTON * 0.5, at[1] - BUTTON * 0.5)
        .hover_scale(1.1)
        .cursor(Cursor::Pointer)
        .help(tr("effects.clickToInsertEffectRight"))
        .on_press(move |s: &mut AppState| {
            s.open_fx_picker(PickerTarget::InsertOnEdge(insert.clone()));
        })
        .on_secondary_press(move |s: &mut AppState, _ev, _tx| {
            s.proto.split_edge(&split);
        })
        .child(ring)
        .child(raised)
}

/// A splitter, its branches stacked in a dashed box, and the mixer that joins them. A split inside
/// a branch is a block in that branch, whose row is as tall as it.
fn build_parallel_block(
    s: &AppState,
    theme: &Theme,
    split_id: &str,
    join_id: &str,
    branches: &[ChainBranch],
    m: &Metrics,
    ctx: &ChainStripCtx<'_>,
) -> Piece {
    // Compact branch lanes (A3-53): keep parallel branches tight so the split chain stays on one row
    // and leaves ample vertical room for the effect panel below.
    let lane_m = if m.icons {
        *m
    } else {
        Metrics {
            icons: true,
            card: super::chain::ICON_CARD_SZ,
            cable: 24.0,
            line_gap: m.line_gap,
            lane_gap: 4.0,
            box_pad: [3.0, 4.0],
            rail: 18.0,
            tuck: 10.0,
        }
    };
    let lanes: Vec<(Vec<Piece>, f32, f32)> = branches
        .iter()
        .map(|branch| {
            let pieces: Vec<Piece> = branch
                .items
                .iter()
                .map(|it| build_item(s, theme, it, &lane_m, ctx))
                .collect();
            let w = pieces.iter().map(|p| p.w).sum::<f32>() + branch.edges.len() as f32 * lane_m.cable;
            let h = pieces.iter().map(|p| p.h).fold(lane_m.card, f32::max);
            (pieces, w, h)
        })
        .collect();
    let lane_w = lanes.iter().map(|(_, w, _)| *w).fold(2.0 * lane_m.cable, f32::max);
    let heights: Vec<f32> = lanes.iter().map(|(_, _, h)| h + 2.0 * LANE_PAD[1]).collect();

    let mut stack = col().gap(lane_m.lane_gap);

    for (index, ((pieces, w, h), branch)) in lanes.into_iter().zip(branches).enumerate() {
        let colour = branch_colour(index);
        let mut lane = build_lane(s, theme, split_id, index, branch, colour)
            .size(lane_w + 2.0 * LANE_PAD[0], h + 2.0 * LANE_PAD[1]);
        let spare = lane_w - w;
        let mut pieces = pieces.into_iter();

        for (i, edge) in branch.edges.iter().enumerate() {
            // The last cable runs on to the end of the branch, however short the branch is.
            let last = i + 1 == branch.edges.len();
            lane = lane.child(build_cable(
                s,
                theme,
                edge,
                Some(colour),
                lane_m.cable + if last { spare } else { 0.0 },
                &lane_m,
            ));

            if let Some(piece) = pieces.next() {
                lane = lane.child(piece.el);
            }
        }

        stack = stack.child(lane);
    }

    let gaps = heights.len().saturating_sub(1) as f32 * m.lane_gap;
    let h = heights.iter().sum::<f32>() + gaps + 2.0 * (m.box_pad[1] + 1.0);
    let box_w = lane_w + 2.0 * (LANE_PAD[0] + m.box_pad[0] + 1.0);
    let branch_box = el()
        .size(box_w, h)
        .px(m.box_pad[0] + 1.0)
        .py(m.box_pad[1] + 1.0)
        .radius(8.0)
        .fill(argb(0x145A5A68))
        .border(1.0, set_alpha(theme.border_medium(), 0.55))
        .border_dash(4.0, 3.0)
        .child(stack);

    let split = build_node_card(s, theme, split_id, m.icons, ctx);
    let join = build_node_card(s, theme, join_id, m.icons, ctx);
    let w = split.w + join.w + 2.0 * m.rail + box_w;
    let card_h = split.h.max(join.h);
    // The routes reach from behind the two cards to where each branch's own cables begin.
    let inside = m.rail + 1.0 + m.box_pad[0] + LANE_PAD[0] + 1.5;
    let mut routes = Shape::new().view_box(w, h);
    let mut top = m.box_pad[1] + 1.0;
    let middles: Vec<f32> = heights
        .iter()
        .map(|lane_h| {
            let middle = top + lane_h * 0.5;
            top += lane_h + m.lane_gap;
            middle
        })
        .collect();

    for (spine, end) in [
        (split.w - m.tuck, split.w + inside),
        (w - join.w + m.tuck, w - join.w - inside),
    ] {
        for (index, path) in branch_routes(&middles, h * 0.5, card_h, spine, end)
            .into_iter()
            .enumerate()
        {
            routes = routes.stroke_path(&path, ROUTE_WIDTH, LineCap::Butt, set_alpha(branch_colour(index), 0.72));
        }
    }

    let el = el()
        .size(w, h)
        .child(canvas(routes).size(w, h).absolute(0.0, 0.0))
        .child(
            row()
                .size(w, h)
                .center_y()
                .child(split.el)
                .child(el().w(m.rail))
                .child(branch_box)
                .child(el().w(m.rail))
                .child(join.el),
        );
    Piece { el, w, h }
}

/// Each branch's route on one side of a parallel block, from `spine` behind the card to `end` in
/// the branch. The branches above the card come out of its top and those below out of its foot,
/// each starting where the one nearer the card turns off, so no two overlap; a branch level with
/// the card runs straight out of its side (`parallel.css`).
fn branch_routes(middles: &[f32], card_mid: f32, card_h: f32, spine: f32, end: f32) -> Vec<Path> {
    const RADIUS: f32 = 12.0;
    let (card_top, card_foot) = (card_mid - card_h * 0.5, card_mid + card_h * 0.5);
    let straight = |y: f32| Path::new().move_to([spine, y]).line_to([end, y]);
    let elbow = |from: f32, y: f32| {
        let radius = RADIUS.min((y - from).abs()).min((end - spine).abs());
        let turn_y = y + (from - y).signum() * radius;
        let turn_x = spine + (end - spine).signum() * radius;
        let path = Path::new().move_to([spine, from]).line_to([spine, turn_y]);
        (path.quad_to([spine, y], [turn_x, y]).line_to([end, y]), turn_y)
    };
    let mut routes: Vec<Path> = middles.iter().map(|&y| straight(y)).collect();
    let mut from = (card_top + RADIUS).min(card_mid);

    for (i, &y) in middles.iter().enumerate().rev().filter(|&(_, &y)| y < card_top + 4.0) {
        (routes[i], from) = elbow(from, y);
    }

    let mut from = (card_foot - RADIUS).max(card_mid);

    for (i, &y) in middles.iter().enumerate().filter(|&(_, &y)| y > card_foot - 4.0) {
        (routes[i], from) = elbow(from, y);
    }

    routes
}

/// One branch's row, faintly in its colour. A card dropped anywhere on it lands at its end.
fn build_lane(s: &AppState, theme: &Theme, split_id: &str, index: usize, branch: &ChainBranch, colour: Color) -> El {
    let key = format!("branch/{split_id}/{index}");
    let hover = s.drag_hover_target.as_deref() == Some(key.as_str());
    // The ground each part of the row is tinted from, and how strongly it shows; and its outline.
    let (ground, alphas, outline) = if theme.is_light() {
        (
            argb(0xFFEBEEF5),
            [0.55, 0.45, 0.4],
            set_alpha(mix(argb(0xFF8094B4), colour, 0.3), 0.24),
        )
    } else {
        (
            argb(0xFF2E2E38),
            [0.28, 0.18, 0.12],
            set_alpha(mix(Color::WHITE, colour, 0.67), 0.17),
        )
    };
    let mut lane = row().key(key.clone()).px(LANE_PAD[0]).center_y().radius(6.0);
    lane = if hover {
        lane.fill(set_alpha(theme.accent(), 0.2)).border(1.5, theme.accent())
    } else {
        lane.linear_gradient(
            FRAC_PI_2,
            [
                (0.0, set_alpha(mix(ground, colour, 0.05), alphas[0])),
                (0.42, set_alpha(ground, alphas[1])),
                (1.0, set_alpha(ground, alphas[2])),
            ],
        )
        .border(1.0, outline)
    };
    let Some(edge) = branch.edges.last().cloned() else {
        return lane;
    };
    let accept = edge.clone();
    let drop_fx = edge.clone();
    lane.accepts_payload(move |_s: &AppState, payload| {
        payload.is::<FxLibraryDrag>()
            || payload
                .downcast_ref::<ChainNodeDrag>()
                .is_some_and(|d| d.node_id != accept.from && d.node_id != accept.to)
    })
    .on_payload_hover(move |s: &mut AppState, hover, _tx| {
        if hover.left() {
            if s.drag_hover_target.as_deref() == Some(key.as_str()) {
                s.drag_hover_target = None;
            }
        } else {
            s.drag_hover_target = Some(key.clone());
        }
    })
    .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
        s.dragging_node_id = None;
        s.drag_hover_target = None;
        s.proto.reorder_node_to_edge(&mut s.client, &drag.node_id, &edge);
    })
    .on_payload_drop_as::<AppState, FxLibraryDrag>(move |s, drag, _pt, _tx| {
        s.drag_hover_target = None;
        apply_fx_picker_entry_keep_open(s, &PickerTarget::InsertOnEdge(drop_fx.clone()), &drag.entry);
    })
}

/// Read-only mini signal chain diagram for Preset Details modals (local & community),
/// matching WebView's `.preset-details-chain-stage` and Nano Q's `BuildReadOnlyChain`.
pub fn build_readonly_strip(
    s: &AppState,
    theme: &Theme,
    graph: &SignalGraph,
    opts: &ReadOnlyChainOpts<'_>,
    scroll_key: &str,
) -> El {
    let m = Metrics::new(false);
    let layout = build_chain_layout(graph);
    let pref_rules = crate::layouts::parse_preference_rules(
        s.client
            .ext
            .app_settings
            .get(crate::app_config::UI_EFFECT_LAYOUT_PREFERENCES),
    );

    let mut parts: Vec<El> = Vec::new();
    let mut total_w = 0.0_f32;
    let mut total_h = m.card;

    for (i, item) in layout.items.iter().enumerate() {
        if i > 0 {
            parts.push(build_readonly_cable(theme, None, m.cable, &m));
            total_w += m.cable;
        }

        let piece = build_readonly_item(s, theme, graph, item, opts, &m, &pref_rules);
        total_w += piece.w;
        total_h = total_h.max(piece.h);
        parts.push(piece.el);
    }

    let content_w = total_w + 32.0;
    let strip = row().size(total_w, total_h).center_y().children(parts);
    let content = row()
        .min_w(content_w)
        .h(total_h + 38.0)
        .px(16.0)
        .pt(22.0)
        .pb(16.0)
        .center_y()
        .child(spacer())
        .child(strip)
        .child(spacer());

    let view_w = s.preset_details_chain_view_w;
    let overflows = view_w > 1.0 && content_w > view_w + 2.0;
    let max_scroll = (content_w - view_w).max(0.0);
    let scroll_k = scroll_key.to_string();
    let scroll_k_drag = scroll_k.clone();
    let scroll_k_l = scroll_k.clone();
    let scroll_k_r = scroll_k.clone();

    let viewport = row()
        .key(scroll_k)
        .w_full()
        .min_w(0.0)
        .min_h(118.0)
        .radius(10.0)
        .fill(theme.panel())
        .border(1.0, theme.modal_border())
        .scroll_x()
        .scroll_x_wheel(true)
        .scroll_edge_fade(20.0)
        .cursor(if overflows { Cursor::Grab } else { Cursor::Default })
        .on_layout_tx(|s: &mut AppState, r, tx| {
            let w = r[2];

            if (s.preset_details_chain_view_w - w).abs() > 1.0 {
                s.preset_details_chain_view_w = w;
            } else {
                tx.live_only();
            }
        })
        // A finger going up or down scrolls the dialog the chain is in.
        .touch_drag_axis(true)
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx| {
            let max_x = (content_w - s.preset_details_chain_view_w).max(0.0);

            if max_x <= 0.0 {
                return;
            }

            match d.phase {
                Phase::Down => {
                    s.preset_details_chain_drag_origin = Some((d.x, s.preset_details_chain_scroll_x));
                }
                Phase::Move => {
                    if let Some((start_x, start_scroll)) = s.preset_details_chain_drag_origin {
                        let next = (start_scroll + (start_x - d.x)).clamp(0.0, max_x);
                        s.preset_details_chain_scroll_x = next;
                        tx.scroll_to_x(&scroll_k_drag, next);
                    }
                }
                Phase::Up => {
                    s.preset_details_chain_drag_origin = None;
                }
            }
        })
        .child(content);

    if !overflows {
        return viewport;
    }

    let arrow_btn = |key: String, icon_name: &'static str, delta: f32, target_key: String| {
        el().key(key)
            .role("button")
            .focusable(true)
            .size(24.0, 24.0)
            .center()
            .radius(6.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                let next = (s.preset_details_chain_scroll_x + delta).clamp(0.0, max_scroll);
                s.preset_details_chain_scroll_x = next;
                tx.scroll_to(&target_key, next, 0.0);
            })
            .child(icon_el(&s.assets, icon_name, 12.0, theme.modal_text()))
    };

    col().w_full().min_w(0.0).gap(6.0).child(viewport).child(
        row()
            .w_full()
            .center_y()
            .gap(6.0)
            .child(arrow_btn(
                format!("{scroll_key}/scroll-l"),
                "ui-chevron-left",
                -220.0,
                scroll_k_l,
            ))
            .child(
                el().grow(1.0)
                    .min_w(0.0)
                    .h(4.0)
                    .radius(2.0)
                    .fill(set_alpha(theme.modal_text(), 0.10))
                    .child({
                        let frac = (view_w / content_w).clamp(0.12, 1.0);
                        let pos = if max_scroll > 0.0 {
                            (s.preset_details_chain_scroll_x / max_scroll).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        row()
                            .w_full()
                            .h_full()
                            .child(el().grow(pos * (1.0 - frac)).h_full())
                            .child(
                                el().grow(frac)
                                    .h_full()
                                    .radius(2.0)
                                    .fill(set_alpha(theme.accent(), 0.7)),
                            )
                            .child(el().grow((1.0 - pos) * (1.0 - frac)).h_full())
                    }),
            )
            .child(arrow_btn(
                format!("{scroll_key}/scroll-r"),
                "ui-chevron-right",
                220.0,
                scroll_k_r,
            )),
    )
}

fn build_readonly_item(
    s: &AppState,
    theme: &Theme,
    graph: &SignalGraph,
    item: &ChainItem,
    opts: &ReadOnlyChainOpts<'_>,
    m: &Metrics,
    pref_rules: &[crate::layouts::LayoutPreferenceRule],
) -> Piece {
    match item {
        ChainItem::Node { node_id } => build_readonly_node_card(s, theme, graph, node_id, opts, pref_rules),
        ChainItem::Parallel {
            split_node_id,
            join_node_id,
            branches,
            ..
        } => build_readonly_parallel_block(
            s,
            theme,
            graph,
            split_node_id,
            join_node_id,
            branches,
            opts,
            m,
            pref_rules,
        ),
    }
}

fn build_readonly_cable(theme: &Theme, branch: Option<Color>, w: f32, m: &Metrics) -> El {
    let h = m.card;
    let mid = h * 0.5;
    let route = branch.unwrap_or_else(|| theme.cable_colour());
    let head = Path::new()
        .move_to([w - 5.0, mid - 3.5])
        .line_to([w - 1.5, mid])
        .line_to([w - 5.0, mid + 3.5]);
    let shape = Shape::new()
        .view_box(w, h)
        .line(
            [1.5, mid],
            [w - 1.5, mid],
            CABLE_WIDTH,
            LineCap::Round,
            set_alpha(route, 0.55),
        )
        .stroke_path(&head, 1.5, LineCap::Round, route);
    canvas(shape).size(w, h)
}

#[allow(clippy::too_many_arguments)]
fn build_readonly_parallel_block(
    s: &AppState,
    theme: &Theme,
    graph: &SignalGraph,
    split_id: &str,
    join_id: &str,
    branches: &[ChainBranch],
    opts: &ReadOnlyChainOpts<'_>,
    m: &Metrics,
    pref_rules: &[crate::layouts::LayoutPreferenceRule],
) -> Piece {
    let cable_w = 24.0;
    let lanes: Vec<(Vec<Piece>, f32, f32)> = branches
        .iter()
        .map(|branch| {
            let pieces: Vec<Piece> = branch
                .items
                .iter()
                .map(|it| build_readonly_item(s, theme, graph, it, opts, m, pref_rules))
                .collect();
            let edge_count = branch.edges.len().max(pieces.len() + 1);
            let w = pieces.iter().map(|p| p.w).sum::<f32>() + edge_count as f32 * cable_w;
            let h = pieces.iter().map(|p| p.h).fold(m.card, f32::max);
            (pieces, w, h)
        })
        .collect();
    let lane_w = lanes.iter().map(|(_, w, _)| *w).fold(2.0 * cable_w, f32::max);
    let heights: Vec<f32> = lanes.iter().map(|(_, _, h)| h + 2.0 * LANE_PAD[1]).collect();

    let mut stack = col().gap(m.lane_gap);

    for (index, ((pieces, w, h), branch)) in lanes.into_iter().zip(branches).enumerate() {
        let colour = branch_colour(index);
        let (ground, alphas, outline) = if theme.is_light() {
            (
                argb(0xFFEBEEF5),
                [0.55, 0.45, 0.4],
                set_alpha(mix(argb(0xFF8094B4), colour, 0.3), 0.24),
            )
        } else {
            (
                argb(0xFF2E2E38),
                [0.28, 0.18, 0.12],
                set_alpha(mix(Color::WHITE, colour, 0.67), 0.17),
            )
        };
        let mut lane = row()
            .px(LANE_PAD[0])
            .center_y()
            .radius(6.0)
            .size(lane_w + 2.0 * LANE_PAD[0], h + 2.0 * LANE_PAD[1])
            .linear_gradient(
                FRAC_PI_2,
                [
                    (0.0, set_alpha(mix(ground, colour, 0.05), alphas[0])),
                    (0.42, set_alpha(ground, alphas[1])),
                    (1.0, set_alpha(ground, alphas[2])),
                ],
            )
            .border(1.0, outline);
        let spare = lane_w - w;
        let edge_count = branch.edges.len().max(pieces.len() + 1);
        let mut pieces = pieces.into_iter();

        for i in 0..edge_count {
            let last = i + 1 == edge_count;
            lane = lane.child(build_readonly_cable(
                theme,
                Some(colour),
                cable_w + if last { spare } else { 0.0 },
                m,
            ));

            if let Some(piece) = pieces.next() {
                lane = lane.child(piece.el);
            }
        }

        stack = stack.child(lane);
    }

    let gaps = heights.len().saturating_sub(1) as f32 * m.lane_gap;
    let h = heights.iter().sum::<f32>() + gaps + 2.0 * (m.box_pad[1] + 1.0);
    let box_w = lane_w + 2.0 * (LANE_PAD[0] + m.box_pad[0] + 1.0);
    let branch_box = el()
        .size(box_w, h)
        .px(m.box_pad[0] + 1.0)
        .py(m.box_pad[1] + 1.0)
        .radius(8.0)
        .fill(argb(0x145A5A68))
        .border(1.0, set_alpha(theme.border_medium(), 0.55))
        .border_dash(4.0, 3.0)
        .child(stack);

    let split = build_readonly_node_card(s, theme, graph, split_id, opts, pref_rules);
    let join = build_readonly_node_card(s, theme, graph, join_id, opts, pref_rules);
    let w = split.w + join.w + 2.0 * m.rail + box_w;
    let card_h = split.h.max(join.h);
    let inside = m.rail + 1.0 + m.box_pad[0] + LANE_PAD[0] + 1.5;
    let mut routes = Shape::new().view_box(w, h);
    let mut top = m.box_pad[1] + 1.0;
    let middles: Vec<f32> = heights
        .iter()
        .map(|lane_h| {
            let middle = top + lane_h * 0.5;
            top += lane_h + m.lane_gap;
            middle
        })
        .collect();

    for (spine, end) in [
        (split.w - m.tuck, split.w + inside),
        (w - join.w + m.tuck, w - join.w - inside),
    ] {
        for (index, path) in branch_routes(&middles, h * 0.5, card_h, spine, end)
            .into_iter()
            .enumerate()
        {
            routes = routes.stroke_path(&path, ROUTE_WIDTH, LineCap::Butt, set_alpha(branch_colour(index), 0.72));
        }
    }

    let el = el()
        .size(w, h)
        .child(canvas(routes).size(w, h).absolute(0.0, 0.0))
        .child(
            row()
                .size(w, h)
                .center_y()
                .child(split.el)
                .child(el().w(m.rail))
                .child(branch_box)
                .child(el().w(m.rail))
                .child(join.el),
        );
    Piece { el, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_break_between_segments_and_never_run_past_the_room() {
        let sizes = [(76.0, 72.0), (141.0, 72.0), (228.0, 86.0), (118.0, 72.0), (112.0, 72.0)];
        let lines = break_lines(&sizes, 450.0, 28.0);
        assert_eq!(
            lines,
            [
                Line {
                    segments: 0..3,
                    y: 0.0,
                    w: 445.0,
                    h: 86.0
                },
                Line {
                    segments: 3..5,
                    y: 114.0,
                    w: 230.0,
                    h: 72.0
                }
            ]
        );
    }

    #[test]
    fn a_segment_wider_than_the_room_has_a_line_to_itself() {
        let lines = break_lines(&[(76.0, 72.0), (900.0, 240.0), (112.0, 72.0)], 400.0, 28.0);
        assert_eq!(
            lines.iter().map(|l| l.segments.clone()).collect::<Vec<_>>(),
            [0..1, 1..2, 2..3]
        );
    }

    #[test]
    fn unwrapped_the_chain_is_one_line() {
        assert_eq!(break_lines(&[(500.0, 72.0); 9], f32::INFINITY, 28.0).len(), 1);
    }

    #[test]
    fn the_cable_back_meets_both_lines_and_crosses_between_them() {
        let lines = break_lines(&[(400.0, 86.0), (250.0, 200.0)], 450.0, 28.0);
        let corners = route_corners(&lines[0], &lines[1], GUTTER);
        assert_eq!(corners[0], [GUTTER + 400.0, 43.0]);
        assert_eq!(corners[5], [GUTTER, 114.0 + 100.0]);
        assert_eq!(corners[2][1], 86.0 + 14.0);
        // It stays on the strip, which is a gutter wider than its widest line at each side.
        assert!(corners.iter().all(|c| c[0] > 1.5 && c[0] < 400.0 + 2.0 * GUTTER - 1.5));
    }
}

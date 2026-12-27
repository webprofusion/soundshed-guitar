//! The layout designer's canvas: the draft as the effect panel draws it, by the panel's own code,
//! with everything on it to be picked, dragged and sized; or as a working preview.

use super::layout_element_props::{clamped_control_width, set_control_width};
use super::*;
use crate::app_state::{LayoutDesignerState, LayoutPick};
use crate::layouts::{EffectLayout, compute_layout_scale};
use crate::model::{EffectTypeInfo, GraphNode};
use crate::ui::layout_controls::{Canvas, placed_controls};
use crate::ui::layout_view;
use crate::ui::scroll_bar::ScrollBar;
use serde_json::Value;

const ZOOM_STEP: f32 = 0.25;
pub(super) const ZOOM_RANGE: (f32, f32) = (0.25, 3.0);
/// How far a press moves before it drags, in window points.
const DRAG_START: f32 = 2.0;
/// The least of a control or label that stays on the canvas while it is dragged.
const KEPT_ON_CANVAS: f64 = 60.0;
const MIN_OVERLAY: f64 = 16.0;

/// The panel sizes a layout can be previewed at (`PREVIEW_PANELS`).
const PANELS: [(&str, f32, f32); 4] = [
    ("layouts.narrow", 360.0, 480.0),
    ("layouts.laptop", 760.0, 520.0),
    ("layouts.desktop", 1200.0, 700.0),
    ("layouts.large", 1800.0, 1000.0),
];

pub(super) fn set_zoom(s: &mut AppState, zoom: f32) {
    s.layout_designer.zoom = zoom.clamp(ZOOM_RANGE.0, ZOOM_RANGE.1);
}

pub(super) fn step_zoom(s: &mut AppState, up: bool) {
    let by = if up { ZOOM_STEP } else { -ZOOM_STEP };
    set_zoom(s, s.layout_designer.zoom + by);
}

/// Full size, or the largest step that shows all of a larger layout.
pub(super) fn zoom_to_fit(s: &AppState) -> f32 {
    let [w, h] = canvas_size(&s.layout_designer.doc);
    let room = layout_designer::canvas_room(s);
    let fit = (room[0] / w as f32).min(room[1] / h as f32);
    ((fit / ZOOM_STEP).floor() * ZOOM_STEP).clamp(ZOOM_RANGE.0, 1.0)
}

/// A node of the effect as it is when it is added, for drawing a layout no node shows.
pub(super) fn stand_in_node(effect_type: &str, blend_id: &str) -> GraphNode {
    let mut node = GraphNode {
        id: "layout-designer".to_string(),
        node_type: effect_type.to_string(),
        enabled: true,
        ..Default::default()
    };

    if !blend_id.is_empty() {
        node.config.insert("blendId".to_string(), blend_id.to_string());
    }

    node
}

/// The node a preview plays: the selected one, else the first of its type and blend.
fn preview_node<'a>(s: &'a AppState, effect_type: &str, blend_id: &str) -> Option<&'a GraphNode> {
    let fits = |n: &&GraphNode| {
        n.node_type.eq_ignore_ascii_case(effect_type)
            && (blend_id.is_empty() || crate::layouts::node_blend_id(n) == blend_id)
    };
    let graph = &s.client.active_preset.as_ref()?.graph;
    graph
        .find_node(&s.selected_node_id)
        .filter(fits)
        .or_else(|| graph.nodes.iter().find(fits))
}

/// Whether the preview's controls play a node of the preset.
pub(super) fn previews_live(s: &AppState) -> bool {
    let doc = &s.layout_designer.doc;
    preview_node(s, str_at(doc, "/effectType"), str_at(doc, "/blendId")).is_some()
}

/// The drawing of a layout by the panel's code, with nothing on it that can be pressed.
pub(super) fn still_canvas(s: &AppState, layout: &EffectLayout, scale: f32, theme: &Theme) -> El {
    let doc = &s.layout_designer.doc;
    let node = stand_in_node(str_at(doc, "/effectType"), str_at(doc, "/blendId"));
    let unknown = EffectTypeInfo::default();
    let info = s.client.find_effect_type(&node.node_type).unwrap_or(&unknown);
    layout_view::scaled_canvas(s, &node, info, layout, scale, theme, false).inert()
}

pub(super) fn build_layout_stage(s: &AppState, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let layout = parsed(ld);

    if !ld.preview {
        return edit_canvas(s, &layout, theme);
    }

    let (effect_type, blend) = (str_at(&ld.doc, "/effectType"), str_at(&ld.doc, "/blendId"));

    // With the effect in the preset, the preview's controls play it.
    match (
        preview_node(s, effect_type, blend),
        s.client.find_effect_type(effect_type),
    ) {
        (Some(node), Some(info)) => layout_view::scaled_canvas(s, node, info, &layout, ld.zoom, theme, true),
        _ => still_canvas(s, &layout, ld.zoom, theme),
    }
}

fn edit_canvas(s: &AppState, layout: &EffectLayout, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let k = ld.zoom;
    let (w, h) = (layout.width, layout.height);
    let own = layout_view::layout_theme(layout, theme);
    let mut inner = el()
        .absolute(0.0, 0.0)
        .size(w, h)
        .origin(0.0, 0.0)
        .scale_xy(k, k)
        .child(
            el().absolute(0.0, 0.0)
                .size(w, h)
                .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
                    let scale = tx.scale();

                    if (s.layout_designer.canvas_w - r[2]).abs() < 0.01 && s.layout_designer.pixel_ratio == scale {
                        tx.live_only();
                    } else {
                        s.layout_designer.canvas_w = r[2];
                        s.layout_designer.pixel_ratio = scale;
                    }
                }),
        )
        .children(layout_art::background_layers(s, layout, k));

    if ld.show_grid {
        inner = inner.child(grid(grid_size(&ld.doc) as f32, w, h, k, theme));
    }

    for (i, ov) in layout.overlays.iter().enumerate() {
        let pick = LayoutPick::Overlay(i);
        let look = layout_view::overlay_look(s, el().absolute(0.0, 0.0).size(ov.width, ov.height), ov, k);
        let mut placed = placed_at(ov.x, ov.y, pick, k)
            .size(ov.width, ov.height)
            .child(look.inert());

        if ov.toggle_bypass_on_click {
            placed = placed.child(
                el().absolute(2.0, 2.0)
                    .px(4.0)
                    .py(1.0)
                    .radius(3.0)
                    .fill(argb(0xCC10131A))
                    .child(
                        text(tr("layouts.pwr"))
                            .font(theme.ui_font(8.0, 700.0))
                            .color(Color::WHITE),
                    )
                    .inert(),
            );
        }

        inner = inner.child(framed(placed, ld.selected == pick, k, theme));

        if ld.selected == pick {
            inner = inner.children(
                CORNERS
                    .iter()
                    .map(|c| corner(*c, i, [ov.x, ov.y, ov.width, ov.height], k, theme)),
            );
        }
    }

    inner = if layout.use_default_controls {
        // Only the controls: the backdrop is there already.
        let only = EffectLayout {
            backgrounds: Vec::new(),
            overlays: Vec::new(),
            text_labels: Vec::new(),
            ..layout.clone()
        };
        inner.child(still_canvas(s, &only, 1.0, theme).absolute(0.0, 0.0))
    } else {
        inner.children((0..layout.controls.len()).flat_map(|i| control(s, layout, i, k, &own)))
    };

    for (i, tl) in layout.text_labels.iter().enumerate() {
        let pick = LayoutPick::Label(i);

        if let Some((at, typed)) = &ld.label_edit
            && *at == i
        {
            inner = inner.child(label_field(typed, tl, &own, theme));
            continue;
        }

        let look = layout_view::text_label(tl, &own, f32::INFINITY)
            .key(format!("ld/words/{i}"))
            .inert()
            .on_layout_tx(measured(pick));
        let placed = drag_box(ld, tl.x, tl.y, pick, k);
        inner = inner.child(look);
        inner = inner.child(framed(placed, ld.selected == pick, k, theme));
    }

    el().key("ld/canvas")
        .size((w * k).round(), (h * k).round())
        .radius(8.0 * k)
        .clip_rounded(8.0 * k)
        .fill(set_alpha(Color::BLACK, 0.25))
        .on_press(|s: &mut AppState| {
            // The top background covers the canvas; with none, it is the layout that is pressed.
            let top = s.layout_designer.doc["backgrounds"]
                .as_array()
                .and_then(|layers| (0..layers.len()).max_by_key(|i| layers[*i]["layerIndex"].as_i64().unwrap_or(0)));
            select(s, top.map_or(LayoutPick::Layout, LayoutPick::Background));
        })
        .child(inner)
}

fn grid(step: f32, w: f32, h: f32, k: f32, theme: &Theme) -> El {
    // Lines closer than a few points are a tint, not a grid.
    let mut step = step.max(1.0);

    while step * k < 5.0 {
        step *= 2.0;
    }

    let ink = set_alpha(theme.text(), 0.1);
    let line = 1.0 / k;
    let mut shape = rune::Shape::new().view_box(w, h);
    let mut at = step;

    while at < w {
        shape = shape.line([at, 0.0], [at, h], line, rune::LineCap::Butt, ink);
        at += step;
    }

    at = step;

    while at < h {
        shape = shape.line([0.0, at], [w, at], line, rune::LineCap::Butt, ink);
        at += step;
    }

    rune::canvas(shape).absolute(0.0, 0.0).size(w, h).inert()
}

fn control(s: &AppState, layout: &EffectLayout, i: usize, k: f32, theme: &Theme) -> [El; 2] {
    let ld = &*s.layout_designer;
    let pick = LayoutPick::Control(i);
    let mut alone = layout.controls[i].clone();
    let (x, y) = (alone.x, alone.y);
    (alone.x, alone.y) = (0.0, 0.0);
    let key = alone.param_key.clone();
    let own_label = alone.label_override.clone();
    let resource = is_resource_control(&ld.doc["controls"][i]);
    // The panel's own drawing of it, from a layout that places nothing else.
    let single = EffectLayout {
        width: (layout.width - x).max(0.0),
        controls: vec![alone],
        backgrounds: Vec::new(),
        overlays: Vec::new(),
        text_labels: Vec::new(),
        raw_json: Value::Null,
        ..layout.clone()
    };
    let node = stand_in_node(str_at(&ld.doc, "/effectType"), str_at(&ld.doc, "/blendId"));
    let drawn = s.client.find_effect_type(&node.node_type).and_then(|info| {
        let cv = Canvas {
            layout: &single,
            scale: k,
            // The author sees the sizes as they are given.
            drawn: f32::INFINITY,
        };
        placed_controls(s, &node, info, cv, theme).pop()
    });
    let missing = drawn.is_none();
    let mut placed = drag_box(ld, x, y, pick, k);
    let drawn = drawn.unwrap_or_else(|| {
        // The panel draws nothing for it, but it can still be picked and removed.
        el().px(8.0).py(6.0).radius(5.0).fill(argb(0x99301818)).child(
            text(if own_label.is_empty() { key } else { own_label })
                .font(theme.ui_font(10.0, 600.0))
                .color(Color::WHITE),
        )
    });
    // Keyed, since a measure is only told again when it differs from the same element's last one.
    let drawn = drawn
        .key(format!("ld/drawn/{i}"))
        .absolute(x.round(), y.round())
        .inert()
        .on_layout_tx(measured(pick));

    if missing {
        placed = placed.help(tr("layouts.notShownInThePanel"));
    }

    let picked = ld.selected == pick;

    if picked && resource {
        placed = placed.child(width_handle(i, k, theme));
    }

    [drawn, framed(placed, picked, k, theme)]
}

/// The box a control or a label is dragged by, as large as the panel's drawing of it.
fn drag_box(ld: &LayoutDesignerState, x: f32, y: f32, pick: LayoutPick, k: f32) -> El {
    let [w, h] = ld.sizes.get(&pick).copied().unwrap_or([48.0, 48.0]);
    placed_at(x, y, pick, k).size(w.max(12.0), h.max(12.0))
}

/// The box an element is dragged by, at its place on the canvas.
fn placed_at(x: f32, y: f32, pick: LayoutPick, k: f32) -> El {
    let (kind, i) = match pick {
        LayoutPick::Control(i) => ("ctrl", i),
        LayoutPick::Label(i) => ("lbl", i),
        LayoutPick::Overlay(i) => ("ov", i),
        LayoutPick::Background(i) => ("bg", i),
        LayoutPick::Layout => ("layout", 0),
    };

    el().key(format!("ld/{kind}/{i}"))
        .absolute(x.round(), y.round())
        .cursor(Cursor::Grab)
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => begin_drag(s, pick),
            Phase::Move => {
                if d.dx.abs().max(d.dy.abs()) >= DRAG_START {
                    let by = [f64::from(d.dx / k), f64::from(d.dy / k)];
                    move_picked(&mut s.layout_designer, pick, by, tx.mods().alt);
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
}

/// Puts an element `by` from where its drag started, on the grid unless it is placed `freely`.
fn move_picked(ld: &mut LayoutDesignerState, pick: LayoutPick, by: [f64; 2], freely: bool) {
    let Some(from) = &ld.drag_from else { return };
    let (x, y) = position(from, pick);
    let place = |v: f64| if freely { v.round() } else { snap(from, v) };
    let [w, h] = canvas_size(from);
    let at = pick_ptr(pick);
    let size = |axis: &str| match pick {
        LayoutPick::Overlay(_) => num_at(from, &format!("{at}/size/{axis}")).unwrap_or(KEPT_ON_CANVAS),
        _ => KEPT_ON_CANVAS,
    };
    let x = place(x + by[0]).min(w - size("width")).max(0.0);
    let y = place(y + by[1]).min(h - size("height")).max(0.0);
    put(&mut ld.doc, &format!("{at}/position"), Some(point(x, y)));
}

fn measured(pick: LayoutPick) -> impl Fn(&mut AppState, [f32; 4], &mut Tx) {
    move |s, r, tx| {
        let ld = &mut s.layout_designer;
        // Measured in the window, zoom and all; the canvas's width there tells how much that is.
        let whole = canvas_size(&ld.doc)[0] as f32;
        let per = if ld.canvas_w > 0.0 { whole / ld.canvas_w } else { 1.0 };
        let size = [r[2] * per, r[3] * per];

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

/// An outline to find an element by: strong for the one that is picked.
fn framed(placed: El, picked: bool, k: f32, theme: &Theme) -> El {
    let (width, ink) = if picked {
        (2.0 / k, theme.accent())
    } else {
        (1.0 / k, set_alpha(Color::WHITE, 0.18))
    };
    placed.child(
        el().absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .radius(3.0 / k)
            .border(width, ink)
            .inert(),
    )
}

/// The corners of a rectangle, as which of its edges each one moves.
const CORNERS: [(bool, bool); 4] = [(true, true), (false, true), (true, false), (false, false)];

fn handle(x: f32, y: f32, k: f32, theme: &Theme) -> El {
    let d = 10.0 / k;
    el().absolute(x - d * 0.5, y - d * 0.5)
        .size(d, d)
        .radius(2.0 / k)
        .fill(theme.accent())
        .border(1.0 / k, Color::WHITE)
}

fn corner((left, top): (bool, bool), i: usize, [x, y, w, h]: [f32; 4], k: f32, theme: &Theme) -> El {
    let (at_x, at_y) = (if left { x } else { x + w }, if top { y } else { y + h });
    handle(at_x, at_y, k, theme)
        .key(format!(
            "ld/ov/{i}/{}{}",
            if top { "t" } else { "b" },
            if left { "l" } else { "r" }
        ))
        .cursor(if left == top {
            Cursor::ResizeNwse
        } else {
            Cursor::ResizeNesw
        })
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => begin_drag(s, LayoutPick::Overlay(i)),
            Phase::Move => {
                if d.dx.abs().max(d.dy.abs()) >= DRAG_START {
                    let by = [f64::from(d.dx / k), f64::from(d.dy / k)];
                    size_overlay(&mut s.layout_designer, i, (left, top), by, tx.mods().alt);
                }
            }
            Phase::Up => end_drag(&mut s.layout_designer, d.cancelled()),
        })
}

/// Moves one corner of a rectangle `by`, with the opposite one held.
fn size_overlay(ld: &mut LayoutDesignerState, i: usize, (left, top): (bool, bool), by: [f64; 2], freely: bool) {
    let Some(from) = &ld.drag_from else { return };
    let at = format!("/overlays/{i}");
    let (x, y) = position(from, LayoutPick::Overlay(i));
    let size = |axis: &str| num_at(from, &format!("{at}/size/{axis}")).unwrap_or(MIN_OVERLAY);
    let place = |v: f64| if freely { v.round() } else { snap(from, v) };
    let canvas = canvas_size(from);
    // One axis: the edge that moves, held a least size from the other and on the canvas.
    let axis = |low: f64, size: f64, by: f64, moves_low: bool, canvas: f64| {
        let high = low + size;

        if moves_low {
            let low = place(low + by).min(high - MIN_OVERLAY).max(0.0);
            (low, high - low)
        } else {
            (low, place(high + by).min(canvas).max(low + MIN_OVERLAY) - low)
        }
    };
    let (x, w) = axis(x, size("width"), by[0], left, canvas[0]);
    let (y, h) = axis(y, size("height"), by[1], top, canvas[1]);
    put(&mut ld.doc, &format!("{at}/position"), Some(point(x, y)));
    put(
        &mut ld.doc,
        &format!("{at}/size"),
        Some(json!({
            "width": super::layout_serialization::num(w),
            "height": super::layout_serialization::num(h),
        })),
    );
}

/// The handle on a selector's right edge that sets the room for its name.
fn width_handle(i: usize, k: f32, theme: &Theme) -> El {
    let d = 8.0 / k;
    let ptr = format!("/controls/{i}");
    row()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center_y()
        .child(spacer())
        .child(
            el().key(format!("ld/ctrl/{i}/w"))
                .size(d, d * 2.5)
                .radius(2.0 / k)
                .fill(theme.accent())
                .border(1.0 / k, Color::WHITE)
                .help(tr("layouts.dragToSetTheWidth"))
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        begin_drag(s, LayoutPick::Control(i));
                        let drawn = s.layout_designer.sizes.get(&LayoutPick::Control(i));
                        d.data = drawn.map_or(0.0, |w| w[0]);
                    }
                    Phase::Move if d.dx.abs() >= DRAG_START => {
                        let w = f64::from(d.data + d.dx / k);
                        let ld = &mut s.layout_designer;
                        let w = if tx.mods().alt { w } else { snap(&ld.doc, w) };
                        let w = clamped_control_width(&ld.doc, &ptr, w);
                        set_control_width(&mut ld.doc, &ptr, Some(w));
                    }
                    Phase::Move => {}
                    Phase::Up => end_drag(&mut s.layout_designer, d.cancelled()),
                }),
        )
}

/// A text label being typed in, where it is on the canvas.
fn label_field(typed: &TextEdit, tl: &LayoutTextLabel, own: &Theme, theme: &Theme) -> El {
    let font = own.ui_font(tl.font_size.max(1.0), if tl.bold { 700.0 } else { 400.0 });
    el().absolute(tl.x.round(), tl.y.round())
        .min_w(80.0)
        .radius(3.0)
        .fill(theme.input())
        .border(1.0, theme.accent())
        .child(
            text_input(typed, layout_art::with_font_family(font, &tl.font_family))
                .key("ld/label-edit")
                .single_line()
                .label(tr("layouts.text"))
                .help(tr("layouts.text"))
                .color(layout_art::css_color(&tl.color).unwrap_or(own.text()))
                .min_w(80.0)
                .on_edit_opt(|s: &mut AppState| s.layout_designer.label_edit.as_mut().map(|e| &mut *e.1))
                .on_submit(|s: &mut AppState, tx: &mut Tx| {
                    commit_label_edit(s);
                    tx.blur();
                })
                .on_focus_lost(|s: &mut AppState, _| commit_label_edit(s)),
        )
}

/// Moves the picked element to an edge or the middle of the canvas.
pub(super) fn align_selected(s: &mut AppState, edge: &str) {
    let ld = &s.layout_designer;
    let pick = ld.selected;
    let at = pick_ptr(pick);

    let size = match pick {
        LayoutPick::Overlay(_) => {
            ["width", "height"].map(|a| num_at(&ld.doc, &format!("{at}/size/{a}")).unwrap_or(0.0))
        }
        LayoutPick::Control(_) | LayoutPick::Label(_) => match ld.sizes.get(&pick) {
            Some(drawn) => drawn.map(f64::from),
            None => return,
        },
        _ => return,
    };

    let (x, y) = aligned(edge, position(&ld.doc, pick), size, canvas_size(&ld.doc));
    edit(s, "", |doc| put(doc, &format!("{at}/position"), Some(point(x, y))));
}

fn aligned(edge: &str, (x, y): (f64, f64), [w, h]: [f64; 2], canvas: [f64; 2]) -> (f64, f64) {
    let (x, y) = match edge {
        "left" => (0.0, y),
        "center" => (((canvas[0] - w) / 2.0).round(), y),
        "right" => ((canvas[0] - w).round(), y),
        "top" => (x, 0.0),
        "middle" => (x, ((canvas[1] - h) / 2.0).round()),
        _ => (x, (canvas[1] - h).round()),
    };

    (x.max(0.0), y.max(0.0))
}

/// The layout in a panel of a chosen size, over the designer.
pub(super) fn build_size_preview(s: &AppState, theme: &Theme) -> Option<El> {
    let open = s.layout_designer.size_preview?.min(PANELS.len() - 1);
    let layout = parsed(&s.layout_designer);
    let (_, w, h) = PANELS[open];
    let landed = compute_layout_scale(layout.width, layout.height, w, h, &layout.scaling);
    let bar = |out: El| {
        out.children(PANELS.iter().enumerate().map(|(i, (name, w, h))| {
            skinned_button(
                &format!("ld/size/{i}"),
                theme,
                &s.assets,
                if i == open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(&format!("{} {w:.0} × {h:.0}", tr(name))),
                None,
                26.0,
                10.0,
                false,
                move |s| s.layout_designer.size_preview = Some(i),
            )
        }))
    };
    let drawn = still_canvas(s, &layout, landed.scale, theme);
    let mut line = row().w_full();

    if landed.centred {
        line = line.justify_center();
    }

    if landed.overflows {
        line = line.scroll_x();
    }

    let scale = format!("{:.0}", landed.scale * 100.0);
    let ratio = (s.layout_designer.pixel_ratio * 100.0).round() / 100.0;
    let report = tr_args(
        "layouts.drawnAtOnAScreen",
        &[("scale", &scale), ("pixelRatio", &ratio), ("count", &"")],
    );
    Some(
        col()
            .key("ld/size-preview")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .padding(16.0)
            .gap(12.0)
            .fill(theme.modal_bg())
            .on_press(|_: &mut AppState| {})
            .child(
                bar(row().w_full().gap(8.0).center_y().flex_wrap().child(
                    text(tr("layouts.previewAtPanelSize2"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                ))
                .child(
                    text(report)
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(skinned_button(
                    "ld/size-x",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| s.layout_designer.size_preview = None,
                )),
            )
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .key("ld/size-scroll")
                    .scroll_with_bar(theme)
                    .child(
                        row().w_full().min_w(0.0).scroll_x().child(
                            col()
                                .size(w, h)
                                .fill(theme.surface())
                                .border(1.0, theme.modal_border())
                                .key("ld/size-stage")
                                .scroll_with_bar(theme)
                                .child(line.child(drawn)),
                        ),
                    ),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn designer() -> LayoutDesignerState {
        let doc = json!({
            "dimensions": { "width": 400, "height": 300 },
            "overlays": [{ "position": { "x": 40, "y": 40 }, "size": { "width": 160, "height": 100 } }],
            "textLabels": [{ "position": { "x": 8, "y": 8 } }]
        });
        LayoutDesignerState {
            drag_from: Some(doc.clone()),
            doc,
            ..Default::default()
        }
    }

    #[test]
    fn a_drag_snaps_stays_on_the_canvas_and_goes_free_with_alt() {
        let mut ld = designer();
        move_picked(&mut ld, LayoutPick::Overlay(0), [13.0, 3.0], false);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 56, "y": 40 }));
        move_picked(&mut ld, LayoutPick::Overlay(0), [13.0, 3.0], true);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 53, "y": 43 }));
        move_picked(&mut ld, LayoutPick::Overlay(0), [999.0, -999.0], false);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 240, "y": 0 }));
    }

    #[test]
    fn a_corner_holds_the_one_opposite() {
        let mut ld = designer();
        size_overlay(&mut ld, 0, (true, true), [16.0, 16.0], false);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 56, "y": 56 }));
        assert_eq!(ld.doc["overlays"][0]["size"], json!({ "width": 144, "height": 84 }));
        size_overlay(&mut ld, 0, (true, true), [900.0, 900.0], false);
        assert_eq!(ld.doc["overlays"][0]["size"], json!({ "width": 16, "height": 16 }));
        size_overlay(&mut ld, 0, (false, false), [900.0, 900.0], false);
        assert_eq!(ld.doc["overlays"][0]["position"], json!({ "x": 40, "y": 40 }));
        assert_eq!(ld.doc["overlays"][0]["size"], json!({ "width": 360, "height": 260 }));
    }

    #[test]
    fn aligning_uses_the_drawn_size() {
        let at = |edge| aligned(edge, (5.0, 6.0), [101.0, 40.0], [400.0, 300.0]);
        assert_eq!(at("left"), (0.0, 6.0));
        assert_eq!(at("center"), (150.0, 6.0));
        assert_eq!(at("right"), (299.0, 6.0));
        assert_eq!(at("middle"), (5.0, 130.0));
        assert_eq!(at("bottom"), (5.0, 260.0));
        assert_eq!(aligned("right", (5.0, 6.0), [900.0, 40.0], [400.0, 300.0]), (0.0, 6.0));
    }
}

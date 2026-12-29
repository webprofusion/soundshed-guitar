//! The layout designer's canvas: the draft as the effect panel draws it, by the panel's own code,
//! under boxes that everything on it is picked and dragged by; or as a working preview.

use super::layout_drag::{corners, drag_box, groups_measured, measured, width_handle};
use super::layout_geometry::Area;
use super::*;
use crate::app_state::LayoutPick;
use crate::layouts::EffectLayout;
use crate::model::{EffectTypeInfo, GraphNode};
use crate::ui::layout_controls::{Canvas, placed_controls};
use crate::ui::layout_view::{self, ControlsPart};
use rune::{LineCap, Shape};
use serde_json::Value;

/// How far a guide goes past the canvas, in window points.
const GUIDE_PAST: f32 = 6.0;
const GUIDE_INK: u32 = 0xE6FF_46AA;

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

fn draft_node(s: &AppState) -> GraphNode {
    let doc = &s.layout_designer.doc;
    stand_in_node(str_at(doc, "/effectType"), str_at(doc, "/blendId"))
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
    let node = draft_node(s);
    let unknown = EffectTypeInfo::default();
    let info = s.client.find_effect_type(&node.node_type).unwrap_or(&unknown);
    layout_view::scaled_canvas(s, &node, info, layout, scale, theme, false).inert()
}

pub(super) fn build_layout_stage(s: &AppState, theme: &Theme) -> El {
    let ld = &*s.layout_designer;
    let layout = parsed(ld);
    let k = layout_viewport::view(ld).zoom;

    if !ld.preview {
        return edit_canvas(s, &layout, k, theme);
    }

    let (effect_type, blend) = (str_at(&ld.doc, "/effectType"), str_at(&ld.doc, "/blendId"));

    // With the effect in the preset, the preview's controls play it.
    match (
        preview_node(s, effect_type, blend),
        s.client.find_effect_type(effect_type),
    ) {
        (Some(node), Some(info)) => layout_view::scaled_canvas(s, node, info, &layout, k, theme, true),
        _ => still_canvas(s, &layout, k, theme),
    }
}

/// The layout without what is put on it, for drawing one part of it as the panel does.
fn bare(layout: &EffectLayout) -> EffectLayout {
    EffectLayout {
        backgrounds: Vec::new(),
        overlays: Vec::new(),
        text_labels: Vec::new(),
        controls: Vec::new(),
        raw_json: Value::Null,
        ..layout.clone()
    }
}

fn edit_canvas(s: &AppState, layout: &EffectLayout, k: f32, theme: &Theme) -> El {
    let (w, h) = (layout.width, layout.height);
    let (width, height) = ((w * k).round(), (h * k).round());
    let zoomed = || el().absolute(0.0, 0.0).size(w, h).origin(0.0, 0.0).scale_xy(k, k);
    el().key("ld/canvas")
        .size(width, height)
        .child(
            el().absolute(0.0, 0.0)
                .size(width, height)
                .radius(8.0 * k)
                .clip_rounded(8.0 * k)
                .fill(set_alpha(Color::BLACK, 0.25))
                .border(1.0, theme.modal_border())
                .child(zoomed().children(drawing(s, layout, k, theme)))
                .inert(),
        )
        // Over the drawing and not cut off at its edge, as handles and guides reach past it.
        .child(zoomed().children(marks(s, layout, k, theme)))
}

/// Whether the panel hides a rectangle while the effect is on, as it is drawn here.
fn is_hidden(mode: &str) -> bool {
    mode == "bypassed"
}

/// What is on the layout as the panel draws it, back to front.
fn drawing(s: &AppState, layout: &EffectLayout, k: f32, theme: &Theme) -> Vec<El> {
    let ld = &*s.layout_designer;
    let (w, h) = (layout.width, layout.height);
    let own = layout_view::layout_theme(layout, theme);
    let mut out = vec![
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
    ];
    out.extend(layout_art::background_layers(s, layout, k));

    if ld.show_grid {
        out.push(grid(grid_size(&ld.doc) as f32, w, h, k, theme));
    }

    for (i, ov) in layout.overlays.iter().enumerate() {
        // One the effect hides is drawn while it is worked on.
        if !is_hidden(&ov.visibility_mode) || ld.selected == LayoutPick::Overlay(i) {
            let place = el().absolute(ov.x.round(), ov.y.round()).size(ov.width, ov.height);
            out.push(layout_view::overlay_look(s, place, ov, k));
        }

        if ov.toggle_bypass_on_click {
            out.push(power_badge(ov.x, ov.y, theme));
        }
    }

    if layout.use_default_controls {
        out.push(standard_controls(s, layout, k, &own));
    } else {
        out.extend((0..layout.controls.len()).map(|i| control(s, layout, i, k, &own)));
    }

    for (i, tl) in layout.text_labels.iter().enumerate() {
        if ld.label_edit.as_ref().is_none_or(|(at, _)| *at != i) {
            out.push(
                layout_view::text_label(tl, &own, f32::INFINITY)
                    .key(format!("ld/words/{i}"))
                    .on_layout_tx(measured(LayoutPick::Label(i))),
            );
        }
    }

    out
}

fn power_badge(x: f32, y: f32, theme: &Theme) -> El {
    el().absolute(x.round() + 2.0, y.round() + 2.0)
        .px(4.0)
        .py(1.0)
        .radius(3.0)
        .fill(argb(0xCC10131A))
        .child(
            text(tr("layouts.pwr"))
                .font(theme.ui_font(8.0, 700.0))
                .color(Color::WHITE),
        )
}

/// The boxes, handles and guides over the drawing, back to front.
fn marks(s: &AppState, layout: &EffectLayout, k: f32, theme: &Theme) -> Vec<El> {
    let ld = &*s.layout_designer;
    let area = |pick| Area::new(position(&ld.doc, pick), drawn_size(ld, &ld.doc, pick));
    let boxed = |pick, hidden| drag_box(ld, area(pick), pick, k, hidden, theme);
    let mut out: Vec<El> = layout
        .overlays
        .iter()
        .enumerate()
        .map(|(i, ov)| boxed(LayoutPick::Overlay(i), is_hidden(&ov.visibility_mode)))
        .collect();

    if layout.use_default_controls {
        out.push(boxed(LayoutPick::StandardControls, false));
    } else {
        for (i, c) in layout.controls.iter().enumerate() {
            let mark = boxed(LayoutPick::Control(i), false);
            out.push(if panel_draws(s, &c.param_key) {
                mark
            } else {
                mark.help(tr("layouts.thisEffectHasNoSuch"))
            });
        }
    }

    for (i, tl) in layout.text_labels.iter().enumerate() {
        out.push(match &ld.label_edit {
            Some((at, typed)) if *at == i => {
                let own = layout_view::layout_theme(layout, theme);
                label_field(typed, tl, &own, theme)
            }
            _ => boxed(LayoutPick::Label(i), false),
        });
    }

    match ld.selected {
        pick @ (LayoutPick::Overlay(_) | LayoutPick::StandardControls) => {
            out.extend(corners(area(pick), pick, k, theme));
        }
        pick @ LayoutPick::Control(i) if ld.doc["controls"].get(i).is_some_and(is_resource_control) => {
            out.push(width_handle(area(pick), i, k, theme));
        }
        _ => {}
    }

    out.extend(guides(ld.guides, [layout.width, layout.height], k));
    out
}

fn guides(at: [Option<f64>; 2], [w, h]: [f32; 2], k: f32) -> Option<El> {
    if at == [None; 2] {
        return None;
    }

    let (past, ink) = (GUIDE_PAST / k, argb(GUIDE_INK));
    let (wide, tall) = (w + past * 2.0, h + past * 2.0);
    let mut shape = Shape::new().view_box(wide, tall);

    if let Some(x) = at[0] {
        let x = x as f32 + past;
        shape = shape.line([x, 0.0], [x, tall], 1.0 / k, LineCap::Butt, ink);
    }

    if let Some(y) = at[1] {
        let y = y as f32 + past;
        shape = shape.line([0.0, y], [wide, y], 1.0 / k, LineCap::Butt, ink);
    }

    Some(
        rune::canvas(shape)
            .key("ld/guides")
            .absolute(-past, -past)
            .size(wide, tall)
            .inert(),
    )
}

fn grid(step: f32, w: f32, h: f32, k: f32, theme: &Theme) -> El {
    // Lines closer than a few points are a tint, not a grid.
    let mut step = step.max(1.0);

    while step * k < 5.0 {
        step *= 2.0;
    }

    let ink = set_alpha(theme.text(), 0.1);
    let line = 1.0 / k;
    let mut shape = Shape::new().view_box(w, h);
    let mut at = step;

    while at < w {
        shape = shape.line([at, 0.0], [at, h], line, LineCap::Butt, ink);
        at += step;
    }

    at = step;

    while at < h {
        shape = shape.line([0.0, at], [w, at], line, LineCap::Butt, ink);
        at += step;
    }

    rune::canvas(shape).absolute(0.0, 0.0).size(w, h)
}

fn standard_controls(s: &AppState, layout: &EffectLayout, k: f32, theme: &Theme) -> El {
    let node = draft_node(s);
    let unknown = EffectTypeInfo::default();
    let info = s.client.find_effect_type(&node.node_type).unwrap_or(&unknown);
    let only = bare(layout);
    let cv = Canvas {
        layout: &only,
        scale: k,
        drawn: f32::INFINITY,
    };
    layout_view::default_controls_in(s, &node, info, cv, theme, |part, controls| match part {
        ControlsPart::All => col()
            .key("ld/std-drawn")
            .on_layout_tx(measured(LayoutPick::StandardControls))
            .child(controls),
        ControlsPart::Groups => controls.key("ld/std-groups").on_layout_tx(groups_measured),
    })
}

/// Whether the effect has what a control is for; the panel draws nothing for one without.
pub(super) fn panel_draws(s: &AppState, key: &str) -> bool {
    s.layout_designer.resource_slots.iter().any(|r| r.key == key) || draft_params(s).iter().any(|p| p.key == key)
}

fn control(s: &AppState, layout: &EffectLayout, i: usize, k: f32, theme: &Theme) -> El {
    let mut alone = layout.controls[i].clone();
    let (x, y) = (alone.x, alone.y);
    (alone.x, alone.y) = (0.0, 0.0);
    let name = if alone.label_override.is_empty() {
        alone.param_key.clone()
    } else {
        alone.label_override.clone()
    };
    // The panel's own drawing of it, from a layout that places nothing else.
    let single = EffectLayout {
        width: (layout.width - x).max(0.0),
        controls: vec![alone],
        ..bare(layout)
    };
    let node = draft_node(s);
    let drawn = s.client.find_effect_type(&node.node_type).and_then(|info| {
        let cv = Canvas {
            layout: &single,
            scale: k,
            // The author sees the sizes as they are given.
            drawn: f32::INFINITY,
        };
        placed_controls(s, &node, info, cv, theme).pop()
    });
    drawn
        .unwrap_or_else(|| {
            // The panel draws nothing for it, but it can still be picked and removed.
            el().px(8.0)
                .py(6.0)
                .radius(5.0)
                .fill(argb(0x99301818))
                .child(text(name).font(theme.ui_font(10.0, 600.0)).color(Color::WHITE))
        })
        // Keyed, since a measure is only told again when it differs from the same element's last one.
        .key(format!("ld/drawn/{i}"))
        .absolute(x.round(), y.round())
        .on_layout_tx(measured(LayoutPick::Control(i)))
}

/// A text label being typed in, where it is on the canvas.
fn label_field(typed: &TextEdit, tl: &LayoutTextLabel, own: &Theme, theme: &Theme) -> El {
    let font = own.exact_font(tl.font_size.max(1.0), tl.weight);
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

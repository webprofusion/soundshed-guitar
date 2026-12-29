//! Draws a custom effect layout (`core/ui/ts/layoutRenderer.ts`, `layoutOverlay.ts`): a canvas of
//! fixed size, with everything on it in the canvas's own pixels, scaled as one to fit the panel.
//! Its controls are its own (`layout_controls`) or the effect's standard ones on its backdrop.

use crate::app_state::AppState;
use crate::i18n::tr;
use crate::layouts::*;
use crate::model::*;
use crate::theme::{ControlSkin, Theme, apply_control_box, color_to_argb};
use crate::ui::custom_effects::blend_knobs;
use crate::ui::effect_panel::build_main_advanced_tabs;
use crate::ui::layout_art::*;
use crate::ui::layout_controls::{Canvas, KNOB_SIZE, default_knob_art, placed_controls};
use crate::ui::node_resources::build_resource_slots;
use crate::ui::param_groups::{group_params, group_title, no_params_note, param_cell, visible_params};
use rune::{Color, Cursor, El, SurfaceFit, Tx, col, el, row, text};
use std::cell::RefCell;
use std::collections::HashMap;

/// The least the standard controls shrink to stay inside a layout's area for them.
const MIN_CONTROLS_FIT: f32 = 0.2;

/// What was measured on screen to fit a layout, each with what it was measured for.
#[derive(Clone, Debug, Default)]
pub struct LayoutFit {
    /// The layout's top edge in the window, for one that fits itself to the height.
    top: (String, f32),
    /// The size its standard controls are drawn at to stay inside their area.
    controls: (String, f32),
    /// The bottom of the scrolling panel around it.
    pub stage_bottom: f32,
}

/// True when the layout places a model or IR slot itself, so the panel need not.
pub fn layout_places_resource(layout: &EffectLayout) -> bool {
    !layout.use_default_controls
        && layout
            .controls
            .iter()
            .any(|c| c.binding_type == "resource" || c.param_key.starts_with(RESOURCE_KEY))
}

/// The theme a layout is drawn in: its own, or the panel's. A layout's own theme is laid over the
/// panel's, with boxes of its own that let the artwork show (`.custom-layout-backdrop.theme-*`).
pub fn layout_theme(layout: &EffectLayout, theme: &Theme) -> Theme {
    if layout.container_theme.is_empty() {
        return *theme;
    }

    let own = Theme::by_name(&layout.container_theme);
    let skin = kept_skin([skin_key(own.skin), skin_key(theme.skin), 0, 0], || {
        let mut skin = *own.skin;
        let mut boxed = |fill: u32, border: u32| {
            skin.group.fill_top = fill;
            skin.group.fill_bottom = fill;
            skin.group.border_colour = border;
        };

        match own.id() {
            "classic" => {
                boxed(0xcc3d2f25, 0x1ff5f1e8);
                skin.knob = theme.skin.knob;
                skin.label = theme.skin.label;
                skin.group_title = theme.skin.group_title;
                skin.value.family = theme.skin.value.family;
                skin.value.weight = theme.skin.value.weight;
            }
            "light" => boxed(0xffebeef5, 0xffc3cad8),
            _ => {}
        }

        skin
    });
    Theme { skin, ..own }
}

fn skin_key(skin: &'static ControlSkin) -> usize {
    std::ptr::from_ref(skin) as usize
}

/// The skin made for `key`, made once: a theme's skin is `'static`, and layouts ask every frame.
fn kept_skin(key: [usize; 4], make: impl FnOnce() -> ControlSkin) -> &'static ControlSkin {
    thread_local! {
        static MADE: RefCell<HashMap<[usize; 4], &'static ControlSkin>> = RefCell::new(HashMap::new());
    }

    MADE.with_borrow_mut(|made| *made.entry(key).or_insert_with(|| Box::leak(Box::new(make()))))
}

/// The layout for `node`, scaled to `avail_w`. In `fit` mode it also keeps to the panel's height.
pub fn build_custom_layout_view(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    layout: &EffectLayout,
    avail_w: f32,
    theme: &Theme,
) -> El {
    let fits_height = layout.scaling.mode == "fit";
    let top_for = format!(
        "{}/{}/{:.0}x{:.0}/{}",
        node.id,
        layout.layout_id,
        s.viewport[0],
        s.viewport[1],
        s.panel_zoom()
    );
    let avail_h = if fits_height && s.layout_fit.top.0 == top_for {
        (s.layout_fit.stage_bottom - s.layout_fit.top.1 - 8.0).max(1.0)
    } else {
        0.0
    };
    let placed = compute_layout_scale(layout.width, layout.height, avail_w, avail_h, &layout.scaling);
    let canvas = scaled_canvas(s, node, info, layout, placed.scale, theme, true);
    let mut outer = row().key(format!("cl-outer/{}", layout.layout_id)).w_full();

    if placed.centred {
        outer = outer.justify_center();
    }

    if placed.overflows {
        outer = outer.scroll_x();
    }

    if fits_height {
        outer = outer.on_layout_tx(move |s: &mut AppState, r, tx: &mut Tx| {
            // Measured once for a window size: scrolling the panel must not resize the layout.
            if s.layout_fit.top.0 == top_for || s.layout_fit.stage_bottom <= 0.0 {
                tx.live_only();
            } else {
                s.layout_fit.top = (top_for.clone(), r[1]);
            }
        });
    }

    outer.child(canvas)
}

/// The layout's canvas drawn at `scale`, taking up that much room.
pub fn scaled_canvas(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    layout: &EffectLayout,
    scale: f32,
    theme: &Theme,
    bypass_on_click: bool,
) -> El {
    let theme = &layout_theme(layout, theme);
    let cv = Canvas {
        layout,
        scale,
        drawn: scale * s.panel_zoom(),
    };
    let (clicked, seen): (Vec<_>, Vec<_>) = layout
        .overlays
        .iter()
        .enumerate()
        .partition(|(_, ov)| ov.toggle_bypass_on_click);
    let overlay = |(i, ov): (usize, &LayoutOverlay)| {
        overlay_el(s, node, ov, scale, bypass_on_click).map(|e| e.key(format!("cl-ov/{i}")))
    };
    let mut inner = el()
        .absolute(0.0, 0.0)
        .size(layout.width, layout.height)
        .origin(0.0, 0.0)
        .scale_xy(scale, scale)
        .children(background_layers(s, layout, scale))
        .children(seen.into_iter().filter_map(overlay));

    inner = if layout.use_default_controls {
        inner.child(default_controls(s, node, info, cv, theme))
    } else {
        inner.children(placed_controls(s, node, info, cv, theme))
    };

    let labels = layout.text_labels.iter().enumerate();
    inner = inner
        .children(labels.map(|(i, tl)| text_label(tl, theme, cv.drawn).key(format!("cl-lbl/{i}"))))
        // Above everything, so a footswitch is never covered by a label or a knob's box.
        .children(clicked.into_iter().filter_map(overlay));
    el().key(format!("custom-layout/{}/{}", node.id, layout.layout_id))
        .size((layout.width * scale).round(), (layout.height * scale).round())
        .radius(8.0 * scale)
        .clip_rounded(8.0 * scale)
        .child(inner)
}

/// A rectangle over the background: a tint, a picture, or a footswitch. One that is hidden in this
/// state is still pressed if it switches the effect.
fn overlay_el(s: &AppState, node: &GraphNode, ov: &LayoutOverlay, k: f32, bypass_on_click: bool) -> Option<El> {
    let visible = match ov.visibility_mode.as_str() {
        "enabled" => node.enabled,
        "bypassed" => !node.enabled,
        _ => true,
    };

    if !visible && !ov.toggle_bypass_on_click {
        return None;
    }

    let (w, h) = (ov.width.round(), ov.height.round());
    let mut out = el().absolute(ov.x.round(), ov.y.round()).size(w, h);

    if visible {
        out = overlay_look(s, out, ov, k);
    }

    if ov.toggle_bypass_on_click && bypass_on_click {
        let (nid, enabled) = (node.id.clone(), node.enabled);
        let help = tr(if enabled {
            "layouts.clickToBypassEffect"
        } else {
            "layouts.clickToEnableEffect"
        });
        out = out
            .role("button")
            .label(help)
            .help(help)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.proto.set_node_bypassed(&mut s.client, &nid, enabled);
            });
    }

    Some(out)
}

/// An overlay's colour, picture, corners and border on `out`, which has its size.
pub fn overlay_look(s: &AppState, out: El, ov: &LayoutOverlay, k: f32) -> El {
    let (w, h) = (ov.width.round(), ov.height.round());
    let mut out = out.radius(ov.border_radius);

    if ov.border_radius > 0.0 {
        out = out.clip_rounded(ov.border_radius);
    }

    if let Some(c) = overlay_color(&ov.background_color, ov.background_opacity) {
        out = out.fill(c);
    }

    if let Some(px) = layout_image(s, &ov.image_id, w.max(h) * k) {
        let fit = match ov.image_fit.as_str() {
            "cover" => SurfaceFit::Fill,
            "stretch" => SurfaceFit::Stretch,
            _ => SurfaceFit::Fit,
        };

        out = out.child(el().absolute(0.0, 0.0).size(w, h).pixels_fit(&px, fit));
    }

    match css_color(&ov.border_color) {
        Some(c) if ov.border_width > 0.0 => out.border(ov.border_width, c),
        _ => out,
    }
}

/// `size`, or what is 11 on screen for text drawn at `drawn` times its size, but no more than 1.6
/// times `size`, past which it would run into its neighbours (`layoutTextFloor.ts`).
pub fn readable_size(size: f32, drawn: f32) -> f32 {
    size.max((11.0 / drawn.max(0.01)).min(1.6 * size))
}

/// A line of text. `align` has nothing to align in, as the text starts at its position in both UIs.
/// Drawn at `drawn` times its size, it is held to one that can be read.
pub fn text_label(tl: &LayoutTextLabel, theme: &Theme, drawn: f32) -> El {
    let size = readable_size(tl.font_size.max(1.0), drawn);
    let font = theme.exact_font(size, tl.weight);
    text(tl.text.as_str())
        .font(with_font_family(font, &tl.font_family))
        .color(css_color(&tl.color).unwrap_or(theme.text_on_dark()))
        .absolute(tl.x.round(), tl.y.round())
}

/// `theme` with a layout's colours for the labels, group titles and values of its controls. A theme
/// holds its skin for good, so each pair of colours is made once and kept.
fn coloured_theme(theme: &Theme, label: Option<Color>, value: Option<Color>) -> Theme {
    if label.is_none() && value.is_none() {
        return *theme;
    }

    let packed = |c: Option<Color>, plain: u32| c.map_or(plain, color_to_argb);
    let label = packed(label, theme.skin.label.colour);
    let value = packed(value, theme.skin.value.colour);
    let skin = kept_skin([skin_key(theme.skin), 0, label as usize, value as usize], || {
        let mut skin = *theme.skin;
        skin.label.colour = label;
        skin.group_title.colour = label;
        skin.value.colour = value;
        skin
    });
    Theme { skin, ..*theme }
}

/// The effect's standard controls on a layout's backdrop: moved and scaled as the layout asks, in
/// its colours, and shrunk to its area for them when it has one.
fn default_controls(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, cv: Canvas, theme: &Theme) -> El {
    default_controls_in(s, node, info, cv, theme, |_, controls| controls)
}

/// The parts of the standard controls that can be told apart as they are drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ControlsPart {
    All,
    /// The groups, for controls that have nothing wider.
    Groups,
}

/// `default_controls` with what `part` makes of each part of them, inside their scale.
pub fn default_controls_in(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    cv: Canvas,
    theme: &Theme,
    part: impl Fn(ControlsPart, El) -> El,
) -> El {
    let layout = cv.layout;
    let own = coloured_theme(
        theme,
        css_color(&layout.control_label_color),
        css_color(&layout.control_value_color),
    );
    let theme = &own;
    let advanced = s.effect_tab_advanced && !layout.default_controls_main_only;
    let shown = visible_params(s, node, info, advanced);
    let (sx, sy) = layout.default_controls_scale;
    let fit_for = format!(
        "{}/{}/{advanced}/{}/{:?}/{sx}x{sy}",
        node.id,
        layout.layout_id,
        shown.len(),
        layout.default_controls_area,
    );

    let fit = match (&s.layout_fit.controls, layout.default_controls_area) {
        ((made_for, fit), Some(_)) if *made_for == fit_for => *fit,
        _ => 1.0,
    };

    let width = layout
        .default_controls_area
        .map_or(layout.width, |(w, _)| w / (sx * fit));
    let mut inner = col().w(width).gap(12.0);

    let slot = (info.resource_type == "nam" && node_blend_id(node).is_empty())
        .then(|| build_resource_slots(s, node, info, false, theme))
        .flatten();
    let has_slot = slot.is_some();
    inner = inner.children(slot);

    let has_tabs = info.parameters.iter().any(|p| p.advanced) && info.parameters.iter().any(|p| !p.advanced);

    if has_tabs && !layout.default_controls_main_only {
        inner = inner.child(build_main_advanced_tabs(s, theme));
    }

    let groups = default_groups(s, node, info, cv, shown, advanced, width, theme);
    let groups = if has_slot {
        groups
    } else {
        part(ControlsPart::Groups, groups)
    };
    inner = inner.child(row().w_full().child(groups));

    if let Some((_, area_h)) = layout.default_controls_area {
        // Keyed by its area, since a measure is only told again when it differs from the last one.
        inner = inner.key(format!("cl-std/{fit_for}"));
        inner = inner.on_layout_tx(move |s: &mut AppState, r, tx: &mut Tx| {
            // The rect may or may not include the scales around it, but its shape always tells.
            let tall = r[3] / r[2].max(1.0) * width * sy * fit;
            let next = shrunk_fit(fit, tall, area_h);

            if s.layout_fit.controls.0 == fit_for && (s.layout_fit.controls.1 - next).abs() < 0.001 {
                tx.live_only();
            } else {
                s.layout_fit.controls = (fit_for.clone(), next);
            }
        });
    }

    let (x, y) = layout.default_controls_offset;
    el().absolute(x.round(), y.round())
        .origin(0.0, 0.0)
        .scale_xy(sx * fit, sy * fit)
        .child(part(ControlsPart::All, inner))
}

/// The next size to try for controls that came out `tall` at `fit`, in an area `area_h` high.
/// Smaller controls also get more room across, so they lose height faster than they shrink.
fn shrunk_fit(fit: f32, tall: f32, area_h: f32) -> f32 {
    if tall <= area_h + 0.5 {
        return fit;
    }

    (fit * (area_h / tall).sqrt().min(0.985)).max(MIN_CONTROLS_FIT)
}

#[allow(clippy::too_many_arguments)]
fn default_groups(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    cv: Canvas,
    shown: Vec<&EffectParamInfo>,
    advanced: bool,
    width: f32,
    theme: &Theme,
) -> El {
    let blend = if advanced { Vec::new() } else { blend_knobs(s, node) };

    if shown.is_empty() && blend.is_empty() {
        return no_params_note(s, theme);
    }

    let items = || row().flex_wrap().gap(16.0).justify_center().items_start();
    let mut boxes = row().max_w(width).flex_wrap().gap(18.0).items_stretch();

    if !blend.is_empty() {
        let knobs = blend.iter().map(|k| {
            let art = default_knob_art(s, theme, cv, k.norm);
            k.knob(s, node, KNOB_SIZE, art, theme).min_w(86.0)
        });
        boxes = boxes
            .w_full()
            .child(group_box(cv.layout, None, items().children(knobs), width, theme).grow(1.0));
    }

    for (name, params) in group_params(shown) {
        let title = group_title(theme, &name, &params).filter(|_| cv.layout.default_controls_panels);
        let cells = params
            .iter()
            .map(|p| param_cell(s, node, info, p, Some(cv), theme).min_w(86.0));
        let mut card = group_box(cv.layout, title, items().children(cells), width, theme);

        if name.is_empty() {
            card = card.grow(1.0);
            boxes = boxes.w_full();
        }

        boxes = boxes.child(card);
    }

    boxes
}

fn group_box(layout: &EffectLayout, title: Option<El>, items: El, width: f32, theme: &Theme) -> El {
    // The padding counts the 1 px border, which takes up room in the WebView and none here.
    let card = col()
        .px(15.0)
        .py(13.0)
        .gap(14.0)
        .min_w(220.0)
        .max_w(width)
        .children(title.map(|t| row().w_full().justify_center().child(t)))
        .child(items);

    if !layout.default_controls_panels {
        // No box, but its padding stays, so the controls are where they would be with one.
        return card;
    }

    apply_control_box(card, &theme.skin.group, Some(theme.skin.group.radius))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_shrink_until_they_fit_and_no_further() {
        assert_eq!(shrunk_fit(1.0, 200.0, 200.0), 1.0);
        let mut fit = 1.0;

        for _ in 0..12 {
            // Half the controls' height goes with the scale, half with its square.
            fit = shrunk_fit(fit, 400.0 * fit * (0.5 + 0.5 * fit), 200.0);
        }

        assert!((0.5..0.63).contains(&fit), "{fit}");
        assert_eq!(shrunk_fit(0.21, 9000.0, 10.0), MIN_CONTROLS_FIT);
    }

    #[test]
    fn only_a_placed_slot_replaces_the_panels_own() {
        let slot = LayoutControl {
            param_key: format!("{RESOURCE_KEY}primary:0"),
            ..Default::default()
        };
        let mut layout = EffectLayout {
            controls: vec![slot],
            ..Default::default()
        };
        assert!(layout_places_resource(&layout));
        layout.use_default_controls = true;
        assert!(!layout_places_resource(&layout));
    }
}

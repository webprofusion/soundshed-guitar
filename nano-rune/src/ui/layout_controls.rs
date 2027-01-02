//! The knobs, switches, sliders and resource slots a custom layout places, drawn with its own
//! artwork, colours and shadows (`layoutRenderer.ts` renderControls, `layoutControlImages.ts`).
//! Sizes are in the layout's own pixels: the renderer scales the finished canvas.

use crate::app_state::AppState;
use crate::layouts::*;
use crate::midi_address::{blend_param_address, node_param_address};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb, set_alpha};
use crate::ui::custom_effects::{BlendKnob, blend_knobs};
use crate::ui::layout_art::*;
use crate::ui::layout_shadow::control_shadow;
use crate::ui::layout_view::readable_size;
use crate::ui::node_resources::{layout_slot, resource_slot_control, slot_name};
use crate::ui::pitch_range::shown_param;
use crate::ui::widgets::{
    FloatChangeCb, knob_dial, param_knob_change, rotary_knob_art, toggle_switch, wheel_target, with_midi_learn,
};
use rune::tok::TextStyle;
use rune::{Color, Cursor, Drag, El, LineCap, Phase, Shape, SurfaceFit, Tx, canvas, col, el, row, text};
use std::rc::Rc;

/// The size every knob has until a layout gives it another.
pub const KNOB_SIZE: f32 = 38.0;

/// A layout and the scale it is drawn at, for loading its images sharp enough.
#[derive(Clone, Copy)]
pub struct Canvas<'a> {
    pub layout: &'a EffectLayout,
    pub scale: f32,
    /// How many times its own size it is on the screen, for keeping its text readable.
    pub drawn: f32,
}

fn sized(v: Option<f32>, min: f32, max: f32) -> Option<f32> {
    v.map(|v| v.round().clamp(min, max))
}

/// `art` with the layout's shadow behind it.
fn shadowed(art: El, light: Option<&LayoutControlShadow>, w: f32, h: f32) -> El {
    match light {
        Some(light) => el()
            .size(w, h)
            .child(control_shadow(light, w, h, w.min(h) * 0.5))
            .child(art.absolute(0.0, 0.0)),
        None => art,
    }
}

/// A knob drawn from images: a still base, the face (turned, or a strip's frame), a still glare.
/// None until the face can be drawn.
fn knob_image_art(s: &AppState, ki: &LayoutKnobImage, norm: f32, d: f32, k: f32) -> Option<El> {
    let face = match &ki.strip {
        Some(strip) => strip_image(s, strip, strip_frame(strip, norm), d, d, k)?,
        None => {
            let turned = ki.start_angle + norm.clamp(0.0, 1.0) * (ki.end_angle - ki.start_angle);
            turned_face(s, &ki.image_id, d, if ki.clip { 4.0 } else { 0.0 }, turned, k)?
        }
    };

    let still = |id: &str| contained_image(s, id, d, d, k).map(|e| e.absolute(0.0, 0.0));
    Some(
        el().size(d, d)
            .children(still(&ki.base_image_id))
            .child(face.absolute(0.0, 0.0))
            .children(still(&ki.glare_image_id)),
    )
}

/// A round picture turned to `degrees`, `inset` from the knob's edge; no inset means no rounding.
fn turned_face(s: &AppState, id: &str, d: f32, inset: f32, degrees: f32, k: f32) -> Option<El> {
    let side = d - inset * 2.0;
    let mut face = contained_image(s, id, side, side, k)?;

    if inset > 0.0 {
        face = face.radius(side * 0.5).clip_rounded(side * 0.5);
    }

    Some(
        el().size(d, d)
            .child(face.absolute(inset, inset).rotate(degrees.to_radians())),
    )
}

/// The built-in knob looks a layout can choose, 38 px wide and zoomed to the knob's size.
fn styled_knob_art(theme: &Theme, style: &str, d: f32, norm: f32) -> Option<El> {
    let z = d / KNOB_SIZE;

    let skin = &theme.skin.knob;
    let plain = argb(skin.pointer.colour);

    let (ring, border, border_w, pointer, pointer_h) = match style {
        // The style's own pointer is as dark as a dark theme's knob, so it is for light ones.
        "pedal" => {
            let ink = if theme.is_light() { argb(0xff333333) } else { plain };
            (argb(0xffc8cad2), argb(0xff888888), 0.0, ink, 7.0)
        }
        "amp" => (argb(0xff2f3038), argb(0xff666666), 1.0, argb(0xfff0c040), 7.0),
        "minimal" => (
            Color::TRANSPARENT,
            set_alpha(Color::WHITE, 0.3),
            2.0,
            theme.accent(),
            14.0,
        ),
        _ => return None,
    };

    let turn = (-135.0 + norm.clamp(0.0, 1.0) * 270.0).to_radians();
    let at = |r: f32| [d * 0.5 + turn.sin() * r, d * 0.5 - turn.cos() * r];
    let outer = d * 0.5 - 6.0 * z;
    let pointer =
        Shape::new()
            .view_box(d, d)
            .line(at(outer), at(outer - pointer_h * z), 2.0 * z, LineCap::Round, pointer);
    let inset = 4.0 * z;
    let face = el().absolute(inset, inset).size(d - inset * 2.0, d - inset * 2.0);
    Some(
        el().size(d, d)
            .child(
                el().absolute(0.0, 0.0)
                    .size(d, d)
                    .radius(d * 0.5)
                    .fill(ring)
                    .border(border_w * z, border),
            )
            .child(apply_control_box(face, &skin.face, Some(d * 0.5 - inset)))
            .child(canvas(pointer).absolute(0.0, 0.0).size(d, d)),
    )
}

/// The dial of a knob the layout places: its own image, else the layout's, else its built-in look.
fn placed_knob_art(s: &AppState, theme: &Theme, cv: Canvas, st: &LayoutControlStyle, norm: f32, d: f32) -> El {
    let plain = st.knob_style.is_empty() || st.knob_style == "default";
    let image = st
        .knob_image
        .as_ref()
        .or(cv.layout.knob_image.as_ref().filter(|_| plain));

    if let Some(art) = image.and_then(|ki| knob_image_art(s, ki, norm, d, cv.scale)) {
        return art;
    }

    // The older single image, which only the "custom" look uses, is a face inside the rim.
    if st.knob_style == "custom"
        && let Some(face) = turned_face(
            s,
            &st.knob_image_id,
            d,
            4.0 * d / KNOB_SIZE,
            -135.0 + norm.clamp(0.0, 1.0) * 270.0,
            cv.scale,
        )
    {
        return face;
    }

    styled_knob_art(theme, &st.knob_style, d, norm)
        .unwrap_or_else(|| rotary_knob_art(theme, &s.assets, d, norm, css_color(&st.accent_color)))
}

/// What a standard knob looks like inside this layout, when the layout changes it: its knob image,
/// its shadow, or both.
pub fn default_knob_art(s: &AppState, theme: &Theme, cv: Canvas, norm: f32) -> Option<El> {
    let image = cv
        .layout
        .knob_image
        .as_ref()
        .and_then(|ki| knob_image_art(s, ki, norm, KNOB_SIZE, cv.scale));
    let light = cv.layout.control_shadow.as_ref();

    if image.is_none() && light.is_none() {
        return None;
    }

    let art = image.unwrap_or_else(|| rotary_knob_art(theme, &s.assets, KNOB_SIZE, norm, None));
    Some(shadowed(art, light, KNOB_SIZE, KNOB_SIZE))
}

/// A toggle's picture and the size it is drawn at.
fn toggle_image_art(s: &AppState, cv: Canvas, st: &LayoutControlStyle, on: bool) -> Option<(El, f32, f32)> {
    let own = st.toggle_image.as_ref();
    let switch = cv.layout.switch_image.as_ref().filter(|_| own.is_none());
    let image = own.or(switch.map(|sw| &sw.toggle))?;
    let w = sized(st.toggle_width.or(switch.and_then(|sw| sw.width)), 8.0, 512.0).unwrap_or(36.0);

    let aspect = match &image.strip {
        Some(strip) => strip.aspect,
        None => image.aspect,
    };

    let h = sized(st.toggle_height.or(switch.and_then(|sw| sw.height)), 8.0, 512.0)
        .or(aspect.map(|a| (w * a).round().clamp(8.0, 512.0)))
        .unwrap_or(20.0);
    let strip = image.strip.as_ref().and_then(|strip| {
        let frame = if on { strip.frames.saturating_sub(1) } else { 0 };
        strip_image(s, strip, frame, w, h, cv.scale)
    });
    let art = strip.or_else(|| {
        // Both have to be there: a toggle with one picture would vanish in the other state.
        let off = contained_image(s, &image.off_image_id, w, h, cv.scale)?;
        let on_art = contained_image(s, &image.on_image_id, w, h, cv.scale)?;
        Some(if on { on_art } else { off })
    })?;
    Some((art, w, h))
}

/// A switch in this layout: its images when it has them, else the theme's.
#[allow(clippy::too_many_arguments)]
pub fn layout_toggle(
    s: &AppState,
    theme: &Theme,
    cv: Canvas,
    style: Option<&LayoutControlStyle>,
    key: &str,
    label: &str,
    on: bool,
    set: impl Fn(&mut AppState, bool) + 'static,
) -> El {
    let plain = LayoutControlStyle::default();
    let st = style.unwrap_or(&plain);
    let light = cv
        .layout
        .control_shadow
        .as_ref()
        .filter(|_| st.cast_shadow != Some(false));

    match toggle_image_art(s, cv, st, on) {
        Some((art, w, h)) => el()
            .key(key)
            .role("switch")
            .label(label)
            .help(label)
            .checked(on)
            .focusable(true)
            .size(w, h)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| set(s, !on))
            .child(shadowed(art, light, w, h)),
        None => {
            let skin = if on {
                &theme.skin.switch_on
            } else {
                &theme.skin.switch_off
            };
            let (w, h) = (skin.width.max(34.0), skin.height.max(18.0));
            let switch = toggle_switch(key, theme, on, false, move |s: &mut AppState| set(s, !on))
                .help(label)
                .label(label);
            shadowed(switch, light, w, h)
        }
    }
}

/// What a placed control sets: a parameter of the effect, or one of a blend's mapped knobs, which
/// is stored as 0 to 1 but shown on its own scale.
struct Bound {
    key: String,
    name: String,
    value: f64,
    norm: f32,
    default_norm: f32,
    shown: String,
    toggle: bool,
    /// One a blend's models were captured at, which the effect's type does not declare.
    captured: bool,
    set: FloatChangeCb,
}

fn bind(node: &GraphNode, info: &EffectTypeInfo, blend: &[BlendKnob], key: &str) -> Option<Bound> {
    if let Some(b) = blend.iter().find(|b| b.key == key) {
        return Some(Bound {
            key: key.to_string(),
            name: b.label.clone(),
            value: b.value,
            norm: b.norm,
            default_norm: b.default_norm,
            shown: b.shown.clone(),
            toggle: false,
            captured: true,
            set: b.set.clone(),
        });
    }

    // A blend with knobs of its own is not played by its sweep.
    let p = info.find_param(key).filter(|p| blend.is_empty() || p.key != "blend")?;
    let (p, value) = &shown_param(node, p);
    let value = *value;
    Some(Bound {
        key: key.to_string(),
        name: p.name.clone(),
        value,
        norm: norm_from_value(p, value) as f32,
        default_norm: norm_from_value(p, p.default_value) as f32,
        shown: format_param_value(p, value),
        toggle: is_toggle_param(p),
        captured: false,
        set: param_knob_change(&node.id, p, value),
    })
}

/// A slider's track, thumb or strip, and the side it runs along.
struct SliderArt {
    art: El,
    w: f32,
    h: f32,
    vertical: bool,
    /// Room above and below, outside what can be grabbed.
    margin: f32,
}

fn slider_art(s: &AppState, theme: &Theme, cv: Canvas, st: &LayoutControlStyle, norm: f32) -> SliderArt {
    let len = sized(st.slider_length, 24.0, 2048.0).unwrap_or(80.0);
    let norm = norm.clamp(0.0, 1.0);
    let images = st.slider_image.as_ref();

    if let Some(strip) = images.and_then(|i| i.strip.as_ref()) {
        let (w, h, vertical) = strip_slider_size(strip.aspect, len);

        if let Some(art) = strip_image(s, strip, strip_frame(strip, norm), w, h, cv.scale) {
            return SliderArt {
                art,
                w,
                h,
                vertical,
                margin: 4.0,
            };
        }
    }

    let track = images.and_then(|i| layout_image(s, &i.track_image_id, len * cv.scale));
    let thumb = images.and_then(|i| contained_image(s, &i.thumb_image_id, 24.0, 24.0, cv.scale));

    // A native range input: the thumb's edges stop at the ends of the track.
    if track.is_some() || thumb.is_some() {
        let bed = el().absolute(0.0, 4.0).size(len, 16.0);

        let bed = match &track {
            Some(px) => bed.pixels_fit(px, SurfaceFit::Stretch),
            None => bed.fill(set_alpha(Color::WHITE, 0.15)),
        };

        let thumb = thumb.unwrap_or_else(|| el().size(24.0, 24.0).fill(theme.accent()));
        return SliderArt {
            art: el()
                .size(len, 24.0)
                .child(bed)
                .child(thumb.absolute(norm * (len - 24.0), 0.0)),
            w: len,
            h: 24.0,
            vertical: false,
            margin: 4.0,
        };
    }

    SliderArt {
        art: el()
            .size(len, 14.0)
            .child(
                el().absolute(0.0, 5.0)
                    .size(len, 4.0)
                    .radius(2.0)
                    .fill(set_alpha(Color::WHITE, 0.15)),
            )
            .child(
                el().absolute(norm * (len - 14.0), 0.0)
                    .size(14.0, 14.0)
                    .radius(7.0)
                    .fill(theme.accent())
                    .border(2.0, set_alpha(Color::WHITE, 0.3)),
            ),
        w: len,
        h: 14.0,
        vertical: false,
        margin: 3.0,
    }
}

/// A strip slider's width, height and whether it runs upwards, from the shape of a frame.
fn strip_slider_size(aspect: Option<f32>, len: f32) -> (f32, f32, bool) {
    let aspect = aspect.unwrap_or(0.25);

    if aspect > 1.0 {
        ((len / aspect).round().max(4.0), len, true)
    } else {
        (len, (len * aspect).round().max(4.0), false)
    }
}

fn slider(key: String, b: &Bound, art: SliderArt) -> El {
    let SliderArt {
        art,
        w,
        h,
        vertical,
        margin,
    } = art;
    let (set, set_wheel, set_step) = (b.set.clone(), b.set.clone(), b.set.clone());
    let (norm, default_norm) = (b.norm, b.default_norm);
    let wheel_key = key.clone();
    el().key(key)
        .role("slider")
        .label(b.name.as_str())
        .help(format!("{}: {}", b.name, b.shown))
        .focusable(true)
        .size(w, h)
        .cursor(Cursor::Pointer)
        .child(art)
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down if d.clicks >= 2 => {
                set(s, default_norm);
                d.data = f32::NAN;
            }
            // A press on the track brings the thumb there, as a range input does.
            Phase::Down => {
                let at = if vertical { 1.0 - d.y / d.h } else { d.x / d.w };
                d.data = at.clamp(0.0, 1.0);
                set(s, d.data);
            }
            Phase::Move if !d.data.is_nan() => {
                let fine = tx.mods().shift || d.press_mods().shift;
                let moved = if vertical {
                    (d.start_y - d.y) / d.h
                } else {
                    (d.x - d.start_x) / d.w
                };
                set(s, (d.data + moved * if fine { 0.2 } else { 1.0 }).clamp(0.0, 1.0));
            }
            _ => {}
        })
        .on_wheel(
            move |s: &mut AppState, wheel, _tx| match wheel_target(s, &wheel_key, norm, &wheel) {
                Some(next) => {
                    s.knob_nudge = true;
                    set_wheel(s, next);
                    s.knob_nudge = false;
                    true
                }
                None => false,
            },
        )
        .on_step(move |s: &mut AppState, steps, _tx| {
            s.knob_nudge = true;
            set_step(s, (norm + steps as f32 * 0.02).clamp(0.0, 1.0));
            s.knob_nudge = false;
        })
        .my(margin)
}

/// The fonts and colours a control's label and value take.
struct Texts {
    label: TextStyle,
    label_ink: Color,
    label_max_w: f32,
    value: TextStyle,
    value_ink: Color,
}

fn texts(theme: &Theme, cv: Canvas, st: &LayoutControlStyle) -> Texts {
    let layout = cv.layout;
    let size = |own: Option<f32>, all: Option<f32>, plain: f32| {
        readable_size(own.or(all).unwrap_or(plain).clamp(6.0, 96.0), cv.drawn)
    };
    let ink = |own: &str, all: &str| css_color(own).or_else(|| css_color(all));
    let font =
        |size: f32, weight: i32| with_font_family(theme.exact_font(size, weight as f32), &layout.control_font_family);
    Texts {
        label: font(
            size(st.label_font_size, layout.control_label_font_size, 10.0),
            theme.skin.body.weight,
        ),
        label_ink: ink(&st.label_color, &layout.control_label_color).unwrap_or(theme.text_on_dark_secondary()),
        label_max_w: layout.control_label_max_width.map_or(80.0, f32::round),
        value: font(
            size(st.value_font_size, layout.control_value_font_size, 9.0),
            theme.skin.value.weight,
        )
        .features("'tnum' 1"),
        value_ink: ink(&st.value_color, &layout.control_value_color).unwrap_or(theme.text_tertiary()),
    }
}

/// A control with its label on the side the layout puts it, and its value after it.
fn labelled(control: El, label: &str, value: Option<&str>, st: &LayoutControlStyle, t: &Texts) -> El {
    let label = (!st.hide_label && st.label_position != "none").then(|| {
        text(label)
            .font(t.label)
            .color(t.label_ink)
            .truncate()
            .max_w(t.label_max_w)
    });
    let value = value.map(|v| {
        text(v)
            .font(t.value)
            .color(t.value_ink)
            .mt(2.0)
            .min_h(t.value.size * 1.3)
    });
    let side = label.is_some() && matches!(st.label_position.as_str(), "left" | "right");
    let out = if side { row().center_y() } else { col().items_center() };

    match st.label_position.as_str() {
        "left" => out.children(label.map(|l| l.mr(6.0))).child(control),
        "right" => out.child(control).children(label.map(|l| l.ml(6.0))),
        "bottom" => out.child(control).children(label.map(|l| l.mt(4.0))),
        _ => out.children(label.map(|l| l.mb(4.0))).child(control),
    }

    .children(value.map(|v| if side { v.ml(6.0) } else { v }))
}

/// Every control a layout places, where it places it. One for a parameter or slot the effect does
/// not have is left out.
pub fn placed_controls(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, cv: Canvas, theme: &Theme) -> Vec<El> {
    let blend = blend_knobs(s, node);
    cv.layout
        .controls
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            let control = if c.binding_type == "resource" || c.param_key.starts_with(RESOURCE_KEY) {
                placed_resource(s, node, info, cv, c, theme)?
            } else {
                let b = bind(node, info, &blend, &c.param_key)?;
                placed_control(s, node, info, cv, c, &b, i, theme)
            };
            Some(
                control
                    .key(format!("cl-ctl/{i}/{}", c.param_key))
                    .absolute(c.x.round(), c.y.round()),
            )
        })
        .collect()
}

fn placed_resource(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    cv: Canvas,
    c: &LayoutControl,
    theme: &Theme,
) -> Option<El> {
    let layout = cv.layout;
    let (index, slot) = layout_slot(info, &c.param_key)?;
    let label = if c.label_override.is_empty() {
        slot_name(&slot)
    } else {
        c.label_override.clone()
    };
    let room = (layout.width - c.x).round();
    let mut picker = el()
        .min_w(64.0)
        .child(resource_slot_control(s, node, info, &slot.resource_type, index, theme));

    if room > 0.0 {
        picker = picker.max_w(room);
    }

    if let Some(w) = c.width {
        picker = picker.w(w.round().min(if room > 0.0 { room } else { w }));
    }

    Some(labelled(picker, &label, None, &c.style, &texts(theme, cv, &c.style)).min_w(80.0))
}

#[allow(clippy::too_many_arguments)]
fn placed_control(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    cv: Canvas,
    c: &LayoutControl,
    b: &Bound,
    i: usize,
    theme: &Theme,
) -> El {
    let st = &c.style;
    let label = if c.label_override.is_empty() {
        b.name.as_str()
    } else {
        c.label_override.as_str()
    };
    let key = format!("cl/{}/{i}/{}", node.id, b.key);
    let control = if c.control_type == "toggle" || b.toggle {
        let (nid, pk) = (node.id.clone(), b.key.clone());
        layout_toggle(s, theme, cv, Some(st), &key, label, b.value >= 0.5, move |s, on| {
            crate::ui::pitch_range::set_param(s, &nid, &pk, if on { 1.0 } else { 0.0 });
        })
    } else if c.control_type == "slider" {
        slider(key, b, slider_art(s, theme, cv, st, b.norm))
    } else {
        let d = sized(st.knob_diameter, 16.0, 512.0).unwrap_or(KNOB_SIZE);
        let light = cv
            .layout
            .control_shadow
            .as_ref()
            .filter(|_| st.cast_shadow != Some(false));
        let art = shadowed(placed_knob_art(s, theme, cv, st, b.norm, d), light, d, d);
        knob_dial(&key, d, art, b.norm, b.default_norm, label, None, b.set.clone())
    };
    let midi_target = if b.captured {
        Some(blend_param_address(&s.client, node, &b.key))
    } else {
        node_param_address(&s.client, &node.id, &b.key)
    };
    let control = with_midi_learn(control, midi_target, format!("{}: {label}", info.name));
    let value = st.show_value.then_some(b.shown.as_str());
    let out = labelled(control, label, value, st, &texts(theme, cv, st)).min_w(80.0);

    match c.width {
        Some(w) => out.w(w.round()),
        None => out,
    }
}

/// Used by the panel's own parameter cells, so a layout's standard controls match its placed ones.
pub fn default_toggle(s: &AppState, theme: &Theme, cv: Canvas, node_id: &str, p: &EffectParamInfo, on: bool) -> El {
    let (nid, pk) = (node_id.to_string(), p.key.clone());
    let set = Rc::new(move |s: &mut AppState, on: bool| {
        crate::ui::pitch_range::set_param(s, &nid, &pk, if on { 1.0 } else { 0.0 });
    });
    layout_toggle(
        s,
        theme,
        cv,
        None,
        &format!("sw/{node_id}/{}", p.key),
        &p.name,
        on,
        move |s, on| set(s, on),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tall_strip_makes_a_slider_that_runs_upwards() {
        assert_eq!(strip_slider_size(None, 80.0), (80.0, 20.0, false));
        assert_eq!(strip_slider_size(Some(4.0), 120.0), (30.0, 120.0, true));
        assert_eq!(strip_slider_size(Some(0.001), 80.0), (80.0, 4.0, false));
    }

    #[test]
    fn sizes_are_whole_and_kept_in_range() {
        assert_eq!(sized(Some(900.0), 16.0, 512.0), Some(512.0));
        assert_eq!(sized(Some(40.4), 16.0, 512.0), Some(40.0));
        assert_eq!(sized(None, 16.0, 512.0), None);
    }
}

use crate::app_config;
use crate::app_state::{AppState, DropdownItem, DropdownMenu, KnobValueEdit};
use crate::assets::Assets;
use crate::i18n::tr;
use crate::model::{
    EffectParamInfo, LevelReading, TelemetryState, format_param_value, norm_from_value, value_from_norm,
};
use crate::text_field::TextEdit;
use crate::theme::{
    Backdrop, KeySkin, Theme, apply_control_box, argb, backdrop_layers, contrast_ink, mix, set_alpha, visible,
};
use crate::ui::fit_row::icons_only;
use crate::ui::scroll_bar::ScrollBar;
use rune::tok::motion;
use rune::{
    Align, Color, Cursor, Drag, El, Key, LineCap, Path, Phase, Shape, SurfaceFit, Tx, canvas, canvas_live, col, el,
    row, text, text_input,
};
use std::f32::consts::PI;
use std::rc::Rc;

/// Draws an SVG icon tinted to `color`.
pub fn icon_el(assets: &Assets, name: &str, size: f32, color: Color) -> El {
    if let Some(px) = assets.icon(name) {
        el().size(size, size)
            .pixels_fit(&px, SurfaceFit::Fit)
            .pixels_tint(color)
    } else {
        el().size(size, size)
    }
}

/// Draws a non-square SVG icon (such as 30x20 input routing diagrams) tinted to `color`.
pub fn icon_rect_el(assets: &Assets, name: &str, w: f32, h: f32, color: Color) -> El {
    if let Some(px) = assets.icon(name) {
        el().size(w, h).pixels_fit(&px, SurfaceFit::Fit).pixels_tint(color)
    } else {
        el().size(w, h)
    }
}

/// Appends a filled 24-segment circle polygon to a Rune `Shape`.
pub fn fill_circle(sh: Shape, center: [f32; 2], r: f32, col: Color) -> Shape {
    let mut pts = Vec::with_capacity(24);

    for i in 0..24 {
        let a = (i as f32 / 24.0) * std::f32::consts::TAU;
        pts.push([center[0] + a.cos() * r, center[1] + a.sin() * r]);
    }

    sh.fill(pts, col)
}

/// Dresses a container with a theme `Backdrop` (base colour + texture/gradient layers) underneath `content`.
pub fn dressed(_theme: &Theme, assets: &Assets, fallback: Color, bd: &Backdrop, radius: f32, content: El) -> El {
    let base = if visible(bd.colour) { argb(bd.colour) } else { fallback };
    let mut wrap = el().fill(base);

    if radius > 0.0 {
        wrap = wrap.radius(radius).clip_rounded(radius);
    }

    for layer in backdrop_layers(bd, radius, |rel| assets.image(rel)) {
        wrap = wrap.child(layer);
    }

    wrap.child(content)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonLook {
    Plain,
    Tool,
    Soft,
    Edged,
    Primary,
    Active,
    Unsaved,
    Danger,
}

/// Skinned button matching Nano Q's `IconButton` + `KeySkin` across all 8 themes.
#[allow(clippy::too_many_arguments)]
pub fn skinned_button<F>(
    key: &str,
    theme: &Theme,
    assets: &Assets,
    look: ButtonLook,
    icon_name: Option<&str>,
    label_text: Option<&str>,
    w: Option<f32>,
    h: f32,
    icon_size: f32,
    disabled: bool,
    on_click: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    let btn = button_face(
        key, theme, assets, look, icon_name, label_text, w, h, icon_size, disabled,
    );

    if disabled { btn } else { btn.on_press(on_click) }
}

/// Everything of a [`skinned_button`] but its handler. Not generic: each button has a handler type
/// of its own, and a copy of all this for every one made up a fifth of the library.
#[allow(clippy::too_many_arguments)]
fn button_face(
    key: &str,
    theme: &Theme,
    assets: &Assets,
    look: ButtonLook,
    icon_name: Option<&str>,
    label_text: Option<&str>,
    w: Option<f32>,
    h: f32,
    icon_size: f32,
    disabled: bool,
) -> El {
    // Smaller than this is hard to hit.
    let h = h.max(24.0);
    let w = w.map(|w| w.max(24.0));
    // In a row with no room for labels (see `fit_row`) the icon stands for the button.
    let collapsed = label_text.filter(|_| icon_name.is_some() && w.is_none() && icons_only());
    let label_text = label_text.filter(|_| collapsed.is_none());
    let w = w.or(collapsed.map(|_| h));

    let skin_key: Option<(&KeySkin, &Backdrop)> = match look {
        ButtonLook::Plain | ButtonLook::Edged => Some((&theme.skin.keys.plain, &theme.skin.backdrops.key_plain)),
        ButtonLook::Soft => Some((&theme.skin.keys.nav, &theme.skin.backdrops.key_nav)),
        ButtonLook::Tool => Some((&theme.skin.keys.tool, &theme.skin.backdrops.key_tool)),
        ButtonLook::Active => Some((&theme.skin.keys.on, &theme.skin.backdrops.key_on)),
        ButtonLook::Primary => Some((&theme.skin.keys.primary, &theme.skin.backdrops.key_primary)),
        ButtonLook::Unsaved | ButtonLook::Danger => None,
    };

    let ink = match look {
        ButtonLook::Unsaved => theme.preset_unsaved_ink(),
        ButtonLook::Danger => theme.error(),
        ButtonLook::Primary => {
            if disabled {
                set_alpha(theme.text(), 0.58)
            } else if let Some((ks, _)) = skin_key {
                if ks.drawn && visible(ks.ink) {
                    argb(ks.ink)
                } else {
                    theme.on_accent()
                }
            } else {
                theme.on_accent()
            }
        }
        ButtonLook::Active => {
            if let Some((ks, _)) = skin_key {
                if ks.drawn && visible(ks.ink) {
                    argb(ks.ink)
                } else {
                    theme.accent()
                }
            } else {
                theme.accent()
            }
        }
        // A theme that draws the tool key gives the ink that shows on it.
        ButtonLook::Tool => match skin_key {
            Some((ks, _)) if ks.drawn && visible(ks.ink) => argb(ks.ink),
            _ => theme.text_secondary(),
        },
        _ => {
            if let Some((ks, _)) = skin_key {
                if ks.drawn && visible(ks.ink) {
                    argb(ks.ink)
                } else {
                    theme.text()
                }
            } else {
                theme.text()
            }
        }
    };

    // Apply box chrome (honor KeySkin for Tool buttons too when theme draws them, plus 3D wall bevel)
    let skin = skin_key
        .filter(|(ks, _)| ks.drawn)
        .map(|(ks, bd)| (ks, bd, theme.corner(ks.box_.radius).min(h * 0.5)));
    let layers = skin.map_or_else(Vec::new, |(_, bd, r)| backdrop_layers(bd, r, |rel| assets.image(rel)));
    let label = label_text.map(|lbl| text(lbl).font(theme.ui_font(10.5, 600.0).tracking(0.5)).color(ink));

    // A label on a plain box is one element, not a box around a text: a page shows dozens of them.
    let (btn, label) = match label {
        Some(label) if icon_name.is_none() && layers.is_empty() && skin.is_none_or(|(ks, _, _)| ks.wall <= 0.0) => {
            (label.align(Align::Center).align_y(Align::Center), None)
        }
        label => (row().center().gap(5.0), label),
    };

    let mut btn = btn
        .key(key)
        .role("button")
        .h(h)
        .px(if label_text.is_some() { 10.0 } else { 0.0 });

    if let Some(width) = w {
        btn = btn.w(width);
    }

    if let Some((ks, _, r)) = skin {
        btn = apply_control_box(btn, &ks.box_, Some(r));

        if ks.wall > 0.0 && visible(ks.wall_bottom) {
            btn = btn.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(ks.wall.min(4.0))
                    .radius(r)
                    .gradient(argb(ks.wall_top), argb(ks.wall_bottom)),
            );

            if ks.wall_edge > 0.0 && visible(ks.wall_edge_colour) {
                btn = btn.child(
                    el().pin(Some(0.0), None, Some(0.0), Some(ks.wall.min(4.0)))
                        .h(ks.wall_edge.min(1.5))
                        .fill(argb(ks.wall_edge_colour)),
                );
            }
        }

        for layer in layers {
            btn = btn.child(layer);
        }
    } else {
        let r6 = theme.corner(6.0);
        let r8 = theme.corner(8.0);

        match look {
            ButtonLook::Tool => {
                btn = btn
                    .radius(r6)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(set_alpha(theme.text(), 0.08));
            }
            ButtonLook::Soft => {
                btn = btn
                    .radius(r8)
                    .fill(set_alpha(theme.text(), 0.05))
                    .border(1.0, set_alpha(theme.text(), 0.08))
                    .hover_fill(set_alpha(theme.text(), 0.10));
            }
            ButtonLook::Edged | ButtonLook::Plain => {
                btn = btn
                    .radius(r6)
                    .fill(theme.button_bg())
                    .border(1.0, theme.button_border())
                    .hover_fill(theme.elevated());
            }
            ButtonLook::Active => {
                btn = btn.radius(r6).fill(theme.accent_tint()).border(1.0, theme.accent());
            }
            ButtonLook::Primary => {
                if disabled {
                    btn = btn
                        .radius(r6)
                        .fill(set_alpha(theme.accent(), 0.24))
                        .border(1.0, set_alpha(theme.accent(), 0.35));
                } else {
                    btn = btn
                        .radius(r6)
                        .fill(theme.accent_fill())
                        .gradient(theme.accent(), theme.accent_dark())
                        .border(1.0, theme.accent_dark())
                        .hover_brightness(1.08);
                }
            }
            ButtonLook::Unsaved => {
                btn = btn
                    .radius(r6)
                    .fill(set_alpha(theme.preset_unsaved_border(), 0.16))
                    .border(1.0, theme.preset_unsaved_border());
            }
            ButtonLook::Danger => {
                btn = btn
                    .radius(r6)
                    .fill(set_alpha(theme.error(), 0.14))
                    .border(1.0, set_alpha(theme.error(), 0.65))
                    .hover_fill(set_alpha(theme.error(), 0.24));
            }
        }
    }

    if let Some(ic) = icon_name {
        btn = btn.child(icon_el(assets, ic, icon_size, ink));
    }

    if let Some(label) = label {
        btn = btn.child(label);
    }

    if let Some(name) = collapsed {
        btn = btn.label(name).help(name);
    }

    if disabled {
        let alpha = if matches!(look, ButtonLook::Primary) && skin.is_none() {
            0.88
        } else {
            0.46
        };
        btn.opacity(alpha).disabled(true).focusable(false)
    } else {
        btn.focusable(true).cursor(Cursor::Pointer)
    }
}

/// Compact 16×10 control-bar mini toggle switch matching WebView `.mini-toggle-control .toggle-switch`
/// (`controls.css:323-337`: 16×10 track, 6×6 thumb, 8 px travel).
#[inline]
pub fn mini_toggle_switch<F>(key: &str, theme: &Theme, on: bool, on_toggle: F) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    mini_toggle_switch_face(key, theme, on).on_press(on_toggle)
}

fn mini_toggle_switch_face(key: &str, theme: &Theme, on: bool) -> El {
    let w = 16.0_f32;
    let h = 10.0_f32;
    let thumb_sz = 6.0_f32;
    let inset = 2.0_f32;
    let thumb_x = if on { w - thumb_sz - inset } else { inset };

    let sw = if on {
        &theme.skin.switch_on
    } else {
        &theme.skin.switch_off
    };

    let mut track = el()
        .key(key)
        .role("switch")
        .checked(on)
        .focusable(true)
        .size(w, h)
        .radius(h * 0.5)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY);
    track = apply_control_box(track, &sw.slot, Some(h * 0.5));

    let mut thumb = el()
        .key(format!("{key}/thumb"))
        .size(thumb_sz, thumb_sz)
        .absolute(thumb_x, inset)
        .motion(motion::SNAPPY);
    thumb = apply_control_box(thumb, &sw.thumb, Some(thumb_sz * 0.5));

    track.child(thumb)
}

/// Skinned ON/OFF toggle switch matching `SwitchSkin` + Nano Q's animated spring pill.
#[inline]
pub fn toggle_switch<F>(key: &str, theme: &Theme, on: bool, with_on_label: bool, on_toggle: F) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    toggle_switch_face(key, theme, on, with_on_label).on_press(on_toggle)
}

fn toggle_switch_face(key: &str, theme: &Theme, on: bool, with_on_label: bool) -> El {
    let sw = if on {
        &theme.skin.switch_on
    } else {
        &theme.skin.switch_off
    };
    let w = if with_on_label { 46.0 } else { sw.width.max(34.0) };
    let h = if with_on_label { 24.0 } else { sw.height.max(18.0) };
    let thumb_sz = if with_on_label { 18.0 } else { sw.thumb_size.max(12.0) };
    let inset = ((h - thumb_sz) * 0.5).max(2.0);
    let thumb_x = if on { w - thumb_sz - inset } else { inset };

    let mut track = el()
        .key(key)
        .role("switch")
        .checked(on)
        .focusable(true)
        .size(w, h)
        .cursor(Cursor::Pointer)
        .motion(motion::SNAPPY);
    track = apply_control_box(track, &sw.slot, Some(h * 0.5));

    if with_on_label {
        let on_ink = if visible(sw.slot.fill_top) || visible(sw.slot.fill_bottom) {
            contrast_ink(mix(argb(sw.slot.fill_top), argb(sw.slot.fill_bottom), 0.5))
        } else {
            theme.on_accent()
        };
        let lbl = text(if on { tr("common.on") } else { tr("common.offCaps") })
            .font(theme.ui_font(11.0, 700.0).tracking(0.5))
            .color(if on { on_ink } else { theme.text_muted() })
            .absolute(if on { 7.0 } else { w - 24.0 }, (h - 11.0) * 0.5);
        track = track.child(lbl);
    }

    let mut thumb = el()
        .key(format!("{key}/thumb"))
        .size(thumb_sz, thumb_sz)
        .absolute(thumb_x, inset)
        .motion(motion::SNAPPY);
    thumb = apply_control_box(thumb, &sw.thumb, Some(thumb_sz * 0.5));

    track.child(thumb)
}

/// Builds a rotary knob `Shape` (value arc ring, optional radial/gradient face, rotating pointer, 6-o'clock tick).
fn build_knob_shape(theme: &Theme, size: f32, norm: f32, accent_override: Option<Color>) -> Shape {
    let ks = &theme.skin.knob;
    let scale = size / ks.size.max(1.0);
    let cx = size * 0.5;
    let cy = size * 0.5;
    let mut shape = Shape::new().view_box(size, size);

    // 1. Value ring (when inset >= 0, or PNG-knob themes like Studio / Studio 2003 / Studio 1973
    //    whose rendered knob art sits inside the CSS conic value arc with negative inset)
    let start_deg = 135.0_f32; // 7:30 in screen coords (0° = 3 o'clock, y-down)
    let sweep_deg = 270.0_f32;
    let has_png_outer_ring = ks.inset < 0.0 && !ks.image.is_empty();
    let draw_ring = ks.inset >= 0.0 || has_png_outer_ring;

    if draw_ring {
        let ring_r = (size * 0.5 - 1.5 * scale).max(4.0);
        let stroke_w = (2.4 * scale).max(1.5);
        let track_path = arc_path(cx, cy, ring_r, start_deg, start_deg + sweep_deg, 36);
        shape = shape.stroke_path(&track_path, stroke_w, LineCap::Round, theme.knob_ring_track());

        let clamped = norm.clamp(0.0, 1.0);

        if clamped > 0.005 {
            let end_deg = start_deg + sweep_deg * clamped;
            let ring_col =
                accent_override.unwrap_or_else(|| mix(theme.knob_ring_start(), theme.knob_ring_end(), clamped));
            let val_path = arc_path(cx, cy, ring_r, start_deg, end_deg, 36);
            shape = shape.stroke_path(&val_path, stroke_w, LineCap::Round, ring_col);
        }
    }

    // 2. 6-o'clock reference tick
    if visible(ks.tick.colour) && ks.tick.height > 0.0 {
        let tick_y0 = size - (ks.tick.bottom + ks.tick.height) * scale;
        let tick_y1 = size - ks.tick.bottom * scale;
        shape = shape.line(
            [cx, tick_y0],
            [cx, tick_y1],
            (ks.tick.width * scale).max(1.0),
            LineCap::Round,
            argb(ks.tick.colour),
        );
    }

    // 3. Rotating pointer bar
    let ptr = &ks.pointer;
    let angle_deg = -135.0 + norm.clamp(0.0, 1.0) * 270.0; // 0° = 12 o'clock
    let rad = angle_deg * PI / 180.0;
    let face_inset = if ks.inset >= 0.0 {
        ks.inset * scale
    } else if has_png_outer_ring {
        5.0 * scale
    } else {
        0.0
    };
    let face_r = (size * 0.5 - face_inset).max(4.0);
    let r_outer = (face_r - ptr.top * scale * 0.5).max(3.0);
    let r_inner = (r_outer - ptr.height * scale).max(1.5);
    let dir_x = rad.sin();
    let dir_y = -rad.cos();
    let p0 = [cx + dir_x * r_outer, cy + dir_y * r_outer];
    let p1 = [cx + dir_x * r_inner, cy + dir_y * r_inner];
    let pw = (ptr.width * scale).max(1.6);

    let cap = if ptr.radius <= 0.5 {
        LineCap::Butt
    } else {
        LineCap::Round
    };

    if visible(ptr.glow) && ptr.glow_blur > 0.0 {
        shape = shape.line(p0, p1, pw + 2.0, cap, set_alpha(argb(ptr.glow), 0.45));
    }

    if ptr.split > 0.01 && ptr.split < 0.99 && visible(ptr.colour_below) && ptr.colour_below != ptr.colour {
        let r_mid = r_outer + (r_inner - r_outer) * ptr.split;
        let pm = [cx + dir_x * r_mid, cy + dir_y * r_mid];
        shape = shape
            .line(p0, pm, pw, cap, argb(ptr.colour))
            .line(pm, p1, pw, cap, argb(ptr.colour_below));
    } else {
        shape = shape.line(p0, p1, pw, cap, argb(ptr.colour));
    }

    shape
}

fn arc_path(cx: f32, cy: f32, r: f32, start_deg: f32, end_deg: f32, steps: usize) -> Path {
    let mut path = Path::new();
    let n = steps.max(4);

    for i in 0..=n {
        let t = i as f32 / n as f32;
        let deg = start_deg + (end_deg - start_deg) * t;
        let rad = deg * PI / 180.0;
        let pt = [cx + rad.cos() * r, cy + rad.sin() * r];
        path = if i == 0 { path.move_to(pt) } else { path.line_to(pt) };
    }

    path
}

/// Parses a user-typed numeric value (strips trailing unit text such as "dB", "Hz", "kHz", "k", "ms", "%", "st",
/// and supports pan notation like "C", "L50", "R75").
pub fn parse_typed_number(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return None;
    }

    let lc = trimmed.to_lowercase();

    if lc == "c" || lc == "center" || lc == "centre" {
        return Some(0.0);
    }

    if let Some(rest) = lc.strip_prefix('l').or_else(|| lc.strip_suffix('l'))
        && let Ok(v) = rest.trim().trim_end_matches('%').parse::<f64>()
        && v.is_finite()
    {
        return Some(-(v / 100.0).clamp(0.0, 1.0));
    }

    if let Some(rest) = lc.strip_prefix('r').or_else(|| lc.strip_suffix('r'))
        && let Ok(v) = rest.trim().trim_end_matches('%').parse::<f64>()
        && v.is_finite()
    {
        return Some((v / 100.0).clamp(0.0, 1.0));
    }

    let is_khz = lc.ends_with("khz") || (lc.ends_with('k') && !lc.ends_with("db"));
    // Collect leading signed numeric token
    let mut num = String::new();

    for (i, ch) in trimmed.chars().enumerate() {
        if ch.is_ascii_digit() || ch == '.' || ((ch == '-' || ch == '+') && i == 0) {
            num.push(ch);
        } else if ch == ' ' && num.is_empty() {
            continue;
        } else {
            break;
        }
    }

    let v: f64 = num.parse().ok()?;

    if !v.is_finite() {
        return None;
    }

    Some(if is_khz { v * 1000.0 } else { v })
}

/// Attaches a right-click MIDI / Key Learn context menu to any widget.
pub fn with_midi_learn(el_in: El, midi_target: String, midi_label: String) -> El {
    el_in.on_secondary_press(move |s: &mut AppState, p, _tx| {
        s.close_all_popovers();
        s.midi_learn_menu = Some((midi_target.clone(), midi_label.clone(), p.x, p.y));
    })
}

/// Interactive continuous horizontal slider (click/drag + Shift fine-adjust + double-click reset + wheel).
#[inline]
pub fn h_slider<F>(key: &str, theme: &Theme, width: f32, norm: f32, default_norm: f32, on_change: F) -> El
where
    F: Fn(&mut AppState, f32) + 'static,
{
    h_slider_core(key, theme, width, norm, default_norm, Rc::new(on_change))
}

pub type FloatChangeCb = Rc<dyn Fn(&mut AppState, f32)>;
type TypedValueCb = Rc<dyn Fn(&mut AppState, f64)>;
type IndexPickCb = Rc<dyn Fn(&mut AppState, usize)>;
type StringCb = Rc<dyn Fn(&mut AppState, String)>;
type TextEditGetter = Rc<dyn Fn(&mut AppState) -> &mut TextEdit>;

fn h_slider_core(key: &str, theme: &Theme, width: f32, norm: f32, default_norm: f32, on_change: FloatChangeCb) -> El {
    let n = norm.clamp(0.0, 1.0);
    let track_h = 6.0_f32;
    let thumb_d = 12.0_f32;
    let h = 18.0_f32;
    let fill_w = (width * n).clamp(0.0, width);
    let thumb_x = (fill_w - thumb_d * 0.5).clamp(0.0, (width - thumb_d).max(0.0));
    let on_drag_cb = Rc::clone(&on_change);
    let on_wheel_cb = on_change;
    let wheel_key = key.to_string();

    el().key(key)
        .role("slider")
        .focusable(true)
        .w(width)
        .h(h)
        .cursor(Cursor::Pointer)
        .child(
            el().w(width)
                .h(track_h)
                .absolute(0.0, (h - track_h) * 0.5)
                .radius(track_h * 0.5)
                .fill(set_alpha(theme.text(), 0.14)),
        )
        .child(
            el().w(fill_w)
                .h(track_h)
                .absolute(0.0, (h - track_h) * 0.5)
                .radius(track_h * 0.5)
                .fill(theme.accent()),
        )
        .child(
            el().size(thumb_d, thumb_d)
                .absolute(thumb_x, (h - thumb_d) * 0.5)
                .radius(thumb_d * 0.5)
                .fill(theme.text())
                .border(1.5, theme.accent()),
        )
        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
            Phase::Down => {
                if d.clicks >= 2 {
                    on_drag_cb(s, default_norm);
                    d.data = -1.0;
                } else {
                    let next = (d.x / d.w.max(1.0)).clamp(0.0, 1.0);
                    d.data = next;
                    on_drag_cb(s, next);
                }
            }
            Phase::Move => {
                if d.data < 0.0 {
                    return;
                }

                let fine = tx.mods().shift || d.press_mods().shift;
                let next = if fine {
                    (d.data + d.dx / (d.w.max(1.0) * 5.0)).clamp(0.0, 1.0)
                } else {
                    (d.x / d.w.max(1.0)).clamp(0.0, 1.0)
                };
                on_drag_cb(s, next);
            }
            Phase::Up => {}
        })
        .on_wheel(
            move |s: &mut AppState, wheel, _tx| match wheel_target(s, &wheel_key, n, &wheel) {
                Some(next) => {
                    on_wheel_cb(s, next);
                    true
                }
                None => false,
            },
        )
}

/// Where the mouse wheel takes the control keyed `key`, showing `shown` (0..1): 1 % a notch, 0.5 %
/// with Shift, or None when it should scroll the page instead. A free-spinning wheel or trackpad
/// moves it by how far it scrolled, a notch per 48 points, and with Shift (which turns scrolling
/// sideways) still by the vertical scroll. Steps that come in quick succession, before the control
/// shows the last value, add to that value, not to the one shown.
pub fn wheel_target(s: &mut AppState, key: &str, shown: f32, wheel: &rune::WheelEvent) -> Option<f32> {
    if !s.client.ext.setting_bool(
        app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS,
        app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS_DEFAULT,
    ) {
        return None;
    }

    let notches = wheel
        .ticks
        .unwrap_or_else(|| wheel.unrouted_dy.unwrap_or(wheel.dy) / 48.0)
        .clamp(-10.0, 10.0);

    if notches == 0.0 {
        return None;
    }

    let step = if wheel.mods.shift { 0.005 } else { 0.01 };
    let now = std::time::Instant::now();

    let base = match &s.wheel_turn {
        Some((k, was_shown, sent, at))
            if k == key && *was_shown == shown && now.duration_since(*at).as_secs_f32() < 0.5 =>
        {
            *sent
        }
        _ => shown,
    };

    let next = (base + step * notches).clamp(0.0, 1.0);
    s.wheel_turn = Some((key.to_string(), shown, next, now));
    Some(next)
}

/// Interactive skinned rotary knob (vertical drag + double-click reset + wheel + keyboard stepping).
#[allow(clippy::too_many_arguments)]
pub fn rotary_knob<F>(
    key: &str,
    theme: &Theme,
    assets: &Assets,
    size: f32,
    norm: f32,
    default_norm: f32,
    label_text: &str,
    value_text: &str,
    accent_override: Option<Color>,
    on_change: F,
) -> El
where
    F: Fn(&mut AppState, f32) + Clone + 'static,
{
    rotary_knob_core(
        key,
        theme,
        assets,
        size,
        norm,
        default_norm,
        label_text,
        value_text,
        accent_override,
        None,
        None,
        None,
        Rc::new(on_change),
    )
}

/// Like `rotary_knob`, plus clicking the value readout (or pressing Enter while focused) opens an
/// inline numeric text input to enter an exact value.
#[allow(clippy::too_many_arguments)]
pub fn rotary_knob_editable<F, P>(
    s: &AppState,
    key: &str,
    theme: &Theme,
    size: f32,
    norm: f32,
    default_norm: f32,
    label_text: &str,
    value_text: &str,
    raw_numeric: String,
    accent_override: Option<Color>,
    on_change: F,
    on_typed_value: P,
) -> El
where
    F: Fn(&mut AppState, f32) + Clone + 'static,
    P: Fn(&mut AppState, f64) + Clone + 'static,
{
    rotary_knob_editable_drawn(
        s,
        key,
        theme,
        size,
        norm,
        default_norm,
        label_text,
        value_text,
        raw_numeric,
        accent_override,
        None,
        Rc::new(on_change),
        Rc::new(on_typed_value),
    )
}

/// [`rotary_knob_editable`] with a dial of the caller's own drawing when `art` has one.
#[allow(clippy::too_many_arguments)]
pub fn rotary_knob_editable_drawn(
    s: &AppState,
    key: &str,
    theme: &Theme,
    size: f32,
    norm: f32,
    default_norm: f32,
    label_text: &str,
    value_text: &str,
    raw_numeric: String,
    accent_override: Option<Color>,
    art: Option<El>,
    on_change: FloatChangeCb,
    commit: TypedValueCb,
) -> El {
    let active_edit = s.editing_knob.as_ref().filter(|e| e.key == key).map(|e| &e.edit);
    rotary_knob_core(
        key,
        theme,
        &s.assets,
        size,
        norm,
        default_norm,
        label_text,
        value_text,
        accent_override,
        art,
        Some((active_edit, raw_numeric)),
        Some(commit),
        on_change,
    )
}

/// Control-bar knob (`.control-bar .knob-control`): 38 px dial + 4 px gap + 10 px value row,
/// with optional inline sibling (e.g. Gate's settings pill) that stays full opacity while `dimmed`
/// softens the dial and value text to 0.45 as the WebView does.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn control_bar_knob_editable<F, P>(
    s: &AppState,
    key: &str,
    theme: &Theme,
    norm: f32,
    default_norm: f32,
    access_label: &str,
    value_text: &str,
    raw_numeric: String,
    min_value_w: Option<f32>,
    dimmed: bool,
    beside_value: Option<El>,
    on_change: F,
    on_typed_value: P,
) -> El
where
    F: Fn(&mut AppState, f32) + 'static,
    P: Fn(&mut AppState, f64) + 'static,
{
    control_bar_knob_editable_core(
        s,
        key,
        theme,
        norm,
        default_norm,
        access_label,
        value_text,
        raw_numeric,
        min_value_w,
        dimmed,
        beside_value,
        Rc::new(on_change),
        Rc::new(on_typed_value),
    )
}

#[allow(clippy::too_many_arguments)]
fn control_bar_knob_editable_core(
    s: &AppState,
    key: &str,
    theme: &Theme,
    norm: f32,
    default_norm: f32,
    access_label: &str,
    value_text: &str,
    raw_numeric: String,
    min_value_w: Option<f32>,
    dimmed: bool,
    beside_value: Option<El>,
    on_change: FloatChangeCb,
    commit: TypedValueCb,
) -> El {
    let active_edit = s.editing_knob.as_ref().filter(|e| e.key == key).map(|e| &e.edit);
    let dial = rotary_knob_dial(
        key,
        theme,
        &s.assets,
        38.0,
        norm,
        default_norm,
        access_label,
        value_text,
        None,
        Some(&raw_numeric),
        on_change,
    );
    let dial = if dimmed { dial.opacity(0.45) } else { dial };

    let mut val_style = theme.control_text_style(&theme.skin.value);
    val_style.size = (theme.skin.value.size - 1.0).max(9.0);
    let val_col = argb(theme.skin.value.colour);

    let value_el = if let Some(edit_state) = active_edit {
        let commit_c = commit.clone();
        let commit_blur = commit;
        el().key(format!("{key}/val-edit"))
            .w(60.0)
            .h(16.0)
            .px(4.0)
            .center_y()
            .radius(3.0)
            .fill(theme.input())
            .border(1.0, theme.accent())
            .child(
                text_input(edit_state, theme.ui_font(10.0, 600.0))
                    .single_line()
                    .label(access_label)
                    .color(theme.text())
                    .w(52.0)
                    .autofocus()
                    .on_edit(|s: &mut AppState| {
                        if let Some(k) = &mut s.editing_knob {
                            &mut k.edit
                        } else {
                            &mut s.knob_edit_dummy
                        }
                    })
                    .on_submit(move |s: &mut AppState, _tx| {
                        if let Some(ed) = s.editing_knob.take()
                            && let Some(v) = parse_typed_number(&ed.edit.text)
                        {
                            commit_c(s, v);
                        }
                    })
                    .on_focus_lost(move |s: &mut AppState, _tx| {
                        if let Some(ed) = s.editing_knob.take()
                            && let Some(v) = parse_typed_number(&ed.edit.text)
                        {
                            commit_blur(s, v);
                        }
                    }),
            )
    } else {
        let mut lbl = text(value_text).font(val_style).color(val_col).align(Align::Center);

        if let Some(mw) = min_value_w {
            lbl = lbl.min_w(mw);
        }

        let val_box = opens_value_editor(el(), key, raw_numeric)
            .h(12.0)
            .center()
            .radius(3.0)
            .hover_fill(set_alpha(theme.text(), 0.08))
            .cursor(Cursor::Text)
            .child(lbl);

        if dimmed { val_box.opacity(0.45) } else { val_box }
    };

    let value_row = if let Some(extra) = beside_value {
        row().h(14.0).center_y().gap(4.0).child(value_el).child(extra)
    } else {
        value_el
    };

    col().items_center().gap(4.0).child(dial).child(value_row)
}
/// A knob's value text, which a double-click makes a field to type in; on a touch screen, a tap.
fn opens_value_editor(value: El, key: &str, raw: String) -> El {
    let open = {
        let key = key.to_string();
        Rc::new(move |s: &mut AppState| {
            s.editing_knob = Some(KnobValueEdit {
                key: key.clone(),
                edit: TextEdit::new(&raw),
            });
        })
    };
    let on_tap = open.clone();
    value
        .key(format!("{key}/val"))
        .cursor(Cursor::Text)
        .on_press(move |s: &mut AppState, tx: &mut Tx| {
            if tx.touch_tap() {
                on_tap(s);
            }
        })
        .on_double_press(move |s: &mut AppState| open(s))
}

/// What a theme draws for a knob: its face, value ring and pointer.
pub fn rotary_knob_art(theme: &Theme, assets: &Assets, size: f32, norm: f32, accent_override: Option<Color>) -> El {
    let ks = &theme.skin.knob;
    let scale = size / ks.size.max(1.0);
    let has_png_outer_ring = ks.inset < 0.0 && !ks.image.is_empty();
    let face_inset = if ks.inset >= 0.0 {
        ks.inset * scale
    } else if has_png_outer_ring {
        5.0 * scale
    } else {
        0.0
    };
    let face_size = (size - 2.0 * face_inset).max(10.0);

    let mut face = el()
        .size(face_size, face_size)
        .absolute(face_inset, face_inset)
        .radius(face_size * 0.5);

    if !ks.image.is_empty() {
        if let Some(px) = assets.image(ks.image) {
            let angle_rad = (-135.0 + norm.clamp(0.0, 1.0) * 270.0) * PI / 180.0;
            face = face.pixels_fit(&px, SurfaceFit::Fit).rotate(angle_rad);
        } else {
            face = apply_control_box(face, &ks.face, Some(face_size * 0.5));
        }
    } else {
        face = apply_control_box(face, &ks.face, Some(face_size * 0.5));

        if visible(ks.radial_inner) || visible(ks.radial_outer) {
            face = face.radial_gradient(
                [ks.radial_x, ks.radial_y],
                face_size * 0.5 * ks.radial_end.max(0.5),
                [(0.0, argb(ks.radial_inner)), (1.0, argb(ks.radial_outer))],
            );
        }
    }

    let overlay = canvas(build_knob_shape(theme, size, norm, accent_override))
        .size(size, size)
        .absolute(0.0, 0.0);

    el().size(size, size).child(face).child(overlay)
}

/// Interactive dial part of a rotary knob (face, ring/pointer overlay, drag/wheel/key handlers).
#[allow(clippy::too_many_arguments)]
fn rotary_knob_dial(
    key: &str,
    theme: &Theme,
    assets: &Assets,
    size: f32,
    norm: f32,
    default_norm: f32,
    label_text: &str,
    value_text: &str,
    accent_override: Option<Color>,
    raw_numeric: Option<&str>,
    on_change: FloatChangeCb,
) -> El {
    let art = rotary_knob_art(theme, assets, size, norm, accent_override);
    knob_dial(
        key,
        size,
        art,
        norm,
        default_norm,
        label_text,
        value_text,
        raw_numeric,
        on_change,
    )
}

/// The pixels a knob's whole range takes to drag through. The control bar's are the web UI's
/// (`controls.ts`), which move by a fixed amount per pixel.
fn knob_drag_pixels(key: &str) -> f32 {
    match key.rsplit('/').next().unwrap_or(key) {
        "in-gain" | "in" | "out-gain" | "out" | "transpose" => 240.0,
        "gate-thresh" | "gate" => 160.0,
        "doubler-delay" | "doubler" => 99.0,
        _ => 180.0,
    }
}

/// A knob of any look: `art`, `size` across, with the drag, wheel and key gestures every knob has.
#[allow(clippy::too_many_arguments)]
pub fn knob_dial(
    key: &str,
    size: f32,
    art: El,
    norm: f32,
    default_norm: f32,
    label_text: &str,
    value_text: &str,
    raw_numeric: Option<&str>,
    on_change: FloatChangeCb,
) -> El {
    let dial = el()
        .key(key)
        .role("slider")
        .label(label_text)
        .focusable(true)
        .size(size, size)
        .radius(size * 0.5)
        .cursor(Cursor::ResizeNs);
    let on_drag_cb = on_change.clone();
    let on_wheel_cb = on_change.clone();
    let wheel_key = key.to_string();
    let on_step_cb = on_change.clone();
    let on_key_cb = on_change;
    let key_for_enter = key.to_string();
    let raw_for_enter = raw_numeric.map(str::to_string);
    let drag_pixels = knob_drag_pixels(key);
    let dial = dial.child(art);

    // The control bar's knobs show their name and value beside them, and no hint.
    let dial = if key.starts_with("ctrl/") {
        dial
    } else {
        dial.help(format!(
            "{label_text}: {value_text} (Drag · Shift=fine · Double-click=reset)"
        ))
    };

    dial.on_drag(move |s: &mut AppState, drag: &mut Drag, tx: &mut Tx| match drag.phase {
        Phase::Down => {
            if drag.clicks >= 2 {
                on_drag_cb(s, default_norm);
                drag.data = -1.0;
            } else {
                drag.data = norm;
            }
        }
        Phase::Move => {
            if drag.data < 0.0 {
                return;
            }

            let fine = tx.mods().shift || drag.press_mods().shift;
            let sensitivity = if fine { drag_pixels * 5.0 } else { drag_pixels };
            let next = (drag.data - drag.dy / sensitivity).clamp(0.0, 1.0);
            on_drag_cb(s, next);
        }
        Phase::Up => {}
    })
    .on_wheel(
        move |s: &mut AppState, wheel, _tx| match wheel_target(s, &wheel_key, norm, &wheel) {
            Some(next) => {
                s.knob_nudge = true;
                on_wheel_cb(s, next);
                s.knob_nudge = false;
                true
            }
            None => false,
        },
    )
    .on_step(move |s: &mut AppState, steps, _tx| {
        let step_sz = if steps.abs() >= 10 { 0.01 } else { 0.02 };
        let next = (norm + (steps as f32) * step_sz).clamp(0.0, 1.0);
        s.knob_nudge = true;
        on_step_cb(s, next);
        s.knob_nudge = false;
    })
    .on_key(move |s: &mut AppState, ev, _tx| match ev.key {
        Key::Home => {
            on_key_cb(s, 0.0);
            true
        }
        Key::End => {
            on_key_cb(s, 1.0);
            true
        }
        Key::Enter => {
            if let Some(raw) = &raw_for_enter {
                s.editing_knob = Some(KnobValueEdit {
                    key: key_for_enter.clone(),
                    edit: TextEdit::new(raw),
                });
                true
            } else {
                false
            }
        }
        _ => false,
    })
}

/// Not generic, for the same reason as [`button_face`].
#[allow(clippy::too_many_arguments)]
fn rotary_knob_core(
    key: &str,
    theme: &Theme,
    assets: &Assets,
    size: f32,
    norm: f32,
    default_norm: f32,
    label_text: &str,
    value_text: &str,
    accent_override: Option<Color>,
    art: Option<El>,
    inline_edit: Option<(Option<&TextEdit>, String)>,
    on_typed: Option<TypedValueCb>,
    on_change: FloatChangeCb,
) -> El {
    let art = art.unwrap_or_else(|| rotary_knob_art(theme, assets, size, norm, accent_override));
    let dial = knob_dial(
        key,
        size,
        art,
        norm,
        default_norm,
        label_text,
        value_text,
        inline_edit.as_ref().map(|(_, r)| r.as_str()),
        on_change,
    );

    let value_el = if let (Some((active_edit, raw_str)), Some(commit_cb)) = (inline_edit, on_typed) {
        if let Some(edit_state) = active_edit {
            let commit_c = commit_cb.clone();
            let commit_blur = commit_cb.clone();
            el().key(format!("{key}/val-edit"))
                .w(66.0)
                .h(18.0)
                .px(4.0)
                .center_y()
                .radius(4.0)
                .fill(theme.input())
                .border(1.0, theme.accent())
                .child(
                    text_input(edit_state, theme.ui_font(10.0, 600.0))
                        .single_line()
                        .label(label_text)
                        .color(theme.text())
                        .w(58.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| {
                            if let Some(k) = &mut s.editing_knob {
                                &mut k.edit
                            } else {
                                &mut s.knob_edit_dummy
                            }
                        })
                        .on_submit(move |s: &mut AppState, _tx| {
                            if let Some(ed) = s.editing_knob.take()
                                && let Some(v) = parse_typed_number(&ed.edit.text)
                            {
                                commit_c(s, v);
                            }
                        })
                        .on_focus_lost(move |s: &mut AppState, _tx| {
                            if let Some(ed) = s.editing_knob.take()
                                && let Some(v) = parse_typed_number(&ed.edit.text)
                            {
                                commit_blur(s, v);
                            }
                        }),
                )
        } else {
            opens_value_editor(el(), key, raw_str)
                .px(4.0)
                .py(1.0)
                .radius(3.0)
                .hover_fill(set_alpha(theme.text(), 0.08))
                .cursor(Cursor::Text)
                .child(
                    text(value_text)
                        .font(theme.control_text_style(&theme.skin.value))
                        .color(argb(theme.skin.value.colour)),
                )
        }
    } else {
        text(value_text)
            .font(theme.control_text_style(&theme.skin.value))
            .color(argb(theme.skin.value.colour))
    };

    let lbl_str = if theme.skin.label.upper {
        label_text.to_uppercase()
    } else {
        label_text.to_string()
    };

    let mut column = col().items_center().gap(4.0).min_w(68.0);

    if !label_text.is_empty() {
        column = column.child(
            text(lbl_str)
                .font(theme.control_text_style(&theme.skin.label))
                .color(argb(theme.skin.label.colour)),
        );
    }

    column.child(dial).child(value_el)
}

/// Compact horizontal knob row: label on the left, small rotary dial, clickable editable value on the right.
#[allow(clippy::too_many_arguments)]
pub fn inline_knob_row<F, T>(
    s: &AppState,
    key: &str,
    theme: &Theme,
    diameter: f32,
    norm: f32,
    default_norm: f32,
    label_text: &str,
    value_text: &str,
    raw_numeric: String,
    on_change: F,
    on_typed: T,
) -> El
where
    F: Fn(&mut AppState, f32) + 'static,
    T: Fn(&mut AppState, f64) + 'static,
{
    let active_edit = s.editing_knob.as_ref().filter(|e| e.key == key).map(|e| &e.edit);
    let dial = rotary_knob_dial(
        key,
        theme,
        &s.assets,
        diameter,
        norm,
        default_norm,
        label_text,
        value_text,
        None,
        Some(raw_numeric.as_str()),
        std::rc::Rc::new(on_change),
    );
    let commit_cb: TypedValueCb = std::rc::Rc::new(on_typed);
    let value_el = if let Some(edit_state) = active_edit {
        let commit_c = commit_cb.clone();
        let commit_blur = commit_cb;
        el().key(format!("{key}/val-edit"))
            .w(58.0)
            .h(20.0)
            .px(4.0)
            .center_y()
            .radius(4.0)
            .fill(theme.input())
            .border(1.0, theme.accent())
            .child(
                text_input(edit_state, theme.ui_font(10.0, 600.0))
                    .single_line()
                    .label(label_text)
                    .color(theme.text())
                    .w(50.0)
                    .autofocus()
                    .on_edit(|s: &mut AppState| {
                        if let Some(k) = &mut s.editing_knob {
                            &mut k.edit
                        } else {
                            &mut s.knob_edit_dummy
                        }
                    })
                    .on_submit(move |s: &mut AppState, _tx| {
                        if let Some(ed) = s.editing_knob.take()
                            && let Some(v) = parse_typed_number(&ed.edit.text)
                        {
                            commit_c(s, v);
                        }
                    })
                    .on_focus_lost(move |s: &mut AppState, _tx| {
                        if let Some(ed) = s.editing_knob.take()
                            && let Some(v) = parse_typed_number(&ed.edit.text)
                        {
                            commit_blur(s, v);
                        }
                    }),
            )
    } else {
        opens_value_editor(el(), key, raw_numeric)
            .w(58.0)
            .px(4.0)
            .py(2.0)
            .radius(3.0)
            .hover_fill(set_alpha(theme.text(), 0.08))
            .cursor(Cursor::Text)
            .child(
                text(value_text)
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.modal_text_secondary())
                    .align(Align::End)
                    .w_full()
                    .truncate(),
            )
    };

    row()
        .w_full()
        .h(28.0)
        .gap(8.0)
        .center_y()
        .child(
            text(label_text)
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(dial)
        .child(value_el)
}

/// The automation address of one node parameter, as the engine and the WebView spell it:
/// `node.<effectType>.<param>` with a `|id:<nodeId>` node selector the MIDI learn menu uses for a
/// per-preset mapping. Every learnable control (effect knobs, custom panels, custom layouts) must
/// use this; an address in any other form binds to nothing.
pub fn node_param_midi_target(s: &AppState, node_id: &str, param_key: &str) -> String {
    if node_id == crate::model::INPUT_NODE_ID {
        format!("node.input.{param_key}")
    } else if node_id == crate::model::OUTPUT_NODE_ID {
        format!("node.output.{param_key}")
    } else if let Some(et) = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(node_id))
        .map(|n| n.node_type.as_str())
    {
        format!("node.{et}.{param_key}|id:{node_id}")
    } else {
        format!("node.{node_id}.{param_key}")
    }
}

/// What turning a parameter's knob does, from the value it is drawn at.
pub fn param_knob_change(node_id: &str, param: &EffectParamInfo, value: f64) -> FloatChangeCb {
    let nid = node_id.to_string();
    let p = param.clone();
    let norm = norm_from_value(param, value) as f32;
    Rc::new(move |s, new_norm| {
        let mut v = value_from_norm(&p, new_norm as f64);

        // A wheel or arrow nudge smaller than one step of a stepped or enum parameter rounds
        // back to the same value; move it one whole step in the nudge's direction instead.
        if s.knob_nudge && (v - value).abs() < 1e-9 && (new_norm - norm).abs() > f32::EPSILON {
            let step = if p.step > 0.0 { p.step } else { 1.0 };
            let dir = if new_norm > norm { 1.0 } else { -1.0 };
            v = (value + dir * step).clamp(p.min_value, p.max_value);
        }

        crate::ui::pitch_range::set_param(s, &nid, &p.key, v);
    })
}

/// A parameter's value as its field starts with it, to as many places as its steps have.
fn typed_param_value(param: &EffectParamInfo, value: f64) -> String {
    let places = if param.step > 0.0 {
        (0..4)
            .find(|&n| (param.step * 10f64.powi(n)).fract().abs() < 1e-6)
            .unwrap_or(4) as usize
    } else if !param.labels.is_empty() || (param.max_value - param.min_value).abs() >= 100.0 {
        0
    } else {
        2
    };
    format!("{value:.places$}")
}

/// A parameter's knob under its label, with a dial of the caller's own drawing when `art` has one
/// (right-click learns a MIDI control; Enter on it, or a double-click on its value, types one).
#[allow(clippy::too_many_arguments)]
pub fn param_knob_drawn(
    s: &AppState,
    node_id: &str,
    param: &EffectParamInfo,
    display_label: &str,
    value: f64,
    diameter: f32,
    art: Option<El>,
    theme: &Theme,
) -> El {
    let norm = norm_from_value(param, value) as f32;
    let default_norm = norm_from_value(param, param.default_value) as f32;
    let val_str = format_param_value(param, value);
    let raw_str = typed_param_value(param, value);
    let nid2 = node_id.to_string();
    let p_clone2 = param.clone();
    let key = format!("knob/{}/{}", node_id, param.key);
    let midi_target = node_param_midi_target(s, node_id, &param.key);
    let effect_lbl = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(node_id))
        .map(|n| {
            s.client
                .find_effect_type(&n.node_type)
                .map(|e| e.name.clone())
                .unwrap_or_else(|| s.client.node_display_name(n))
        })
        .unwrap_or_default();
    let midi_label = if effect_lbl.is_empty() {
        display_label.to_string()
    } else {
        format!("{effect_lbl}: {display_label}")
    };

    rotary_knob_editable_drawn(
        s,
        &key,
        theme,
        diameter,
        norm,
        default_norm,
        display_label,
        &val_str,
        raw_str,
        None,
        art,
        param_knob_change(node_id, param, value),
        Rc::new(move |s, typed| {
            // A choice of a list is typed as its number.
            let typed = if p_clone2.labels.is_empty() {
                typed
            } else {
                typed.round()
            };
            let clamped = typed.clamp(p_clone2.min_value, p_clone2.max_value);
            crate::ui::pitch_range::set_param(s, &nid2, &p_clone2.key, clamped);
        }),
    )
    .on_secondary_press(move |s: &mut AppState, p, _tx| {
        s.close_all_popovers();
        s.midi_learn_menu = Some((midi_target.clone(), midi_label.clone(), p.x, p.y));
    })
}

/// Level meter: Studio 1973 analog VU needle gauge when `skin.gauge_face` is set, else segmented
/// LED bar. `pick` says whose level it shows; it follows the engine without a view build.
pub fn level_meter(
    key: &str,
    theme: &Theme,
    s: &AppState,
    pick: fn(&TelemetryState) -> LevelReading,
    height: f32,
) -> El {
    let levels = &s.client.telemetry;

    if !theme.skin.gauge_face.is_empty() {
        let gw = theme.skin.gauge_width.max(68.0);
        let gh = theme.skin.gauge_height.max(48.0);
        let mut gauge = el()
            .key(key)
            .size(gw, gh)
            .radius(5.0)
            .fill(argb(0xFF1A120A))
            .border(1.0, theme.border_medium())
            .clip_rounded(5.0);

        if let Some(px) = s.assets.image(theme.skin.gauge_face) {
            gauge = gauge.child(el().size(gw, gh).absolute(0.0, 0.0).pixels_fit(&px, SurfaceFit::Fill));
        }

        // Studio 1973 analog VU needle: ballistic RMS sweep (±42°) + PPM red peak dot
        let error = theme.error();
        let needle = s.live_levels.shape(key, levels, move |t, sh| {
            let r = pick(t);
            let pivot = [gw * 0.5, gh * 1.06];
            let angle_deg = -42.0 + r.vu_rms_norm.clamp(0.0, 1.0) * 84.0;
            let rad = angle_deg * PI / 180.0;
            let len = gh * 0.86;
            let tip = [pivot[0] + rad.sin() * len, pivot[1] - rad.cos() * len];
            let needle_col = if r.clipped { error } else { argb(0xFF1D150D) };
            let mut sh = sh.view_box(gw, gh).line(pivot, tip, 1.4, LineCap::Round, needle_col);

            if r.vu_peak_db > -58.0 {
                let peak_norm = (((r.vu_peak_db as f32) + 60.0) / 60.0).clamp(0.0, 1.0);
                let p_ang = (-42.0 + peak_norm * 84.0) * PI / 180.0;
                let p_r = gh * 0.80;
                let dot = [pivot[0] + p_ang.sin() * p_r, pivot[1] - p_ang.cos() * p_r];
                sh = sh.line(dot, dot, 4.2, LineCap::Round, error);
            }

            sh
        });
        return gauge.child(canvas_live(&needle).size(gw, gh).absolute(0.0, 0.0));
    }

    // Standard vertical 8-segment non-linear dBFS LED ladder + 2-second peak-hold tick (vuMeter.ts):
    // 14 px wide, 8 x 5 px segments with 2 px gap (54 px tall), or inside a dark smoked window
    // on Studio and Studio 2003 (`studio-skin.css` / `studio-2003-skin.css`).
    let is_studio_2003 = theme.id() == "studio-2003";
    let is_studio = theme.id() == "studio";
    let is_high_gain = theme.id() == "high-gain";
    let has_smoked_housing = is_studio_2003 || is_studio || is_high_gain;
    let w = if has_smoked_housing { 12.0 } else { 14.0 };
    let h = if has_smoked_housing {
        (height - 6.0).max(20.0)
    } else {
        height
    };
    let green = theme.success();
    let yellow = theme.warning();
    let red = theme.error();
    let off = if is_studio {
        argb(0xFF3A3C40)
    } else if is_studio_2003 {
        argb(0xFF34383F)
    } else if is_high_gain {
        argb(0xFF2B2D32)
    } else {
        set_alpha(theme.text(), 0.14)
    };
    let hold_col = set_alpha(Color::WHITE, 0.85);
    let ladder = s.live_levels.shape(key, levels, move |t, sh| {
        const THRESHOLDS: [f64; 8] = [-48.0, -36.0, -24.0, -18.0, -12.0, -9.0, -6.0, -3.0];
        let r = pick(t);
        let segments = THRESHOLDS.len();
        let gap = 2.0_f32;
        let seg_h = ((h - gap * (segments as f32 - 1.0)) / segments as f32).max(2.5);
        let pitch = seg_h + gap;
        let mut sh = sh.view_box(w, h);
        let mut hold_idx: Option<usize> = None;

        if r.peak_hold_db.is_finite() && r.peak_hold_db >= THRESHOLDS[0] {
            for (i, &th) in THRESHOLDS.iter().enumerate() {
                if r.peak_hold_db >= th {
                    hold_idx = Some(i);
                }
            }
        }

        for (i, &th) in THRESHOLDS.iter().enumerate() {
            let y = h - (i as f32) * pitch - seg_h;
            let lit = r.peak_db.is_finite() && r.peak_db >= th;
            let is_top_clip = i + 1 == segments && r.clipped;
            let col = if is_top_clip {
                red
            } else if lit {
                if i >= 6 {
                    red
                } else if i >= 4 {
                    yellow
                } else {
                    green
                }
            } else {
                off
            };
            sh = sh.line([0.0, y + seg_h * 0.5], [w, y + seg_h * 0.5], seg_h, LineCap::Butt, col);

            if hold_idx == Some(i) && !lit {
                sh = sh.line([0.0, y + 1.0], [w, y + 1.0], 2.0, LineCap::Butt, hold_col);
            }
        }

        sh
    });

    if is_studio || is_high_gain {
        el().key(key)
            .size(w + 6.0, height)
            .center()
            .radius(4.0)
            .gradient(argb(0xFF17181B), argb(0xFF26282C))
            .border(1.0, argb(0x591C1C18))
            .child(canvas_live(&ladder).size(w, h))
    } else if is_studio_2003 {
        el().key(key)
            .size(w + 6.0, height)
            .center()
            .radius(3.0)
            .fill(argb(0xFF1D1F23))
            .border(1.0, argb(0xFF5A5954))
            .child(canvas_live(&ladder).size(w, h))
    } else {
        el().key(key).size(w, h).child(canvas_live(&ladder).size(w, h))
    }
}

// ── Dropdown (the WebView's `<select>`) and segmented control ─────────────────────

/// Dropdown trigger: the current choice and a chevron. A press opens its list
/// ([`build_dropdown_overlay`]) under the trigger; picking a row calls `on_pick` with its index
/// in `items` (headings never pick). `w` None sizes it to its label.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn dropdown<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    label: &str,
    w: Option<f32>,
    h: f32,
    items: Vec<DropdownItem>,
    on_pick: F,
) -> El
where
    F: Fn(&mut AppState, usize) + 'static,
{
    dropdown_core(key, s, theme, label, w, h, items, Rc::new(on_pick))
}

fn attach_dropdown_trigger(
    trig: El,
    key: &str,
    fallback_size: [f32; 2],
    items: Vec<DropdownItem>,
    pick: IndexPickCb,
) -> El {
    let k_layout = key.to_string();
    let k_press = key.to_string();
    let disabled = items.iter().all(|it| !it.is_pickable());
    let trig = trig.on_drawn_layout_tx(move |s: &mut AppState, r, tx: &mut Tx| {
        s.anchor_rects.insert(k_layout.clone(), r);
        tx.live_only();
    });

    if disabled {
        return trig.opacity(0.45).disabled(true);
    }

    trig.focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            if s.dropdown.as_ref().is_some_and(|d| d.key == k_press) {
                s.dropdown = None;
                return;
            }

            let anchor = s.anchor_rects.get(&k_press).copied().unwrap_or([
                s.viewport[0] * 0.5 - 100.0,
                s.viewport[1] * 0.4,
                fallback_size[0],
                fallback_size[1],
            ]);
            let highlighted = DropdownMenu::initial_highlight(&items);
            s.dropdown = Some(DropdownMenu {
                key: k_press.clone(),
                anchor,
                items: items.clone(),
                highlighted,
                on_pick: pick.clone(),
            });
        })
}

#[allow(clippy::too_many_arguments)]
fn dropdown_core(
    key: &str,
    s: &AppState,
    theme: &Theme,
    label: &str,
    w: Option<f32>,
    h: f32,
    items: Vec<DropdownItem>,
    pick: IndexPickCb,
) -> El {
    let open = s.dropdown.as_ref().is_some_and(|d| d.key == key);
    let mut trig = row()
        .key(key)
        .role("combobox")
        .h(h)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, if open { theme.accent() } else { theme.border() })
        .hover_border(theme.accent())
        .child(
            text(label)
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted()));

    if let Some(width) = w {
        trig = trig.w(width);
    }

    attach_dropdown_trigger(trig, key, [200.0, 28.0], items, pick)
}

/// Compact square icon trigger (e.g. `ui-more` for `⋯` menus) that opens the shared dropdown overlay
/// without squeezing text next to a chevron.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn icon_dropdown<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon_name: &str,
    w: f32,
    h: f32,
    icon_size: f32,
    items: Vec<DropdownItem>,
    on_pick: F,
) -> El
where
    F: Fn(&mut AppState, usize) + 'static,
{
    icon_dropdown_core(key, s, theme, icon_name, w, h, icon_size, items, Rc::new(on_pick))
}

#[allow(clippy::too_many_arguments)]
fn icon_dropdown_core(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon_name: &str,
    w: f32,
    h: f32,
    icon_size: f32,
    items: Vec<DropdownItem>,
    pick: IndexPickCb,
) -> El {
    let open = s.dropdown.as_ref().is_some_and(|d| d.key == key);
    let trig = el()
        .key(key)
        .role("button")
        .size(w, h)
        .center()
        .radius(6.0)
        .fill(if open { theme.accent_tint() } else { Color::TRANSPARENT })
        .border(1.0, if open { theme.accent() } else { theme.border() })
        .hover_fill(set_alpha(theme.text(), 0.08))
        .hover_border(theme.accent())
        .child(icon_el(
            &s.assets,
            icon_name,
            icon_size,
            if open { theme.accent() } else { theme.text_secondary() },
        ));
    attach_dropdown_trigger(trig, key, [w, h], items, pick)
}

/// The open dropdown's list, under its trigger (above it when there is more room there).
pub fn build_dropdown_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(dd) = &s.dropdown else {
        return el();
    };
    let [ax, ay, aw, ah] = dd.anchor;
    let est_label_w = dd
        .items
        .iter()
        .map(|it| {
            let main = it.label.chars().count() as f32 * 7.2 + 44.0 + if it.icon.is_some() { 22.0 } else { 0.0 };
            let sub = it
                .subtitle
                .as_ref()
                .map(|sub| sub.chars().count() as f32 * 6.0 + 10.0)
                .unwrap_or(0.0);
            main + sub
        })
        .fold(0.0_f32, f32::max);
    let width = aw
        .max(160.0)
        .max(est_label_w.min(420.0))
        .min((s.viewport[0] - 16.0).max(160.0));
    let content_h: f32 = dd
        .items
        .iter()
        .map(|it| if it.header { 24.0 } else { 28.0 })
        .sum::<f32>()
        + 10.0;
    let below = (s.viewport[1] - (ay + ah) - 10.0).max(0.0);
    let above = (ay - 10.0).max(0.0);
    let cap = 380.0_f32.min(s.dialog_room().max(80.0));
    let (y, max_h) = if below >= content_h.min(cap) || below >= above {
        let hh = below.min(cap).max(80.0);
        let top = (ay + ah + 4.0).clamp(8.0, (s.viewport[1] - hh - 8.0).max(8.0));
        (top, hh)
    } else {
        let hh = content_h.min(above).min(cap).max(80.0);
        ((ay - 4.0 - hh).clamp(8.0, (s.viewport[1] - hh - 8.0).max(8.0)), hh)
    };
    let x = ax.clamp(8.0, (s.viewport[0] - s.fit_w(width) - 8.0).max(8.0));

    let mut list = col().w_full().gap(1.0);

    for (idx, it) in dd.items.iter().enumerate() {
        if it.note {
            list = list.child(
                el().w_full().px(10.0).py(6.0).child(
                    text(it.label.as_str())
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.modal_text_muted())
                        .w_full()
                        .wrap(),
                ),
            );
            continue;
        }

        if it.header {
            list = list.child(
                el().w_full().h(24.0).px(10.0).pt(8.0).child(
                    text(it.label.to_uppercase())
                        .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                ),
            );
            continue;
        }

        let highlighted = dd.highlighted == Some(idx);
        let fill_col = if it.selected {
            theme.accent_tint()
        } else if highlighted {
            set_alpha(theme.modal_text(), 0.10)
        } else {
            Color::TRANSPARENT
        };
        let mut r = row()
            .key(format!("dd/{}/{idx}", dd.key))
            .role("option")
            .w_full()
            .h(28.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(5.0)
            .fill(fill_col);

        if let Some(ic) = &it.icon {
            r = r.child(icon_el(
                &s.assets,
                ic,
                13.0,
                if it.selected {
                    theme.accent()
                } else {
                    theme.modal_text_secondary()
                },
            ));
        }

        let label_el = if let Some(sub) = &it.subtitle {
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(it.label.as_str())
                        .font(theme.ui_font(12.0, if it.selected { 600.0 } else { 400.0 }))
                        .color(if it.selected {
                            theme.accent()
                        } else {
                            theme.modal_text()
                        })
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    text(sub.as_str())
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.modal_text_muted()),
                )
        } else {
            text(it.label.as_str())
                .font(theme.ui_font(12.0, if it.selected { 600.0 } else { 400.0 }))
                .color(if it.selected {
                    theme.accent()
                } else {
                    theme.modal_text()
                })
                .grow(1.0)
                .min_w(0.0)
                .truncate()
        };
        r = r.child(label_el).child(if it.selected {
            icon_el(&s.assets, "ui-check", 11.0, theme.accent())
        } else {
            el().size(11.0, 11.0)
        });

        if it.disabled {
            r = r.opacity(0.42).disabled(true);
        } else {
            let f = dd.on_pick.clone();
            r = r
                .focusable(true)
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.dropdown = None;
                    f(s, idx);
                });
        }

        list = list.child(r);
    }

    let card = col()
        .key("dd/card")
        .w(s.fit_w(width))
        .max_h(s.dialog_room())
        .padding(4.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(8.0, 22.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            col()
                .key(format!("dd/scroll/{}", dd.key))
                .w_full()
                .max_h((max_h - 8.0).max(40.0))
                .scroll_with_bar(theme)
                .child(list),
        );

    el().key("dd/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.dropdown = None)
        .child(card.absolute(x, y))
}

/// Records an element's screen bounds under `anchor_key` in `s.anchor_rects` without forcing a redraw.
pub fn record_anchor(el_in: El, anchor_key: &str) -> El {
    let k = anchor_key.to_string();
    el_in.on_drawn_layout_tx(move |s: &mut AppState, r, tx: &mut Tx| {
        s.anchor_rects.insert(k.clone(), r);
        tx.live_only();
    })
}

/// Computes a clamped `(x, y)` position for a popover of size `(card_w, card_h)` anchored to
/// `anchor_key` (falling back to `(fallback_x, fallback_y)` if not yet measured).
pub fn anchored_popover_pos(
    s: &AppState,
    anchor_key: &str,
    card_w: f32,
    card_h: f32,
    prefer_above: bool,
    fallback_x: f32,
    fallback_y: f32,
) -> (f32, f32) {
    let max_x = (s.viewport[0] - card_w - 8.0).max(8.0);
    let max_y = (s.viewport[1] - card_h - 8.0).max(8.0);
    let Some(&[ax, ay, aw, ah]) = s.anchor_rects.get(anchor_key) else {
        return (fallback_x.clamp(8.0, max_x), fallback_y.clamp(8.0, max_y));
    };
    let x = if ax + card_w <= s.viewport[0] - 8.0 {
        ax.max(8.0)
    } else {
        (ax + aw - card_w).clamp(8.0, max_x)
    };
    let below_y = ay + ah + 6.0;
    let above_y = ay - card_h - 6.0;
    let y = if prefer_above {
        if above_y >= 8.0 {
            above_y
        } else {
            below_y.clamp(8.0, max_y)
        }
    } else if below_y + card_h <= s.viewport[1] - 8.0 {
        below_y
    } else if above_y >= 8.0 {
        above_y
    } else {
        below_y.clamp(8.0, max_y)
    };
    (x, y)
}

/// Reusable Tag Pill Input: removable tag chips, comma/Enter text input, and clickable suggestions.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn tag_pill_input<FEdit, FAdd, FRemove>(
    key: &str,
    theme: &Theme,
    assets: &Assets,
    tags: &[String],
    suggestions: &[String],
    input_state: &TextEdit,
    placeholder: &str,
    on_edit: FEdit,
    on_add: FAdd,
    on_remove: FRemove,
) -> El
where
    FEdit: Fn(&mut AppState) -> &mut TextEdit + 'static,
    FAdd: Fn(&mut AppState, String) + 'static,
    FRemove: Fn(&mut AppState, String) + 'static,
{
    tag_pill_input_core(
        key,
        theme,
        assets,
        tags,
        suggestions,
        input_state,
        placeholder,
        Rc::new(on_edit),
        Rc::new(on_add),
        Rc::new(on_remove),
    )
}

#[allow(clippy::too_many_arguments)]
fn tag_pill_input_core(
    key: &str,
    theme: &Theme,
    assets: &Assets,
    tags: &[String],
    suggestions: &[String],
    input_state: &TextEdit,
    placeholder: &str,
    edit_rc: TextEditGetter,
    add_rc: StringCb,
    rem_rc: StringCb,
) -> El {
    let mut chips = row().w_full().gap(5.0).flex_wrap();

    for tg in tags {
        let t_rem = tg.clone();
        let rem = rem_rc.clone();
        chips = chips.child(
            row()
                .key(format!("{key}/chip/{tg}"))
                .h(22.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(11.0)
                .fill(theme.accent_tint())
                .border(1.0, theme.accent())
                .child(text(tg.as_str()).font(theme.ui_font(10.5, 600.0)).color(theme.accent()))
                .child(
                    el().size(14.0, 14.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| rem(s, t_rem.clone()))
                        .child(icon_el(assets, "ui-close", 8.0, theme.accent())),
                ),
        );
    }

    let add_submit = add_rc.clone();
    let add_btn_cb = add_rc.clone();
    let edit_input = edit_rc.clone();
    let edit_submit = edit_rc.clone();
    let edit_btn = edit_rc;
    let input_row = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            el().grow(1.0)
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(input_state, theme.ui_font(11.5, 400.0))
                        .single_line()
                        .label(placeholder)
                        .placeholder(placeholder, theme.modal_text_muted())
                        .color(theme.modal_text())
                        .w_full()
                        .on_edit(move |s: &mut AppState| &mut **edit_input(s))
                        .on_submit(move |s: &mut AppState, _tx| {
                            let val = edit_submit(s).text.trim().to_string();

                            if !val.is_empty() {
                                add_submit(s, val);
                            }
                        }),
                ),
        )
        .child(skinned_button(
            &format!("{key}/add"),
            theme,
            assets,
            ButtonLook::Edged,
            Some("ui-plus"),
            Some(tr("common.add")),
            None,
            28.0,
            10.0,
            input_state.text.trim().is_empty(),
            move |s| {
                let val = edit_btn(s).text.trim().to_string();

                if !val.is_empty() {
                    add_btn_cb(s, val);
                }
            },
        ));

    let q = input_state.text.trim().to_ascii_lowercase();
    let avail_sugg: Vec<&String> = suggestions
        .iter()
        .filter(|sg| !tags.iter().any(|t| t.eq_ignore_ascii_case(sg)))
        .filter(|sg| q.is_empty() || sg.to_ascii_lowercase().contains(&q))
        .take(12)
        .collect();

    let mut out = col().w_full().gap(6.0);

    if !tags.is_empty() {
        out = out.child(chips);
    }

    out = out.child(input_row);

    if !avail_sugg.is_empty() {
        let mut srow = row().w_full().gap(4.0).flex_wrap();

        for sg in avail_sugg {
            let sg_add = sg.clone();
            let add_c = add_rc.clone();
            srow = srow.child(
                row()
                    .key(format!("{key}/sugg/{sg}"))
                    .role("button")
                    .focusable(true)
                    .h(24.0)
                    .px(7.0)
                    .center()
                    .radius(10.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| add_c(s, sg_add.clone()))
                    .child(
                        text(format!("+ {sg}"))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.modal_text_secondary()),
                    ),
            );
        }

        out = out.child(srow);
    }

    out
}

/// Segmented control (the WebView's `.sg-segmented`): joined cells, the active one tinted.
#[inline]
pub fn segmented<F>(key: &str, theme: &Theme, labels: &[String], active: Option<usize>, h: f32, on_pick: F) -> El
where
    F: Fn(&mut AppState, usize) + 'static,
{
    segmented_core(key, theme, labels, active, h, Rc::new(on_pick))
}

fn segmented_core(key: &str, theme: &Theme, labels: &[String], active: Option<usize>, h: f32, pick: IndexPickCb) -> El {
    let h = h.max(30.0);
    let mut seg = row()
        .key(key)
        .role("group")
        .h(h)
        .padding(2.0)
        .gap(2.0)
        .center_y()
        .radius(7.0)
        .fill(theme.input())
        .border(1.0, theme.border());

    for (idx, lbl) in labels.iter().enumerate() {
        let on = active == Some(idx);
        let f = pick.clone();
        seg = seg.child(
            text(lbl.as_str())
                .font(theme.ui_font(11.5, if on { 600.0 } else { 500.0 }))
                .color(if on { theme.text() } else { theme.text_secondary() })
                .align(Align::Center)
                .align_y(Align::Center)
                .key(format!("{key}/{idx}"))
                .role("button")
                .focusable(true)
                .h(h - 6.0)
                .px(10.0)
                .radius(5.0)
                .fill(if on { theme.accent_tint() } else { Color::TRANSPARENT })
                .border(1.0, if on { theme.accent() } else { Color::TRANSPARENT })
                .hover_fill(if on {
                    theme.accent_tint()
                } else {
                    set_alpha(theme.text(), 0.07)
                })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| f(s, idx)),
        );
    }

    seg
}

/// The WebView's `.tab-btn` (`components.css`): a 12 px label, transparent until hover; the active
/// tab gets the button fill and a 2 px accent ring.
#[inline]
pub fn pill_tab<F>(key: &str, theme: &Theme, label: &str, active: bool, on_press: F) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    pill_tab_label_face(key, theme, label, active).on_press(on_press)
}

fn pill_tab_label_face(key: &str, theme: &Theme, label: &str, active: bool) -> El {
    let label = text(label)
        .font(theme.ui_font(12.5, 500.0))
        .color(if active { theme.text() } else { theme.text_secondary() })
        .align(Align::Center)
        .align_y(Align::Center);
    pill_tab_face(label, key, theme, active)
}

/// [`pill_tab`] around any content (the TONE3000 logo).
#[inline]
pub fn pill_tab_with<F>(key: &str, theme: &Theme, content: El, active: bool, on_press: F) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    pill_tab_face(row().gap(6.0).center().child(content), key, theme, active).on_press(on_press)
}

fn pill_tab_face(tab: El, key: &str, theme: &Theme, active: bool) -> El {
    tab.key(key)
        .role("tab")
        .focusable(true)
        .h(28.0)
        .px(11.0)
        .radius(8.0)
        .fill(if active { theme.tab_bg() } else { Color::TRANSPARENT })
        .border(
            if active { 2.0 } else { 1.0 },
            if active { theme.accent() } else { Color::TRANSPARENT },
        )
        .hover_fill(theme.tab_bg())
        .cursor(Cursor::Pointer)
}

use rune::tok::{Family, TextStyle};
use rune::{Color, El, Pixels, Shadow, SurfaceFit, el};
use std::f32::consts::PI;

#[path = "theme_types.rs"]
mod theme_types;
pub use theme_types::*;

#[allow(dead_code)]
mod generated_theme_data {
    use super::theme_types::*;
    include!("theme_tokens.generated.rs");
    include!("theme_controls.generated.rs");
}
pub use generated_theme_data::{CONTROL_SKINS, THEMES};

/// Decodes 8-bit sRGB channel (0..255) into Rune's linear sRGB float space.
#[inline]
pub fn srgb_u8_to_linear(v: u8) -> f32 {
    let s = v as f32 / 255.0;

    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Encodes linear sRGB float (0..1) back to 8-bit sRGB channel (0..255).
#[inline]
pub fn linear_to_srgb_u8(v: f32) -> u8 {
    let c = v.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Converts 0xAARRGGBB (sRGB from ThemeTokens / ThemeControls) into Rune's linear `Color`.
#[inline]
pub fn argb(value: u32) -> Color {
    let a = ((value >> 24) & 0xFF) as f32 / 255.0;
    let r = srgb_u8_to_linear(((value >> 16) & 0xFF) as u8);
    let g = srgb_u8_to_linear(((value >> 8) & 0xFF) as u8);
    let b = srgb_u8_to_linear((value & 0xFF) as u8);
    Color { r, g, b, a }
}

/// Converts a linear Rune `Color` back into 0xAARRGGBB sRGB.
#[inline]
pub fn color_to_argb(c: Color) -> u32 {
    let a = (c.a.clamp(0.0, 1.0) * 255.0).round() as u32;
    let r = linear_to_srgb_u8(c.r) as u32;
    let g = linear_to_srgb_u8(c.g) as u32;
    let b = linear_to_srgb_u8(c.b) as u32;
    (a << 24) | (r << 16) | (g << 8) | b
}

#[inline]
pub fn visible(argb_val: u32) -> bool {
    (argb_val >> 24) != 0
}

#[inline]
pub fn set_alpha(c: Color, alpha: f32) -> Color {
    Color {
        a: alpha.clamp(0.0, 1.0),
        ..c
    }
}

#[inline]
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

/// CSS `saturate(amount)` filter preserving luminance.
#[inline]
pub fn saturate(c: Color, s: f32) -> Color {
    let r = (0.213 + 0.787 * s) * c.r + (0.715 - 0.715 * s) * c.g + (0.072 - 0.072 * s) * c.b;
    let g = (0.213 - 0.213 * s) * c.r + (0.715 + 0.285 * s) * c.g + (0.072 - 0.072 * s) * c.b;
    let b = (0.213 - 0.213 * s) * c.r + (0.715 - 0.715 * s) * c.g + (0.072 + 0.928 * s) * c.b;
    Color {
        r: r.clamp(0.0, 1.0),
        g: g.clamp(0.0, 1.0),
        b: b.clamp(0.0, 1.0),
        a: c.a,
    }
}

/// WCAG relative luminance 0..1 (Rune `Color` channels are already linear).
#[inline]
pub fn luminance(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

#[inline]
pub fn font_family_for(name: &'static str) -> Family {
    match name {
        "Oswald" => Family::Named("Oswald, Inter"),
        "Archivo" => Family::Named("Archivo, Inter"),
        "Fraunces" => Family::Named("Fraunces, Inter"),
        "Inter" | "Arial" | "" => Family::Sans,
        other => Family::Named(other),
    }
}

pub fn find_theme(name: &str) -> (&'static ThemeInfo, &'static ControlSkin) {
    let norm = match name {
        "default" | "gritty" | "" => "dark",
        other => other,
    };

    let info = THEMES
        .iter()
        .find(|t| t.id == norm)
        .or_else(|| THEMES.iter().find(|t| t.id == "dark"))
        .unwrap_or(&THEMES[0]);
    let skin = CONTROL_SKINS
        .iter()
        .find(|s| s.id == info.id)
        .unwrap_or(&CONTROL_SKINS[0]);
    (info, skin)
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub info: &'static ThemeInfo,
    pub skin: &'static ControlSkin,
    /// How much larger text is set where it is then drawn smaller (`with_text_held`); 1 elsewhere.
    pub text_hold: f32,
}

impl Theme {
    pub fn by_name(name: &str) -> Self {
        let (info, skin) = find_theme(name);
        Self {
            info,
            skin,
            text_hold: 1.0,
        }
    }

    /// The theme for what is drawn at `zoom`: under 1, its text still comes out at the size asked for.
    pub fn with_text_held(self, zoom: f32) -> Self {
        Self {
            text_hold: 1.0 / zoom.min(1.0),
            ..self
        }
    }

    pub fn id(&self) -> &'static str {
        self.info.id
    }

    pub fn label(&self) -> &'static str {
        self.info.label
    }

    pub fn is_light(&self) -> bool {
        !self.info.dark
    }

    /// Theme-aware corner radius. Stage uses crisp near-square corners (2–4 px)
    /// matching `stage.css` `--radius-*`, while other themes keep their rounded radii.
    pub fn corner(&self, r: f32) -> f32 {
        if self.id() == "stage" {
            if r <= 0.0 {
                0.0
            } else if r <= 4.0 {
                2.0
            } else if r <= 9.0 {
                3.0
            } else {
                4.0
            }
        } else {
            r
        }
    }

    pub fn t(&self) -> &'static ThemeTokens {
        self.info.tokens
    }

    pub fn accent(&self) -> Color {
        argb(self.t().accent)
    }
    pub fn accent_hover(&self) -> Color {
        argb(self.t().accent_hover)
    }
    pub fn accent_dark(&self) -> Color {
        argb(self.t().accent_dark)
    }
    pub fn success(&self) -> Color {
        argb(self.t().success)
    }
    pub fn info_col(&self) -> Color {
        argb(self.t().info)
    }
    pub fn error(&self) -> Color {
        argb(self.t().error)
    }
    pub fn warning(&self) -> Color {
        argb(self.t().warning)
    }

    pub fn bg(&self) -> Color {
        argb(self.t().bg_primary)
    }
    pub fn bar(&self) -> Color {
        argb(self.t().bg_secondary)
    }
    pub fn tertiary(&self) -> Color {
        argb(self.t().bg_tertiary)
    }
    pub fn surface(&self) -> Color {
        argb(self.t().bg_surface)
    }
    pub fn elevated(&self) -> Color {
        argb(self.t().bg_elevated)
    }
    pub fn panel(&self) -> Color {
        argb(self.t().bg_panel)
    }
    pub fn card(&self) -> Color {
        argb(self.t().bg_card)
    }
    pub fn input(&self) -> Color {
        argb(self.t().bg_input)
    }
    pub fn header(&self) -> Color {
        argb(self.t().bg_header)
    }
    pub fn footer(&self) -> Color {
        argb(self.t().bg_footer)
    }

    pub fn text(&self) -> Color {
        argb(self.t().text_primary)
    }
    pub fn text_secondary(&self) -> Color {
        argb(self.t().text_secondary)
    }
    pub fn text_tertiary(&self) -> Color {
        argb(self.t().text_tertiary)
    }
    pub fn text_muted(&self) -> Color {
        argb(self.t().text_muted)
    }
    pub fn text_on_dark(&self) -> Color {
        argb(self.t().text_on_dark)
    }
    pub fn text_on_dark_secondary(&self) -> Color {
        argb(self.t().text_on_dark_secondary)
    }

    pub fn border(&self) -> Color {
        argb(self.t().border_light)
    }
    pub fn border_medium(&self) -> Color {
        argb(self.t().border_medium)
    }
    pub fn border_strong(&self) -> Color {
        argb(self.t().border_strong)
    }

    pub fn control_bg(&self) -> Color {
        argb(self.t().control_bg)
    }
    pub fn control_knob_bg(&self) -> Color {
        argb(self.t().control_knob_bg)
    }
    pub fn control_border(&self) -> Color {
        argb(self.t().control_border)
    }
    pub fn knob_ring_start(&self) -> Color {
        argb(self.t().knob_ring_start)
    }
    pub fn knob_ring_end(&self) -> Color {
        argb(self.t().knob_ring_end)
    }
    pub fn knob_ring_track(&self) -> Color {
        argb(self.t().knob_ring_track)
    }

    pub fn plot_grid(&self) -> Color {
        argb(self.t().eq_curve_grid)
    }
    pub fn plot_curve(&self) -> Color {
        argb(self.t().eq_curve_response)
    }
    pub fn plot_handle_stroke(&self) -> Color {
        argb(self.t().eq_curve_handle_stroke)
    }
    pub fn plot_spectrum_top(&self) -> Color {
        argb(self.t().eq_curve_spectrum_fill_top)
    }
    pub fn plot_spectrum_line(&self) -> Color {
        argb(self.t().eq_curve_spectrum_line)
    }

    pub fn modal_bg(&self) -> Color {
        argb(self.t().modal_bg)
    }
    pub fn modal_bg_raised(&self) -> Color {
        argb(self.t().modal_bg_raised)
    }
    pub fn modal_border(&self) -> Color {
        argb(self.t().modal_border)
    }
    pub fn modal_text(&self) -> Color {
        argb(self.t().modal_text)
    }
    pub fn modal_text_secondary(&self) -> Color {
        argb(self.t().modal_text_secondary)
    }
    pub fn modal_text_muted(&self) -> Color {
        argb(self.t().modal_text_muted)
    }

    pub fn button_bg(&self) -> Color {
        argb(self.t().button_bg)
    }
    /// The key colour for something lettered in `text()`. A theme whose keys have their own ink
    /// (cream keys in a dark theme) gives its raised surface instead, or the text would not show.
    pub fn tab_bg(&self) -> Color {
        let (a, b) = (luminance(self.button_bg()) + 0.05, luminance(self.text()) + 0.05);

        if a.max(b) / a.min(b) >= 3.0 {
            self.button_bg()
        } else {
            self.elevated()
        }
    }
    pub fn button_border(&self) -> Color {
        argb(self.t().button_border)
    }
    pub fn preset_favorite(&self) -> Color {
        argb(self.t().preset_favorite)
    }
    pub fn preset_unsaved_ink(&self) -> Color {
        argb(self.t().preset_unsaved_ink)
    }
    pub fn preset_unsaved_border(&self) -> Color {
        argb(self.t().preset_unsaved_border)
    }

    pub fn accent_fill(&self) -> Color {
        if self.is_light() {
            self.accent()
        } else {
            mix(self.accent(), self.panel(), 0.2)
        }
    }

    pub fn on_accent(&self) -> Color {
        contrast_ink(self.accent_fill())
    }

    pub fn accent_tint(&self) -> Color {
        set_alpha(self.accent(), if self.is_light() { 0.12 } else { 0.14 })
    }

    /// `--signal-route-main`: secondary text mixed with 22% success green.
    pub fn cable_colour(&self) -> Color {
        mix(self.text_secondary(), self.success(), 0.22)
    }

    /// The UI's own text is 11 or more, but for badges and units, given a size below 10, which are 10.
    pub fn ui_font(&self, size: f32, weight: f32) -> TextStyle {
        self.exact_font(size.max(if size < 10.0 { 10.0 } else { 11.0 }) * self.text_hold, weight)
    }

    /// `ui_font` at a size somebody else chose, such as a layout's author.
    pub fn exact_font(&self, size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight).family(font_family_for(self.skin.body.family))
    }

    pub fn title_font(&self, size: f32) -> TextStyle {
        let scale = if self.skin.title_scale > 0.0 {
            self.skin.title_scale
        } else {
            1.0
        };
        TextStyle::new(size * scale, self.skin.title.weight as f32).family(font_family_for(self.skin.title.family))
    }

    pub fn control_text_style(&self, ct: &ControlText) -> TextStyle {
        let size = ct.size * self.text_hold;
        TextStyle::new(size, ct.weight as f32)
            .family(font_family_for(ct.family))
            .tracking(ct.tracking * size)
    }
}

/// Applies a `ControlBox` (vertical fill/gradient, border, radius, ring, drop shadow, inset lines) to a Rune `El`.
/// Contrasting foreground ink (white or dark charcoal) chosen from background luminance.
pub fn contrast_ink(bg: Color) -> Color {
    let white_contrast = 1.05 / (luminance(bg) + 0.05);

    if white_contrast >= 4.5 {
        Color::WHITE
    } else {
        argb(0xFF16161C)
    }
}

pub fn apply_control_box(mut node: El, b: &ControlBox, radius_override: Option<f32>) -> El {
    let r = radius_override.unwrap_or(b.radius).max(0.0);

    if r > 0.0 {
        node = node.radius(r);
    }

    let top = argb(b.fill_top);
    let bot = argb(b.fill_bottom);

    if visible(b.fill_top) || visible(b.fill_bottom) {
        if b.fill_top == b.fill_bottom {
            node = node.fill(top);
        } else {
            node = node.gradient(top, bot);
        }
    }

    if b.border > 0.0 && visible(b.border_colour) {
        node = node.border(b.border, argb(b.border_colour));
    }

    if b.ring > 0.0 && visible(b.ring_colour) {
        node = node.box_shadow(Shadow {
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            spread: b.ring,
            color: argb(b.ring_colour),
            inset: false,
        });
    }

    if visible(b.drop_colour) && (b.drop_blur > 0.0 || b.drop_y.abs() > 0.01) {
        node = node.box_shadow(Shadow {
            x: 0.0,
            y: b.drop_y,
            blur: b.drop_blur,
            spread: 0.0,
            color: argb(b.drop_colour),
            inset: false,
        });
    }

    if visible(b.highlight) {
        node = node.box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 0.0,
            spread: 0.0,
            color: argb(b.highlight),
            inset: true,
        });
    }

    if visible(b.shade) {
        node = node.box_shadow(Shadow {
            x: 0.0,
            y: -1.0,
            blur: 0.0,
            spread: 0.0,
            color: argb(b.shade),
            inset: true,
        });
    }

    node
}

/// Draws a key, or a module cap of the signal chain, as the web does: its face with the theme's
/// `backdrop` on it, inside the border, standing on its wall. The wall is the face's own rounded
/// shape again lower down (CSS's hard `0 Npx 0` shadows), so it takes no room in the layout.
pub fn apply_key_face<F>(node: El, key: &KeySkin, backdrop: &Backdrop, radius: f32, get_image: F) -> El
where
    F: Fn(&str) -> Option<Pixels>,
{
    apply_key_face_dyn(node, key, backdrop, radius, &get_image)
}

fn apply_key_face_dyn(
    node: El,
    key: &KeySkin,
    backdrop: &Backdrop,
    radius: f32,
    get_image: &dyn Fn(&str) -> Option<Pixels>,
) -> El {
    let hard = |y: f32, spread: f32, colour: u32| Shadow {
        x: 0.0,
        y,
        blur: 0.0,
        spread,
        color: argb(colour),
        inset: false,
    };
    let edge = if visible(key.box_.border_colour) {
        key.box_.border
    } else {
        0.0
    };
    let layers = backdrop_layers_dyn(backdrop, (radius - edge).max(0.0), get_image);

    // The ring goes over the wall, and the lit edges over the backdrop: both are drawn below.
    let mut base = key.box_;
    base.ring = 0.0;

    if !layers.is_empty() {
        base.highlight = 0;
        base.shade = 0;
    }

    let mut node = apply_control_box(node, &base, Some(radius));

    for (y, colour) in wall_bands(key) {
        node = node.box_shadow(hard(y, 0.0, colour));
    }

    if key.box_.ring > 0.0 && visible(key.box_.ring_colour) {
        node = node.box_shadow(hard(0.0, key.box_.ring, key.box_.ring_colour));
    }

    if layers.is_empty() {
        return node;
    }

    let lit_edges = ControlBox {
        fill_top: 0,
        fill_bottom: 0,
        border: 0.0,
        ring: 0.0,
        drop_colour: 0,
        ..key.box_
    };
    let inside = Some(edge);
    node.child(
        el().pin(inside, inside, inside, inside)
            .children(layers)
            .child(apply_control_box(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)),
                &lit_edges,
                Some((radius - edge).max(0.0)),
            )),
    )
}

/// The bands of a key's wall as (depth below the face, colour), lowest first, since Rune paints
/// shadows in the order given: the line along the foot, then the body, a band for each pixel where
/// it shades from its top colour to its bottom one.
fn wall_bands(key: &KeySkin) -> Vec<(f32, u32)> {
    let edge = if visible(key.wall_edge_colour) {
        key.wall_edge
    } else {
        0.0
    };
    let body = key.wall - edge;
    let mut bands = Vec::new();

    if edge > 0.0 {
        bands.push((key.wall, key.wall_edge_colour));
    }

    if body > 0.0 && visible(key.wall_bottom) {
        bands.push((body, key.wall_bottom));

        if key.wall_top != key.wall_bottom {
            let (top, bottom) = (argb(key.wall_top), argb(key.wall_bottom));
            let steps = body.ceil() as u32;

            for step in (1..steps).rev() {
                let t = (step - 1) as f32 / (steps - 1) as f32;
                bands.push((step as f32, color_to_argb(mix(top, bottom, t))));
            }
        }
    }

    bands
}

/// Builds background overlay layers for a `Backdrop` (CSS layers are stored topmost-first, so we paint bottom-to-top).
/// Delegates to a non-generic core so call sites do not monomorphize 190 lines of layer code.
#[inline]
pub fn backdrop_layers<F>(bd: &Backdrop, radius: f32, get_image: F) -> Vec<El>
where
    F: Fn(&str) -> Option<Pixels>,
{
    backdrop_layers_dyn(bd, radius, &get_image)
}

fn backdrop_layers_dyn(bd: &Backdrop, radius: f32, get_image: &dyn Fn(&str) -> Option<Pixels>) -> Vec<El> {
    let mut out = Vec::new();

    for layer in bd.layers.iter().rev() {
        // Determine whether this layer is a fixed-size/edge-pinned sprite or strip vs a full-box fill.
        let full_w = layer.size_mode != 0
            || layer.repeat_x
            || layer.width_unit == 2
            || (layer.width_unit == 1 && layer.width >= 99.0);
        let full_h = layer.size_mode != 0
            || layer.repeat_y
            || layer.height_unit == 2
            || (layer.height_unit == 1 && layer.height >= 99.0);

        let left = if full_w {
            Some(0.0)
        } else if layer.place_x < 0.5 {
            Some(layer.offset_x)
        } else {
            None
        };
        let right = if full_w {
            Some(0.0)
        } else if layer.place_x >= 0.5 {
            Some(-layer.offset_x)
        } else {
            None
        };
        let top = if full_h {
            Some(0.0)
        } else if layer.place_y < 0.5 {
            Some(layer.offset_y)
        } else {
            None
        };
        let bottom = if full_h {
            Some(0.0)
        } else if layer.place_y >= 0.5 {
            Some(-layer.offset_y)
        } else {
            None
        };

        let mut layer_el = el().pin(left, top, right, bottom);

        if !full_w && layer.width_unit == 0 && layer.width > 0.0 {
            layer_el = layer_el.w(layer.width);
        }

        if !full_h && layer.height_unit == 0 && layer.height > 0.0 {
            layer_el = layer_el.h(layer.height);
        }

        if radius > 0.0 && full_w && full_h {
            layer_el = layer_el.radius(radius);
        }

        match layer.kind {
            // Picture (tiled, cover/contain, or fixed-size positioned sprite like corner screws / stitch seams)
            0 => {
                if let Some(px) = get_image(layer.image) {
                    if layer.repeat_x || layer.repeat_y {
                        let tw = if layer.width > 0.0 && layer.width_unit == 0 {
                            layer.width
                        } else {
                            64.0
                        };
                        let th = if layer.height > 0.0 && layer.height_unit == 0 {
                            layer.height
                        } else {
                            tw
                        };
                        layer_el = layer_el.pixels_tile(&px, [tw, th]);
                    } else if !full_w || !full_h {
                        // Fixed-size positioned image (e.g. Studio 2003 13x13 corner screws)
                        layer_el = layer_el.pixels_fit(&px, SurfaceFit::Fit);
                    } else if layer.size_mode == 1 && layer.place_y >= 0.99 {
                        layer_el = cover_from_bottom(layer_el, &px, radius);
                    } else {
                        let fit = if layer.size_mode == 2 {
                            SurfaceFit::Fit
                        } else {
                            SurfaceFit::Fill
                        };
                        layer_el = layer_el.pixels_fit(&px, fit);
                    }

                    out.push(layer_el);
                }
            }
            // Linear gradient (supports fractional, px-stop edge sheens, and cached repeating px patterns)
            1 => {
                if layer.stop_count >= 2 {
                    let stops_slice = &layer.stops[..layer.stop_count];

                    if layer.repeating {
                        if let Some((px, tile_w, tile_h)) = repeating_linear_tile(layer.angle, stops_slice) {
                            layer_el = layer_el.pixels_tile(&px, [tile_w, tile_h]);
                            out.push(layer_el);
                        }
                    } else {
                        let max_px = stops_slice
                            .iter()
                            .filter(|s| s.px && s.at > 0.0)
                            .map(|s| s.at)
                            .fold(0.0_f32, f32::max);
                        let mut stops: Vec<(f32, Color)> = Vec::with_capacity(layer.stop_count);

                        if max_px > 0.0 {
                            for s in stops_slice {
                                let t = if s.px { s.at / max_px } else { s.at };
                                stops.push((t.clamp(0.0, 1.0), argb(s.colour)));
                            }

                            let a = ((layer.angle % 360.0) + 360.0) % 360.0;
                            let mut strip = if (a - 180.0).abs() < 25.0 {
                                el().pin(Some(0.0), Some(0.0), Some(0.0), None).h(max_px)
                            } else if a < 25.0 || a > 335.0 {
                                el().pin(Some(0.0), None, Some(0.0), Some(0.0)).h(max_px)
                            } else if (a - 90.0).abs() < 25.0 {
                                el().pin(Some(0.0), Some(0.0), None, Some(0.0)).w(max_px)
                            } else if (a - 270.0).abs() < 25.0 {
                                el().pin(None, Some(0.0), Some(0.0), Some(0.0)).w(max_px)
                            } else {
                                layer_el
                            };

                            if radius > 0.0 {
                                strip = strip.radius(radius);
                            }

                            let rad = layer.angle * PI / 180.0;
                            out.push(strip.linear_gradient(rad, &stops));
                        } else {
                            for s in stops_slice {
                                stops.push((s.at.clamp(0.0, 1.0), argb(s.colour)));
                            }

                            let rad = layer.angle * PI / 180.0;
                            layer_el = layer_el.linear_gradient(rad, &stops);
                            out.push(layer_el);
                        }
                    }
                }
            }
            // Radial gradient (always full-box positioned via center fraction)
            2 if layer.stop_count >= 2 => {
                let stops_slice = &layer.stops[..layer.stop_count];
                let max_px = stops_slice
                    .iter()
                    .filter(|s| s.px && s.at > 0.0)
                    .map(|s| s.at)
                    .fold(0.0_f32, f32::max);
                let mut stops: Vec<(f32, Color)> = Vec::with_capacity(layer.stop_count);

                for s in stops_slice {
                    let t = if max_px > 0.0 && s.px { s.at / max_px } else { s.at };
                    stops.push((t.clamp(0.0, 1.0), argb(s.colour)));
                }

                let rx = if layer.width > 0.0 && layer.width_unit == 0 {
                    layer.width.max(40.0)
                } else if max_px > 0.0 {
                    max_px.max(24.0)
                } else {
                    360.0
                };
                let ry = if layer.height > 0.0 && layer.height_unit == 0 {
                    layer.height.max(40.0)
                } else if max_px > 0.0 {
                    max_px.max(24.0)
                } else {
                    rx
                };
                let mut rad_el = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));

                if radius > 0.0 {
                    rad_el = rad_el.radius(radius);
                }

                rad_el = rad_el.radial_gradient([layer.place_x, layer.place_y], [rx, ry], &stops);
                out.push(rad_el);
            }
            _ => {}
        }
    }

    out
}

/// CSS `center bottom / cover`: the picture is as wide as the box and stands on its bottom edge, so
/// only its top is cropped. In a box taller than the picture it grows and is cropped at the sides.
fn cover_from_bottom(layer: El, px: &Pixels, radius: f32) -> El {
    let picture = el().w_full().grow(1.0).shrink_by(0.0).pixels_fit(px, SurfaceFit::Fill);
    layer
        .clip_rounded(radius)
        .child(rune::col().w_full().h_full().justify_end().child(picture))
}

/// Synthesizes (and caches) a tiny repeating linear-gradient tile (`Pixels`) for CSS scanlines,
/// radio-dial ticks, and machined grooves (`studio-2003`, `studio-1973`, `studio`, `high-gain`).
fn repeating_linear_tile(angle_deg: f32, stops: &[BackdropStop]) -> Option<(Pixels, f32, f32)> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::hash::{Hash, Hasher};

    let period = stops.last()?.at;

    if !period.is_finite() || period < 1.0 {
        return None;
    }

    let period_px = (period.round() as u32).clamp(2, 128);
    let a = ((angle_deg % 360.0) + 360.0) % 360.0;
    let horizontal = (a - 90.0).abs() < 45.0 || (a - 270.0).abs() < 45.0;
    let reverse = (a - 270.0).abs() < 45.0 || a < 45.0 || a > 315.0;
    let (w, h) = if horizontal {
        (period_px, 1u32)
    } else {
        (1u32, period_px)
    };

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    period_px.hash(&mut hasher);
    horizontal.hash(&mut hasher);
    reverse.hash(&mut hasher);

    for s in stops {
        s.colour.hash(&mut hasher);
        s.at.to_bits().hash(&mut hasher);
    }

    let cache_key = hasher.finish();

    thread_local! {
        static TILE_CACHE: RefCell<HashMap<u64, Pixels>> = RefCell::new(HashMap::new());
    }

    let px = TILE_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();

        if let Some(existing) = map.get(&cache_key) {
            return existing.clone();
        }

        let mut rgba = vec![0u8; (w * h * 4) as usize];

        for i in 0..period_px {
            let pos = if reverse {
                (period_px - 1 - i) as f32 + 0.5
            } else {
                i as f32 + 0.5
            };
            let c = sample_px_stops(stops, pos);
            let off = (i as usize) * 4;
            rgba[off] = ((c >> 16) & 0xFF) as u8;
            rgba[off + 1] = ((c >> 8) & 0xFF) as u8;
            rgba[off + 2] = (c & 0xFF) as u8;
            rgba[off + 3] = ((c >> 24) & 0xFF) as u8;
        }

        let pixels = Pixels::new();
        pixels.set(w, h, rgba);
        map.insert(cache_key, pixels.clone());
        pixels
    });
    Some((px, w as f32, h as f32))
}

fn sample_px_stops(stops: &[BackdropStop], pos: f32) -> u32 {
    if stops.is_empty() {
        return 0;
    }

    if pos <= stops[0].at {
        return stops[0].colour;
    }

    for win in stops.windows(2) {
        let (a, b) = (win[0], win[1]);

        if pos <= b.at {
            let span = b.at - a.at;

            if span <= 1e-4 {
                return b.colour;
            }

            let t = ((pos - a.at) / span).clamp(0.0, 1.0);
            let lerp = |ca: u32, cb: u32, shift: u32| -> u32 {
                let va = ((ca >> shift) & 0xFF) as f32;
                let vb = ((cb >> shift) & 0xFF) as f32;
                ((va + (vb - va) * t).round().clamp(0.0, 255.0) as u32) << shift
            };
            return lerp(a.colour, b.colour, 24)
                | lerp(a.colour, b.colour, 16)
                | lerp(a.colour, b.colour, 8)
                | lerp(a.colour, b.colour, 0);
        }
    }

    stops[stops.len() - 1].colour
}

/// A node class's accent on the signal chain (matching `css/signal-path/nodes.css` and `ChainStrip.cpp`).
pub fn node_class_accent(node_class: &str) -> Color {
    let rgb = match node_class {
        "amp" => 0xF0A24C,
        "cab" => 0xAEB9D0,
        "eq" => 0x61B4D6,
        "dynamics" => 0xCF7575,
        "modulation" => 0x8C79DB,
        "delay" => 0x64C2AA,
        "reverb" => 0x7FA4EE,
        _ => 0x97A1B4,
    };

    argb(0xFF00_0000 | rgb)
}

/// Parallel branch color by branch index (matching `parallel.css`).
pub fn branch_colour(branch: usize) -> Color {
    const COLOURS: [u32; 4] = [0xFFF0A06B, 0xFF8794FF, 0xFF48E078, 0xFFE048A8];
    argb(COLOURS[branch % 4])
}

/// Parses `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(...)`, or `rgba(...)` CSS color strings.
pub fn parse_css_color(raw: &str) -> Option<Color> {
    let s = raw.trim();

    if s.is_empty() || s.eq_ignore_ascii_case("transparent") {
        return None;
    }

    if let Some(hex) = s.strip_prefix('#') {
        if !hex.is_ascii() {
            return None;
        }

        if hex.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            return Some(argb(0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)));
        }

        if hex.len() == 6 {
            let rgb = u32::from_str_radix(hex, 16).ok()?;
            return Some(argb(0xFF00_0000 | rgb));
        }

        if hex.len() == 8 {
            let rgba = u32::from_str_radix(hex, 16).ok()?;
            let a = rgba & 0xFF;
            let rgb = rgba >> 8;
            return Some(argb((a << 24) | rgb));
        }
    }

    if let Some(inner) = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))
        .and_then(|x| x.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();

        if parts.len() >= 3 {
            let r = parts[0].parse::<f32>().ok()?.clamp(0.0, 255.0) as u32;
            let g = parts[1].parse::<f32>().ok()?.clamp(0.0, 255.0) as u32;
            let b = parts[2].parse::<f32>().ok()?.clamp(0.0, 255.0) as u32;
            let a = if parts.len() >= 4 {
                parts[3].parse::<f32>().ok()?.clamp(0.0, 1.0)
            } else {
                1.0
            };
            return Some(set_alpha(argb(0xFF00_0000 | (r << 16) | (g << 8) | b), a));
        }
    }

    None
}

/// Converts HSL (`h` in 0..360, `s`/`l` in 0..1) into an opaque `Color`.
pub fn hsl_to_color(hue_deg: f32, s: f32, l: f32) -> Color {
    let hue = hue_deg.rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = if hue < 60.0 {
        (c, x, 0.0)
    } else if hue < 120.0 {
        (x, c, 0.0)
    } else if hue < 180.0 {
        (0.0, c, x)
    } else if hue < 240.0 {
        (0.0, x, c)
    } else if hue < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let r = ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    argb(0xFF00_0000 | (r << 16) | (g << 8) | b)
}

#[cfg(test)]
mod phase2_theme_tests {
    use super::*;

    #[test]
    fn walls_stand_below_the_face_lowest_band_first() {
        // Studio: a solid body with a line along the foot. Studio 1973's caps shade down theirs.
        let studio = &Theme::by_name("studio").skin.keys.tool;
        assert_eq!(
            wall_bands(studio),
            [(3.0, studio.wall_edge_colour), (2.0, studio.wall_bottom)]
        );

        let cap = &Theme::by_name("studio-1973").skin.nodes.plain.face;
        let bands = wall_bands(cap);
        assert_eq!(bands.iter().map(|b| b.0).collect::<Vec<_>>(), [4.0, 3.0, 2.0, 1.0]);
        assert_eq!((bands[1].1, bands[3].1), (cap.wall_bottom, cap.wall_top));

        assert!(wall_bands(&Theme::by_name("studio-2003").skin.keys.plain).is_empty());
    }

    #[test]
    fn repeating_and_px_stop_backdrops_render_layers() {
        let th2003 = Theme::by_name("studio-2003");
        let lcd = backdrop_layers(&th2003.skin.backdrops.preset_display, 3.0, |_| None);
        // 2 repeating LCD scanlines + 1 fractional green gradient
        assert_eq!(lcd.len(), 3);

        let th1973 = Theme::by_name("studio-1973");
        let dial = backdrop_layers(&th1973.skin.backdrops.preset_display, 3.0, |_| None);
        assert_eq!(dial.len(), 4);

        let shell_hg = Theme::by_name("high-gain");
        let hg_layers = backdrop_layers(&shell_hg.skin.backdrops.shell, 0.0, |_| None);
        assert_eq!(hg_layers.len(), 1);
    }

    #[test]
    fn ballistic_vu_and_peak_hold_track_rms_and_2s_hold() {
        use crate::model::LevelReading;
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let mut r = LevelReading::default();
        let loud = LevelReading {
            peak_db: -6.0,
            rms_db: -18.0,
            ..LevelReading::default()
        };
        r.update_from(loud, t0);
        assert!((r.peak_hold_db - (-6.0)).abs() < 1e-6);
        assert!(r.vu_rms_norm > 0.3 && r.vu_rms_norm < 0.8);
        assert!((r.vu_peak_db - (-6.0)).abs() < 1e-6);

        let quiet = LevelReading {
            peak_db: -50.0,
            rms_db: -60.0,
            ..LevelReading::default()
        };
        r.update_from(quiet, t0 + Duration::from_millis(500));
        // Still inside 2-second hold window
        assert!((r.peak_hold_db - (-6.0)).abs() < 1e-6);
        // PPM peak decays gradually (20 dB / 1.7 s)
        assert!(r.vu_peak_db > -20.0);

        r.update_from(quiet, t0 + Duration::from_millis(2500));
        // Past 2-second hold window -> drops to current peak
        assert!((r.peak_hold_db - (-50.0)).abs() < 1e-6);
    }
}

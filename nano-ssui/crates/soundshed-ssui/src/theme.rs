#![allow(dead_code)]

use rune::tok::{Family, TextStyle};
use rune::{Color, El, Pixels, Shadow, SurfaceFit, el};
use std::f32::consts::PI;

include!(concat!(env!("OUT_DIR"), "/theme_generated.rs"));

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
pub fn with_alpha(c: Color, alpha: f32) -> Color {
    Color { a: (c.a * alpha).clamp(0.0, 1.0), ..c }
}

#[inline]
pub fn set_alpha(c: Color, alpha: f32) -> Color {
    Color { a: alpha.clamp(0.0, 1.0), ..c }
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
}

impl Theme {
    pub fn by_name(name: &str) -> Self {
        let (info, skin) = find_theme(name);
        Self { info, skin }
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

    pub fn t(&self) -> &'static ThemeTokens {
        self.info.tokens
    }

    pub fn accent(&self) -> Color { argb(self.t().accent) }
    pub fn accent_hover(&self) -> Color { argb(self.t().accent_hover) }
    pub fn accent_dark(&self) -> Color { argb(self.t().accent_dark) }
    pub fn success(&self) -> Color { argb(self.t().success) }
    pub fn info_col(&self) -> Color { argb(self.t().info) }
    pub fn error(&self) -> Color { argb(self.t().error) }
    pub fn warning(&self) -> Color { argb(self.t().warning) }

    pub fn bg(&self) -> Color { argb(self.t().bg_primary) }
    pub fn bar(&self) -> Color { argb(self.t().bg_secondary) }
    pub fn tertiary(&self) -> Color { argb(self.t().bg_tertiary) }
    pub fn surface(&self) -> Color { argb(self.t().bg_surface) }
    pub fn elevated(&self) -> Color { argb(self.t().bg_elevated) }
    pub fn panel(&self) -> Color { argb(self.t().bg_panel) }
    pub fn card(&self) -> Color { argb(self.t().bg_card) }
    pub fn input(&self) -> Color { argb(self.t().bg_input) }
    pub fn header(&self) -> Color { argb(self.t().bg_header) }
    pub fn footer(&self) -> Color { argb(self.t().bg_footer) }

    pub fn text(&self) -> Color { argb(self.t().text_primary) }
    pub fn text_secondary(&self) -> Color { argb(self.t().text_secondary) }
    pub fn text_tertiary(&self) -> Color { argb(self.t().text_tertiary) }
    pub fn text_muted(&self) -> Color { argb(self.t().text_muted) }
    pub fn text_on_dark(&self) -> Color { argb(self.t().text_on_dark) }

    pub fn border(&self) -> Color { argb(self.t().border_light) }
    pub fn border_medium(&self) -> Color { argb(self.t().border_medium) }
    pub fn border_strong(&self) -> Color { argb(self.t().border_strong) }

    pub fn control_bg(&self) -> Color { argb(self.t().control_bg) }
    pub fn control_knob_bg(&self) -> Color { argb(self.t().control_knob_bg) }
    pub fn control_border(&self) -> Color { argb(self.t().control_border) }
    pub fn knob_ring_start(&self) -> Color { argb(self.t().knob_ring_start) }
    pub fn knob_ring_end(&self) -> Color { argb(self.t().knob_ring_end) }
    pub fn knob_ring_track(&self) -> Color { argb(self.t().knob_ring_track) }

    pub fn plot_grid(&self) -> Color { argb(self.t().eq_curve_grid) }
    pub fn plot_curve(&self) -> Color { argb(self.t().eq_curve_response) }
    pub fn plot_handle_stroke(&self) -> Color { argb(self.t().eq_curve_handle_stroke) }
    pub fn plot_spectrum_top(&self) -> Color { argb(self.t().eq_curve_spectrum_fill_top) }
    pub fn plot_spectrum_bottom(&self) -> Color { argb(self.t().eq_curve_spectrum_fill_bottom) }
    pub fn plot_spectrum_line(&self) -> Color { argb(self.t().eq_curve_spectrum_line) }

    pub fn modal_bg(&self) -> Color { argb(self.t().modal_bg) }
    pub fn modal_bg_raised(&self) -> Color { argb(self.t().modal_bg_raised) }
    pub fn modal_border(&self) -> Color { argb(self.t().modal_border) }
    pub fn modal_text(&self) -> Color { argb(self.t().modal_text) }
    pub fn modal_text_secondary(&self) -> Color { argb(self.t().modal_text_secondary) }
    pub fn modal_text_muted(&self) -> Color { argb(self.t().modal_text_muted) }

    pub fn button_bg(&self) -> Color { argb(self.t().button_bg) }
    pub fn button_border(&self) -> Color { argb(self.t().button_border) }
    pub fn preset_favorite(&self) -> Color { argb(self.t().preset_favorite) }
    pub fn preset_unsaved_ink(&self) -> Color { argb(self.t().preset_unsaved_ink) }
    pub fn preset_unsaved_border(&self) -> Color { argb(self.t().preset_unsaved_border) }

    pub fn accent_fill(&self) -> Color {
        if self.is_light() {
            self.accent()
        } else {
            mix(self.accent(), self.panel(), 0.2)
        }
    }

    pub fn on_accent(&self) -> Color {
        let white_contrast = 1.05 / (luminance(self.accent_fill()) + 0.05);
        if white_contrast >= 4.5 {
            Color::WHITE
        } else {
            argb(0xFF16161C)
        }
    }

    pub fn accent_tint(&self) -> Color {
        set_alpha(self.accent(), if self.is_light() { 0.12 } else { 0.14 })
    }

    /// `--signal-route-main`: secondary text mixed with 22% success green.
    pub fn cable_colour(&self) -> Color {
        mix(self.text_secondary(), self.success(), 0.22)
    }

    pub fn ui_font(&self, size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight).family(font_family_for(self.skin.body.family))
    }

    pub fn display_font(&self, size: f32, weight: f32) -> TextStyle {
        let scale = if self.skin.title_scale > 0.0 {
            self.skin.title_scale
        } else {
            1.0
        };
        TextStyle::new(size * scale, weight).family(font_family_for(self.skin.title.family))
    }

    pub fn brand_font(&self, size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight).family(font_family_for(self.skin.title.family))
    }

    pub fn mono_font(&self, size: f32, weight: f32) -> TextStyle {
        TextStyle::new(size, weight).family(Family::Mono)
    }

    pub fn title_font(&self, size: f32) -> TextStyle {
        let scale = if self.skin.title_scale > 0.0 {
            self.skin.title_scale
        } else {
            1.0
        };
        TextStyle::new(size * scale, self.skin.title.weight as f32)
            .family(font_family_for(self.skin.title.family))
    }

    pub fn control_text_style(&self, ct: &ControlText) -> TextStyle {
        TextStyle::new(ct.size, ct.weight as f32)
            .family(font_family_for(ct.family))
            .tracking(ct.tracking * ct.size)
    }
}

/// Applies a `ControlBox` (vertical fill/gradient, border, radius, ring, drop shadow, inset lines) to a Rune `El`.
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
            node = node.fill(top).gradient(top, bot);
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

/// Builds background overlay layers for a `Backdrop` (CSS layers are stored topmost-first, so we paint bottom-to-top).
pub fn backdrop_layers<F>(bd: &Backdrop, radius: f32, get_image: F) -> Vec<El>
where
    F: Fn(&str) -> Option<Pixels>,
{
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
            // Linear gradient (skip pixel-sized repeating/hairline CSS grooves that need per-box px sizing)
            1 => {
                let has_px = layer.stops[..layer.stop_count].iter().any(|s| s.px);
                if layer.stop_count >= 2 && !layer.repeating && !has_px {
                    let mut stops: Vec<(f32, Color)> = Vec::with_capacity(layer.stop_count);
                    for s in &layer.stops[..layer.stop_count] {
                        stops.push((s.at.clamp(0.0, 1.0), argb(s.colour)));
                    }
                    let rad = layer.angle * PI / 180.0;
                    layer_el = layer_el.linear_gradient(rad, &stops);
                    out.push(layer_el);
                }
            }
            // Radial gradient (always full-box positioned via center fraction)
            2 => {
                let has_px = layer.stops[..layer.stop_count].iter().any(|s| s.px);
                if layer.stop_count >= 2 && !has_px {
                    let mut stops: Vec<(f32, Color)> = Vec::with_capacity(layer.stop_count);
                    for s in &layer.stops[..layer.stop_count] {
                        stops.push((s.at.clamp(0.0, 1.0), argb(s.colour)));
                    }
                    let rx = if layer.width > 0.0 && layer.width_unit == 0 {
                        layer.width.max(40.0)
                    } else {
                        360.0
                    };
                    let ry = if layer.height > 0.0 && layer.height_unit == 0 {
                        layer.height.max(40.0)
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
            }
            _ => {}
        }
    }
    out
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

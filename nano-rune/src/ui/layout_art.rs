//! The pictures of a custom layout: backgrounds and filmstrips (`layoutRenderer.ts`,
//! `layoutControlImages.ts`). Everything is placed in the
//! layout's own pixels; the renderer scales the whole canvas afterwards, and `k` here is that
//! scale, used only to load an image at the size it ends up on screen.

use crate::app_state::AppState;
use crate::layouts::{EffectLayout, LayoutBackground, LayoutImageStrip};
use crate::theme::{parse_css_color, set_alpha};
use crate::ui::layout_gradient::css_gradients;
use rune::tok::{Family, TextStyle};
use rune::{Align, Color, El, Pixels, PixelsWrap, SurfaceFit, el};

/// The longest side an image is decoded to, in points (8192 device pixels at the loader's 1.5x).
const MAX_IMAGE_PT: f32 = 5461.0;

const MAX_SVG_PT: f32 = 1640.0;

/// `pt` rounded up to one of a few sizes, so dragging the window wider does not decode an image
/// again at every step.
fn image_size_step(pt: f32) -> f32 {
    let mut step = 64.0_f32;

    while step < pt && step < MAX_IMAGE_PT {
        step *= 1.5;
    }

    step.min(MAX_IMAGE_PT).round()
}

/// A layout's image, decoded for a longest side of `pt` points.
pub fn layout_image(s: &AppState, id: &str, pt: f32) -> Option<Pixels> {
    if id.is_empty() {
        return None;
    }

    let path = s.proto.resolve_layout_image(id)?;
    // A drawing with a texture filter takes seconds to draw very large, or is refused.
    let largest = if path.to_ascii_lowercase().ends_with(".svg") {
        MAX_SVG_PT
    } else {
        MAX_IMAGE_PT
    };
    s.assets.image_abs_sized(&path, image_size_step(pt).min(largest))
}

/// An image shown whole inside `w` x `h` (CSS `contain`, centred).
pub fn contained_image(s: &AppState, id: &str, w: f32, h: f32, k: f32) -> Option<El> {
    let px = layout_image(s, id, w.max(h) * k)?;
    Some(el().size(w, h).pixels_fit(&px, SurfaceFit::Fit))
}

/// Where the whole sheet of a strip lies, relative to the frame being shown at `w` x `h`.
fn strip_sheet_rect(strip: &LayoutImageStrip, frame: usize, w: f32, h: f32) -> [f32; 4] {
    let frames = strip.frames.max(1);
    let cols = strip.columns.clamp(1, frames);
    let rows = frames.div_ceil(cols);
    let i = frame.min(frames - 1);
    [
        -((i % cols) as f32) * w,
        -((i / cols) as f32) * h,
        cols as f32 * w,
        rows as f32 * h,
    ]
}

/// The frame of a strip for a control at `position` (0 to 1).
pub fn strip_frame(strip: &LayoutImageStrip, position: f32) -> usize {
    (position.clamp(0.0, 1.0) * strip.frames.saturating_sub(1) as f32).round() as usize
}

/// One frame of a strip, filling `w` x `h`.
pub fn strip_image(s: &AppState, strip: &LayoutImageStrip, frame: usize, w: f32, h: f32, k: f32) -> Option<El> {
    let rect = strip_sheet_rect(strip, frame, w, h);
    let px = layout_image(s, &strip.image_id, rect[2].max(rect[3]) * k)?;
    Some(el().size(w, h).pixels_wrap(&px, rect, PixelsWrap::Extend))
}

/// A colour a layout may name, beyond the hex and rgb() forms its editor writes.
pub fn css_color(raw: &str) -> Option<Color> {
    let s = raw.trim();

    let named = match s.to_ascii_lowercase().as_str() {
        "transparent" => return Some(Color::TRANSPARENT),
        "black" => "#000000",
        "white" => "#ffffff",
        "red" => "#ff0000",
        "green" => "#008000",
        "blue" => "#0000ff",
        "gray" | "grey" => "#808080",
        "silver" => "#c0c0c0",
        "orange" => "#ffa500",
        "yellow" => "#ffff00",
        _ => s,
    };

    parse_css_color(named)
}

/// `#rgb` and `#rrggbb` take `alpha`; a colour with an alpha of its own keeps it
/// (`colorWithAlpha`).
pub fn overlay_color(raw: &str, alpha: f32) -> Option<Color> {
    let c = css_color(raw)?;
    let s = raw.trim();
    Some(if s.starts_with('#') && matches!(s.len(), 4 | 7) {
        set_alpha(c, alpha)
    } else {
        c
    })
}

/// `style` in a layout's own font when it names one.
pub fn with_font_family(style: TextStyle, family: &str) -> TextStyle {
    match font_family(family) {
        Some(f) => style.family(f),
        None => style,
    }
}

/// The toolkit wants a font name that lives for ever; a layout's is kept once, and only so many.
fn font_family(raw: &str) -> Option<Family> {
    use std::cell::RefCell;
    use std::collections::HashSet;

    thread_local! {
        static NAMES: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
    }

    let name = raw.trim();
    let allowed = |c: char| c.is_alphanumeric() || " ,'\"-_.".contains(c);

    if name.is_empty() || name.len() > 256 || !name.chars().all(allowed) {
        return None;
    }

    if name.eq_ignore_ascii_case("monospace") {
        return Some(Family::SystemMono);
    }

    NAMES.with_borrow_mut(|names| {
        if let Some(known) = names.get(name) {
            return Some(Family::Named(known));
        }

        if names.len() >= 128 {
            return None;
        }

        let kept: &'static str = Box::leak(name.to_string().into_boxed_str());
        names.insert(kept);
        Some(Family::Named(kept))
    })
}

/// Everything a layout has behind its controls, bottom layer first.
pub fn background_layers(s: &AppState, layout: &EffectLayout, k: f32) -> Vec<El> {
    let (w, h) = (layout.width, layout.height);
    layout
        .backgrounds
        .iter()
        .enumerate()
        .filter(|(_, bg)| bg.opacity > 0.0)
        .flat_map(|(i, bg)| {
            background(s, bg, w, h, k)
                .into_iter()
                .enumerate()
                .map(move |(j, e)| (i, j, e))
        })
        .map(|(i, j, e)| e.key(format!("cl-bg/{i}/{j}")))
        .collect()
}

fn background(s: &AppState, bg: &LayoutBackground, w: f32, h: f32, k: f32) -> Vec<El> {
    let full = || el().absolute(0.0, 0.0).size(w, h);

    match bg.bg_type.as_str() {
        "color" => css_color(&bg.value)
            .map(|c| full().fill(set_alpha(c, c.a * bg.opacity)))
            .into_iter()
            .collect(),
        "gradient" => css_gradients(&bg.value, w, h, bg.opacity),
        "image" => background_image(s, bg, w, h, k)
            .map(|e| e.opacity(bg.opacity))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

/// An image background: from the top left, moved by its offset, at the size its mode gives.
fn background_image(s: &AppState, bg: &LayoutBackground, w: f32, h: f32, k: f32) -> Option<El> {
    let at = [bg.offset_x, bg.offset_y];

    if bg.size == "tile" {
        let (px, natural) = s.assets.image_abs_natural(&s.proto.resolve_layout_image(&bg.value)?)?;
        let [iw, ih] = natural?;
        return Some(
            el().absolute(0.0, 0.0)
                .size(w, h)
                .pixels_wrap(&px, [at[0], at[1], iw, ih], PixelsWrap::Repeat),
        );
    }

    let scale = if bg.size == "custom" { bg.scale.max(0.0) } else { 1.0 };
    let px = layout_image(s, &bg.value, w.max(h) * scale * k)?;
    let placed = el().absolute(at[0], at[1]);
    Some(match bg.size.as_str() {
        "contain" => placed
            .size(w, h)
            .pixels_fit(&px, SurfaceFit::Fit)
            .surface_anchor(Align::Start, Align::Start),
        "stretch" => placed.size(w, h).pixels_fit(&px, SurfaceFit::Stretch),
        "custom" => {
            let (iw, ih) = px.size();

            if iw == 0 || ih == 0 {
                return None;
            }

            placed
                .size(w * scale, w * scale * ih as f32 / iw as f32)
                .pixels_fit(&px, SurfaceFit::Stretch)
        }
        _ => cover_image(&px, at, w, h),
    })
}

/// CSS `cover`: sized by the box, but the part past it still shows when an offset brings it in.
fn cover_image(px: &Pixels, at: [f32; 2], w: f32, h: f32) -> El {
    let (iw, ih) = px.size();

    if iw == 0 || ih == 0 {
        return el()
            .absolute(at[0], at[1])
            .size(w, h)
            .pixels_fit(px, SurfaceFit::Fill)
            .surface_anchor(Align::Start, Align::Start);
    }

    let fit = (w / iw as f32).max(h / ih as f32);
    el().absolute(at[0], at[1])
        .size(iw as f32 * fit, ih as f32 * fit)
        .pixels_fit(px, SurfaceFit::Stretch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn a_strip_shows_one_frame_of_its_sheet_in_points() {
        let strip = LayoutImageStrip {
            image_id: "s".into(),
            frames: 10,
            columns: 4,
            aspect: None,
        };
        // Frame 6 is the third in the second of three rows.
        assert_eq!(strip_sheet_rect(&strip, 6, 40.0, 50.0), [-80.0, -50.0, 160.0, 150.0]);
        assert_eq!(strip_sheet_rect(&strip, 99, 40.0, 50.0)[1], -100.0);
        assert_eq!((strip_frame(&strip, 0.0), strip_frame(&strip, 0.5)), (0, 5));
        assert_eq!(strip_frame(&strip, 1.0), 9);
        let tall = LayoutImageStrip { columns: 1, ..strip };
        assert_eq!(strip_sheet_rect(&tall, 3, 20.0, 20.0), [0.0, -60.0, 20.0, 200.0]);
    }

    #[test]
    fn overlay_alpha_applies_only_to_plain_hex_colours() {
        assert!(near(overlay_color("#ff0000", 0.25).unwrap().a, 0.25));
        assert!(near(overlay_color("rgba(255, 0, 0, 0.8)", 0.25).unwrap().a, 0.8));
        assert!(overlay_color("nonsense", 1.0).is_none());
    }

    #[test]
    fn image_sizes_step_up_and_stop_at_the_largest() {
        assert_eq!(image_size_step(10.0), 64.0);
        assert_eq!(image_size_step(65.0), 96.0);
        assert_eq!(image_size_step(1.0e6), MAX_IMAGE_PT);
    }
}

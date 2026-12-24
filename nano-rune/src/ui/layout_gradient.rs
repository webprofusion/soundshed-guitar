//! CSS `linear-gradient()` and `radial-gradient()` values, as custom layouts store them, drawn by
//! the toolkit.

use crate::theme::{argb, color_to_argb, set_alpha};
use crate::ui::layout_art::css_color;
use rune::{Color, El, el};
use std::f32::consts::{PI, SQRT_2, TAU};

/// Every gradient of a CSS `background` list over a box of `w` x `h`, the bottom one first.
pub fn css_gradients(value: &str, w: f32, h: f32, opacity: f32) -> Vec<El> {
    let list = parse_css_gradients(value);
    list.iter().rev().map(|g| g.paint(w, h, opacity)).collect()
}

/// One layer of a CSS gradient. A position is a share of the gradient's line, or pixels along it.
#[derive(Clone, Debug, PartialEq)]
struct CssGradient {
    shape: CssShape,
    stops: Vec<(Option<Len>, Color)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Len {
    Share(f32),
    Px(f32),
}

impl Len {
    fn of(self, full: f32) -> f32 {
        match self {
            Len::Share(v) => v * full,
            Len::Px(v) => v,
        }
    }

    fn parse(raw: &str) -> Option<Len> {
        let s = raw.trim();

        if let Some(v) = s.strip_suffix('%') {
            return v.trim().parse::<f32>().ok().map(|v| Len::Share(v / 100.0));
        }

        match s {
            "left" | "top" => Some(Len::Share(0.0)),
            "center" => Some(Len::Share(0.5)),
            "right" | "bottom" => Some(Len::Share(1.0)),
            "0" => Some(Len::Px(0.0)),
            _ => s.strip_suffix("px")?.trim().parse::<f32>().ok().map(Len::Px),
        }

        .filter(|l| l.of(1.0).is_finite())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CssShape {
    /// Radians clockwise from "to top".
    Linear(f32),
    /// "to <side> <side>": the angle depends on the box, so that the 50% line meets the corners.
    Corner(f32, f32),
    Radial {
        circle: bool,
        /// Reaches the nearest side or corner rather than the farthest.
        closest: bool,
        to_side: bool,
        radius: Option<(Len, Len)>,
        at: (Len, Len),
    },
}

/// Splits at `sep`, but not inside brackets.
fn split_outside_brackets(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut from) = (0i32, 0usize);

    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c == sep && depth == 0 => {
                out.push(s[from..i].trim());
                from = i + c.len_utf8();
            }
            _ => {}
        }
    }

    out.push(s[from..].trim());
    out.retain(|p| !p.is_empty());
    out
}

fn parse_angle(raw: &str) -> Option<CssShape> {
    let s = raw.trim();

    if let Some(sides) = s.strip_prefix("to ") {
        let (mut x, mut y) = (0.0_f32, 0.0_f32);

        for side in sides.split_whitespace() {
            match side {
                "left" => x = -1.0,
                "right" => x = 1.0,
                "top" => y = -1.0,
                "bottom" => y = 1.0,
                _ => return None,
            }
        }

        return match (x != 0.0, y != 0.0) {
            (true, true) => Some(CssShape::Corner(x, y)),
            (false, false) => None,
            _ => Some(CssShape::Linear(x.atan2(-y))),
        };
    }

    let number = |unit: &str| s.strip_suffix(unit).and_then(|v| v.trim().parse::<f32>().ok());
    number("deg")
        .map(|d| d.to_radians())
        .or_else(|| number("rad"))
        .or_else(|| number("turn").map(|t| t * TAU))
        .filter(|a| a.is_finite())
        .map(CssShape::Linear)
}

fn parse_radial(raw: &str) -> Option<CssShape> {
    let (size, at) = match raw.strip_prefix("at ") {
        Some(at) => ("", at),
        None => raw.split_once(" at ").unwrap_or((raw, "center")),
    };

    let mut circle = false;
    let (mut closest, mut to_side) = (false, false);
    let mut radii: Vec<Len> = Vec::new();

    for word in size.split_whitespace() {
        match word {
            "circle" => circle = true,
            "ellipse" => circle = false,
            "farthest-corner" => {}
            "closest-corner" => closest = true,
            "farthest-side" => to_side = true,
            "closest-side" => (closest, to_side) = (true, true),
            _ => radii.push(Len::parse(word)?),
        }
    }

    let at: Vec<&str> = at.split_whitespace().collect();
    let centre = Len::Share(0.5);

    let at = match at.as_slice() {
        [one @ ("top" | "bottom")] => (centre, Len::parse(one)?),
        [one] => (Len::parse(one)?, centre),
        [y @ ("top" | "bottom"), x] | [x, y] => (Len::parse(x)?, Len::parse(y)?),
        _ => return None,
    };

    Some(CssShape::Radial {
        // A single length is a circle's radius.
        circle: circle || radii.len() == 1,
        closest,
        to_side,
        radius: radii.first().map(|r| (*r, *radii.get(1).unwrap_or(r))),
        at,
    })
}

/// The gradients of a CSS `background` value, the topmost first; empty when any part of it cannot
/// be read, as a browser drops the whole value.
fn parse_css_gradients(value: &str) -> Vec<CssGradient> {
    split_outside_brackets(value, ',')
        .into_iter()
        .map(parse_css_gradient)
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn parse_css_gradient(layer: &str) -> Option<CssGradient> {
    let inner = layer.strip_suffix(')')?;

    let (radial, inner) = match inner.strip_prefix("linear-gradient(") {
        Some(inner) => (false, inner),
        None => (true, inner.strip_prefix("radial-gradient(")?),
    };

    let mut parts = split_outside_brackets(inner, ',').into_iter().peekable();
    let default = if radial {
        parse_radial("ellipse")?
    } else {
        CssShape::Linear(PI)
    };
    let first = *parts.peek()?;

    let shape = match if radial {
        parse_radial(first)
    } else {
        parse_angle(first)
    } {
        Some(shape) => {
            parts.next();
            shape
        }
        None => default,
    };

    let mut stops = Vec::new();

    for part in parts {
        let words = split_outside_brackets(part, ' ');
        let color = css_color(words.first()?)?;

        if words.len() == 1 {
            stops.push((None, color));
        }

        for at in &words[1..] {
            stops.push((Some(Len::parse(at)?), color));
        }
    }

    (stops.len() >= 2).then_some(CssGradient { shape, stops })
}

/// CSS stops on a line `length` long: the gaps are shared out evenly, and no stop goes back before
/// an earlier one.
fn place_stops(stops: &[(Option<Len>, Color)], length: f32, opacity: f32) -> Vec<(f32, Color)> {
    let n = stops.len();
    let mut at: Vec<Option<f32>> = stops
        .iter()
        .map(|(p, _)| p.map(|p| p.of(length) / length.max(0.001)))
        .collect();
    at[0].get_or_insert(0.0);
    at[n - 1].get_or_insert(1.0);
    let mut from = 0;
    let mut placed = vec![0.0_f32; n];
    placed[0] = at[0].unwrap_or(0.0);

    for (i, p) in at.iter().enumerate().skip(1) {
        let Some(p) = *p else { continue };
        let p = p.max(placed[from]);

        for j in from + 1..=i {
            placed[j] = placed[from] + (p - placed[from]) * (j - from) as f32 / (i - from) as f32;
        }

        from = i;
    }

    // Clear in CSS is clear black; blending towards it darkens nothing there, so take the colour of
    // the neighbour instead.
    let color = |i: usize| {
        let c = stops[i].1;

        if c.a > 0.0 {
            return set_alpha(c, c.a * opacity);
        }

        let near = [i.checked_sub(1), Some(i + 1)]
            .into_iter()
            .flatten()
            .filter_map(|j| stops.get(j))
            .find(|(_, c)| c.a > 0.0);
        set_alpha(near.map_or(c, |(_, c)| *c), 0.0)
    };
    (0..n).map(|i| (placed[i], color(i))).collect()
}

impl CssGradient {
    /// The gradient over a box of `w` x `h`.
    fn paint(&self, w: f32, h: f32, opacity: f32) -> El {
        let placed = el().absolute(0.0, 0.0).size(w, h);

        let angle = match self.shape {
            CssShape::Linear(a) => a,
            CssShape::Corner(x, y) => (x * h).atan2(-y * w),
            CssShape::Radial {
                circle,
                closest,
                to_side,
                radius,
                at,
            } => {
                let centre = [at.0.of(w), at.1.of(h)];
                let radii = radial_radii(centre, w, h, circle, closest, to_side, radius);
                let stops = srgb_stops(&place_stops(&self.stops, radii[0], opacity));
                return placed.radial_gradient([centre[0] / w, centre[1] / h], radii, stops);
            }
        };

        let length = (w * angle.sin()).abs() + (h * angle.cos()).abs();
        placed.linear_gradient(angle, srgb_stops(&place_stops(&self.stops, length, opacity)))
    }
}

/// The colour at `t` between `stops`, mixed as CSS mixes: in sRGB, weighted by opacity.
fn css_color_at(stops: &[(f32, Color)], t: f32) -> Color {
    let next = stops.partition_point(|(at, _)| *at <= t);

    if next == 0 || next == stops.len() {
        return stops[next.saturating_sub(1)].1;
    }

    let ((t0, c0), (t1, c1)) = (stops[next - 1], stops[next]);
    let mix = (t - t0) / (t1 - t0).max(1e-6);
    let (a, b) = (color_to_argb(c0).to_be_bytes(), color_to_argb(c1).to_be_bytes());
    let alpha = c0.a + (c1.a - c0.a) * mix;

    if alpha <= 0.0 {
        return set_alpha(c0, 0.0);
    }

    let part = |i: usize| {
        let sum = a[i] as f32 * c0.a * (1.0 - mix) + b[i] as f32 * c1.a * mix;
        (sum / alpha).round().clamp(0.0, 255.0) as u8
    };
    set_alpha(argb(u32::from_be_bytes([255, part(1), part(2), part(3)])), alpha)
}

/// `stops` cut to 0 to 1, with more between them: the toolkit mixes colours as light, which is
/// paler half way than CSS's mix, so the steps are kept short.
fn srgb_stops(stops: &[(f32, Color)]) -> Vec<(f32, Color)> {
    const MOST: usize = 16;
    let mut at: Vec<f32> = stops.iter().map(|(t, _)| *t).filter(|t| *t > 0.0 && *t < 1.0).collect();
    at.truncate(MOST - 2);
    at.insert(0, 0.0);
    at.push(1.0);

    while at.len() < MOST {
        let gap = |i: &usize| at[i + 1] - at[*i];
        let Some(widest) = (0..at.len() - 1).max_by(|a, b| gap(a).total_cmp(&gap(b))) else {
            break;
        };
        at.insert(widest + 1, (at[widest] + at[widest + 1]) * 0.5);
    }

    let mut out: Vec<(f32, Color)> = Vec::with_capacity(MOST);

    for t in at {
        // Two stops at one place are a hard edge: the first belongs to the colour before it.
        let edge = out.last().is_some_and(|(before, _)| *before == t);
        let color = if edge || t == 0.0 {
            css_color_at(stops, t)
        } else {
            css_color_at(stops, t - 1e-5)
        };
        out.push((t, color));
    }

    out
}

fn radial_radii(
    [cx, cy]: [f32; 2],
    w: f32,
    h: f32,
    circle: bool,
    closest: bool,
    to_side: bool,
    radius: Option<(Len, Len)>,
) -> [f32; 2] {
    let pick = |a: f32, b: f32| if closest { a.min(b) } else { a.max(b) };

    if let Some((rx, ry)) = radius {
        let r = [rx.of(w).max(0.01), ry.of(h).max(0.01)];
        return if circle { [r[0], r[0]] } else { r };
    }

    let side = [pick(cx.abs(), (w - cx).abs()), pick(cy.abs(), (h - cy).abs())];

    let out = match (circle, to_side) {
        (true, true) => [pick(side[0], side[1]); 2],
        (true, false) => [side[0].hypot(side[1]); 2],
        (false, true) => side,
        // An ellipse through the corner keeps the shape of the one that reaches the sides.
        (false, false) => [side[0] * SQRT_2, side[1] * SQRT_2],
    };

    out.map(|r| r.max(0.01))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn gradients_read_angles_sides_and_layers() {
        let g = parse_css_gradients("linear-gradient(135deg, #1a1a2e 0%, rgba(0, 0, 0, 0.5) 40%, #fff)");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].stops.len(), 3);
        assert!(matches!(g[0].shape, CssShape::Linear(a) if near(a, 0.75 * PI)));
        let none = parse_css_gradients("linear-gradient(#000, #fff)");
        assert!(matches!(none[0].shape, CssShape::Linear(a) if near(a, PI)));
        let side = parse_css_gradients("linear-gradient(to right, black, transparent)");
        assert!(matches!(side[0].shape, CssShape::Linear(a) if near(a, PI * 0.5)));
        let two = parse_css_gradients(
            "radial-gradient(circle at 30% 20%, rgba(255,255,255,0.2), transparent 60%), linear-gradient(180deg, #111, #222)",
        );
        assert_eq!(two.len(), 2);
        assert!(matches!(
            two[0].shape,
            CssShape::Radial { circle: true, at: (Len::Share(x), _), .. } if near(x, 0.3)
        ));
        // One bad part drops the value, as in a browser.
        assert!(parse_css_gradients("linear-gradient(#000, #fff), url(x)").is_empty());
        assert!(parse_css_gradients("#123456").is_empty());
    }

    #[test]
    fn stops_without_a_place_are_shared_out() {
        let c = Color::WHITE;
        let at = |stops: &[(Option<Len>, Color)]| -> Vec<f32> {
            place_stops(stops, 200.0, 1.0).into_iter().map(|(p, _)| p).collect()
        };
        assert_eq!(at(&[(None, c), (None, c), (None, c)]), [0.0, 0.5, 1.0]);
        assert_eq!(
            at(&[
                (Some(Len::Share(0.2)), c),
                (None, c),
                (Some(Len::Px(160.0)), c),
                (None, c)
            ]),
            [0.2, 0.5, 0.8, 1.0]
        );
        // A stop never goes back before the one ahead of it.
        assert_eq!(
            at(&[(Some(Len::Share(0.6)), c), (Some(Len::Share(0.2)), c)]),
            [0.6, 0.6]
        );
    }

    #[test]
    fn a_default_radial_gradient_reaches_the_farthest_corner() {
        let r = radial_radii([50.0, 20.0], 100.0, 40.0, false, false, false, None);
        assert!(near(r[0], 50.0 * SQRT_2) && near(r[1], 20.0 * SQRT_2));
        let c = radial_radii([0.0, 0.0], 30.0, 40.0, true, false, false, None);
        assert!(near(c[0], 50.0));
    }

    #[test]
    fn colours_between_stops_are_mixed_as_css_mixes_them() {
        let stops = [(0.0, argb(0xff000000)), (1.0, argb(0xffffffff))];
        assert_eq!(color_to_argb(css_color_at(&stops, 0.5)), 0xff808080);
        let out = srgb_stops(&stops);
        assert_eq!((out.len(), out[0].0, out[15].0), (16, 0.0, 1.0));
        // Stops past the ends are cut off where the box ends, not squeezed in.
        let wide = [(-1.0, argb(0xff000000)), (1.0, argb(0xffffffff))];
        assert_eq!(color_to_argb(srgb_stops(&wide)[0].1), 0xff808080);
        let hard = [
            (0.0, argb(0xffff0000)),
            (0.5, argb(0xffff0000)),
            (0.5, argb(0xff0000ff)),
            (1.0, argb(0xff0000ff)),
        ];
        let out = srgb_stops(&hard);
        let edge: Vec<u32> = out
            .iter()
            .filter(|(t, _)| *t == 0.5)
            .map(|(_, c)| color_to_argb(*c))
            .collect();
        assert_eq!(edge, [0xffff0000, 0xff0000ff]);
    }
}

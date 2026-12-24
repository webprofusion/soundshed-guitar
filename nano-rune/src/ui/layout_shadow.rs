//! The shadow a layout's one light throws from each knob and switch (`layoutShadows.ts`).

use crate::layouts::LayoutControlShadow;
use crate::theme::set_alpha;
use rune::{Color, El, Shape, ShapeGradient as Gradient, canvas_with};
use std::f32::consts::TAU;

/// The convex hull of `points`, duplicates dropped, turning the same way all round.
fn convex_hull(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup_by(|a, b| (a[0] - b[0]).abs() < 0.001 && (a[1] - b[1]).abs() < 0.001);

    if sorted.len() < 3 {
        return sorted;
    }

    let half = |list: &mut dyn Iterator<Item = &[f32; 2]>| {
        let mut hull: Vec<[f32; 2]> = Vec::new();

        for p in list {
            while let [.., o, a] = hull.as_slice() {
                if (a[0] - o[0]) * (p[1] - o[1]) - (a[1] - o[1]) * (p[0] - o[0]) > 0.0 {
                    break;
                }

                hull.pop();
            }

            hull.push(*p);
        }

        hull.pop();
        hull
    };
    let mut out = half(&mut sorted.iter());
    out.extend(half(&mut sorted.iter().rev()));
    out
}

/// `hull` grown outwards by `r` with round corners.
fn grow_hull(hull: &[[f32; 2]], r: f32) -> Vec<[f32; 2]> {
    let n = hull.len();
    let arc = |out: &mut Vec<[f32; 2]>, c: [f32; 2], from: f32, sweep: f32| {
        let steps = ((sweep / 0.2).ceil() as usize).max(1);

        for i in 0..=steps {
            let a = from + sweep * i as f32 / steps as f32;
            out.push([c[0] + a.cos() * r, c[1] + a.sin() * r]);
        }
    };
    let mut out = Vec::new();

    if n == 1 {
        arc(&mut out, hull[0], 0.0, TAU);
        return out;
    }

    // The direction out of the edge from corner `i` to the next.
    let out_of = |i: usize| {
        let (a, b) = (hull[i % n], hull[(i + 1) % n]);
        (-(b[0] - a[0])).atan2(b[1] - a[1])
    };

    for (i, corner) in hull.iter().enumerate() {
        let before = out_of(i + n - 1);
        arc(&mut out, *corner, before, (out_of(i) - before).rem_euclid(TAU));
    }

    out
}

/// The outline a control's shadow is grown from, the radius to grow it by, and its blur.
struct ShadowShape {
    hull: Vec<[f32; 2]>,
    radius: f32,
    /// Half the shadow's width across the way it falls.
    half: f32,
    blur: f32,
}

fn shadow_shape(light: &LayoutControlShadow, w: f32, h: f32, radius: f32) -> ShadowShape {
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    let length = w.min(h) / light.elevation.to_radians().tan();
    // The light comes from `angle` (0 at the top, clockwise); the shadow falls the other way.
    let away = (light.angle + 180.0).to_radians();
    let (dx, dy) = (away.sin() * length, -away.cos() * length);
    let corners = [[r, r], [w - r, r], [w - r, h - r], [r, h - r]];
    let mut points = corners.to_vec();
    points.extend(corners.map(|[x, y]| [x + dx, y + dy]));
    ShadowShape {
        hull: convex_hull(&points),
        radius: r,
        half: r + (w * 0.5 - r) * away.cos().abs() + (h * 0.5 - r) * away.sin().abs(),
        blur: light.softness * (1.5 + length * 0.35),
    }
}

/// How much of a normal distribution lies below `d`.
fn normal_below(d: f32) -> f32 {
    1.0 / (1.0 + (-1.702 * d).exp())
}

/// How dark a strip `half` wide each side is once blurred, `out` from its edge (less than nothing
/// inside it). A strip narrower than its blur is never fully dark, even along its middle.
fn strip_coverage(out: f32, half: f32, blur: f32) -> f32 {
    normal_below((out + 2.0 * half) / blur) - normal_below(out / blur)
}

/// The shadow a control of `w` x `h` with corners of `radius` casts under `light`, to go behind it
/// in a box of its size. The toolkit cannot blur a shape, so the soft edge is built from outlines
/// of falling size laid over each other.
pub fn control_shadow(light: &LayoutControlShadow, w: f32, h: f32, radius: f32) -> El {
    let ShadowShape {
        hull,
        radius,
        half,
        blur,
    } = shadow_shape(light, w, h, radius);
    let pad = radius + blur * 3.0 + 1.0;
    let bound = |axis: usize, sign: f32| hull.iter().map(|p| p[axis] * sign).fold(f32::MIN, f32::max) * sign;
    let (min_x, min_y) = (bound(0, -1.0) - pad, bound(1, -1.0) - pad);
    let (box_w, box_h) = (bound(0, 1.0) + pad - min_x, bound(1, 1.0) + pad - min_y);
    let hull: Vec<[f32; 2]> = hull.iter().map(|p| [p[0] - min_x, p[1] - min_y]).collect();
    let (angle, opacity) = ((light.angle + 180.0).to_radians(), light.opacity);
    canvas_with(move |_, _| {
        let dir = [angle.sin(), -angle.cos()];
        let reach = ((box_w * dir[0]).abs() + (box_h * dir[1]).abs()) * 0.5;
        let from = [box_w * 0.5 - dir[0] * reach, box_h * 0.5 - dir[1] * reach];
        let to = [box_w * 0.5 + dir[0] * reach, box_h * 0.5 + dir[1] * reach];
        // A wide blur takes more outlines for its steps not to show.
        let steps = ((blur * 2.0) as usize).clamp(12, 32);
        // Outermost first: how dark the shadow is from each outline inwards.
        let layers: Vec<(f32, f32)> = if blur < 0.25 {
            vec![(0.0, 1.0)]
        } else {
            // From where the blur has faded out, in to the shadow's core.
            let (far, near) = (2.4 * blur, -radius.min(2.4 * blur));
            (0..steps)
                .map(|i| far + (near - far) * i as f32 / (steps - 1) as f32)
                .map(|out| (out, strip_coverage(out, half, blur)))
                .collect()
        };
        let mut shape = Shape::new().view_box(box_w, box_h);
        let mut under = 0.0_f32;

        for (grow, dark) in layers {
            // What this outline adds so that it and the ones under it come to `dark`, at each depth
            // of the fade towards the far end.
            let added = |fade: f32| {
                let (t, u) = (dark.max(under) * opacity * fade, under * opacity * fade);
                set_alpha(Color::BLACK, (t - u) / (1.0 - u).max(0.001))
            };
            let paint = Gradient::linear(
                from,
                to,
                [
                    (0.0, added(1.0)),
                    (0.3, added(1.0)),
                    (0.65, added(0.65)),
                    (1.0, added(0.3)),
                ],
            );
            shape = shape.fill_gradient(grow_hull(&hull, (radius + grow).max(0.0)), paint);
            under = under.max(dark);
        }

        shape
    })
    .absolute(min_x, min_y)
    .size(box_w, box_h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn a_shadow_falls_away_from_the_light() {
        let light = LayoutControlShadow {
            angle: 270.0,
            ..Default::default()
        };
        // Lit from the left at 45 degrees, a 40 px knob's shadow reaches 40 px to the right.
        let sh = shadow_shape(&light, 40.0, 40.0, 20.0);
        let edge = grow_hull(&sh.hull, sh.radius);
        let max_x = edge.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        let min_x = edge.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        let max_y = edge.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(near(max_x, 80.0), "{max_x}");
        assert!(near(min_x, 0.0), "{min_x}");
        assert!(near(max_y, 40.0), "{max_y}");
    }

    #[test]
    fn a_grown_square_stays_the_same_distance_out_all_round() {
        let hull = convex_hull(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [5.0, 5.0]]);
        assert_eq!(hull.len(), 4);

        for p in grow_hull(&hull, 3.0) {
            let (dx, dy) = (p[0] - p[0].clamp(0.0, 10.0), p[1] - p[1].clamp(0.0, 10.0));
            assert!(near(dx.hypot(dy), 3.0), "{p:?}");
        }
    }

    #[test]
    fn a_shadow_blurred_wider_than_itself_is_faint() {
        // The middle of a wide strip is solid, its edge half dark, and far outside clear.
        assert!(strip_coverage(-30.0, 30.0, 5.0) > 0.99);
        assert!(near(strip_coverage(0.0, 30.0, 5.0), 0.5));
        assert!(strip_coverage(20.0, 30.0, 5.0) < 0.01);
        assert!(strip_coverage(-10.0, 10.0, 28.0) < 0.35);
    }
}

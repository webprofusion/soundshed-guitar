//! A skinned key, or a module cap of the signal chain: a face standing on its wall.

use super::*;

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

#[cfg(test)]
mod tests {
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
}

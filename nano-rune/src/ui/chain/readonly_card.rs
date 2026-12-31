use super::*;

/// About how wide `line` is drawn, in ems.
fn ems(line: &str) -> f32 {
    line.chars()
        .map(|c| match c {
            'I' | 'i' | 'j' | 'l' | '.' | ',' | ':' | '\'' | '|' | '!' => 0.29,
            ' ' | 'f' | 't' | 'r' | '(' | ')' | '-' | '/' => 0.4,
            'M' | 'W' | 'm' | 'w' | '@' => 0.93,
            c if c.is_uppercase() => 0.7,
            '\u{2E80}'.. => 1.0,
            _ => 0.62,
        })
        .sum()
}

/// Inside a card's edge, its 1 px border included: at the sides, the top and the foot (`.signal-node`).
pub(super) const CARD_PAD: [f32; 3] = [13.0, 9.0, 11.0];
/// The round well behind a card's icon.
const ICON_WELL: f32 = 30.0;
/// The room a card's artwork takes under its top padding.
pub(super) const THUMB_ROOM: f32 = 24.0;
/// Between the picture and the name.
pub(super) const PICTURE_GAP: f32 = 4.0;
/// Between the name, the type and the badge.
pub(super) const LINE_GAP: f32 = 2.0;
/// The longest a name is drawn before it is cut short.
const NAME_MAX: f32 = 160.0;

/// A card's height: what it shows, as the web UI's sizes itself. `hold` is the theme's `text_hold`.
pub(super) fn card_height_for(has_thumb: bool, has_detail: bool, has_badge: bool, hold: f32) -> f32 {
    let line = 11.5 * hold;
    let picture = if has_thumb { THUMB_ROOM } else { ICON_WELL };
    let mut h = CARD_PAD[1] + picture + PICTURE_GAP + line + CARD_PAD[2];

    if has_detail {
        h += LINE_GAP + line;
    }

    if has_badge {
        h += LINE_GAP + 10.0 * hold + 6.0;
    }

    h.max(PLAIN_CARD_H)
}

/// The most of a card `card_w` wide its lines take. A width is an estimate, so a name short enough to be
/// shown whole has a little of the padding to spare; one that is cut short keeps clear of it.
pub(super) fn card_text_width(card_w: f32, hold: f32) -> f32 {
    (NAME_MAX * hold).min(card_w - 20.0)
}

/// A card's width: its longer line and 12 px each side, as the web UI's sizes itself. `hold` is the
/// theme's `text_hold`.
pub(super) fn card_width_for(name: &str, name_style: &ControlText, detail: &str, hold: f32) -> f32 {
    let name_w = ems(name) * name_style.size + name.chars().count() as f32 * name_style.tracking * name_style.size;
    let wanted = name_w.max(ems(detail) * 8.5).min(NAME_MAX) * hold + 2.0 * CARD_PAD[0];
    wanted.max(PLAIN_CARD_H)
}

/// Options for rendering a read-only signal chain diagram (e.g. inside Preset Details).
pub struct ReadOnlyChainOpts<'a> {
    pub show_missing_badges: bool,
    pub preset_id: &'a str,
    pub resource_names: Option<&'a std::collections::HashMap<String, String>>,
    pub blend_names: Option<&'a std::collections::HashMap<String, String>>,
}

/// Non-interactive skinned signal chain node card for read-only mini chain previews.
pub(crate) fn build_readonly_node_card(
    s: &AppState,
    theme: &Theme,
    graph: &SignalGraph,
    node_id: &str,
    opts: &ReadOnlyChainOpts<'_>,
    pref_rules: &[crate::layouts::LayoutPreferenceRule],
) -> Piece {
    let node = graph.find_node(node_id);
    let is_input = node_id == INPUT_NODE_ID || node.is_some_and(|n| n.node_type == "input");
    let is_output = node_id == OUTPUT_NODE_ID || node.is_some_and(|n| n.node_type == "output");
    let is_boundary = is_input || is_output;

    let enabled = node.map(|n| n.enabled).unwrap_or(true);
    let effect_info = node.and_then(|n| s.client.find_effect_type(&n.node_type));
    let category = effect_info.map(|e| e.category.as_str()).unwrap_or("utility");

    let node_class = if is_input {
        "delay"
    } else if is_output {
        "utility"
    } else {
        s.assets.presentation.node_class(category)
    };

    let mut accent = if is_input {
        theme.success()
    } else {
        node_class_accent(node_class)
    };

    if !enabled {
        accent = saturate(accent, 0.25);
    }

    // Resolve resource / blend names, falling back to archive metadata for uninstalled community presets.
    let mut resolved_res = String::new();
    let mut missing = false;

    if let Some(n) = node
        && !is_boundary
    {
        if let Some(r) = n.resources.first() {
            let rtype = if !r.resource_type.is_empty() {
                r.resource_type.as_str()
            } else {
                effect_info.map(|e| e.resource_type.as_str()).unwrap_or("")
            };

            if !r.resource_id.is_empty() {
                if let Some(lr) = s.client.find_library_resource(rtype, &r.resource_id) {
                    resolved_res = lr.name.clone();

                    if opts.show_missing_badges && lr.file_missing {
                        missing = true;
                    }
                } else if let Some(nm) = opts.resource_names.and_then(|m| m.get(&r.resource_id)) {
                    resolved_res = nm.clone();
                } else if !r.file_path.is_empty() {
                    resolved_res = std::path::Path::new(&r.file_path)
                        .file_stem()
                        .and_then(|st| st.to_str())
                        .unwrap_or(&r.resource_id)
                        .to_string();
                } else if opts.show_missing_badges && effect_info.is_some_and(|e| e.requires_resource) {
                    missing = true;
                }
            }
        }

        if resolved_res.is_empty()
            && let Some(bid) = n.config.get("blendId").filter(|id| !id.is_empty())
        {
            if let Some(b) = s.client.ext.blends.iter().find(|b| b.id == *bid && !b.name.is_empty()) {
                resolved_res = b.name.clone();
            } else if let Some(nm) = opts.blend_names.and_then(|m| m.get(bid)) {
                resolved_res = nm.clone();
            }
        }
    }

    let raw_name = if is_input {
        tr("common.input").to_string()
    } else if is_output {
        tr("common.output").to_string()
    } else if let Some(n) = node {
        if !n.title.trim().is_empty() {
            n.title.trim().to_string()
        } else if !resolved_res.is_empty() {
            resolved_res.clone()
        } else {
            s.client.node_display_name(n)
        }
    } else {
        node_id.to_string()
    };
    let title = raw_name.to_uppercase();

    let subtitle = if is_boundary {
        String::new()
    } else if let Some(n) = node {
        let mut detail = if !n.title.trim().is_empty() && !resolved_res.is_empty() {
            resolved_res.clone()
        } else if let Some(ei) = effect_info {
            ei.name.clone()
        } else {
            s.client.node_subtitle(n)
        };

        if detail.eq_ignore_ascii_case(&raw_name) {
            detail.clear();
        }

        detail
    } else {
        String::new()
    };

    let arch_badge = node.map(|n| s.client.node_arch_badge(n)).unwrap_or_default();

    let icon_name = if is_input {
        "guitar".to_string()
    } else if is_output {
        "ui-out-speaker".to_string()
    } else if let Some(n) = node {
        s.assets.presentation.icon_for(&n.node_type, category)
    } else {
        "gear".to_string()
    };

    let equip_img = if !is_boundary {
        node.and_then(|n| {
            let resolved_thumb = resolve_layout_for_node(&s.client, pref_rules, n, opts.preset_id)
                .filter(|e| !e.layout.thumbnail_data_url.is_empty())
                .and_then(|e| {
                    s.assets
                        .image_data_url(&e.layout_id, &e.layout.thumbnail_data_url, 128.0)
                });
            resolved_thumb.or_else(|| module_picture(s, n)).or_else(|| {
                s.assets
                    .presentation
                    .equipment_image(&n.node_type, category)
                    .and_then(|rel| s.assets.image_sized(&rel, 128.0, 1.5))
            })
        })
    } else {
        None
    };

    let node_skin = &theme.skin.nodes.plain;
    let node_bd = &theme.skin.backdrops.node_plain;

    let card_w = card_width_for(&title, &node_skin.name, &subtitle, theme.text_hold);
    let text_w = card_text_width(card_w, theme.text_hold);
    let has_thumb = equip_img.is_some();
    let card_h = card_height_for(has_thumb, !subtitle.is_empty(), !arch_badge.is_empty(), theme.text_hold);

    let mut card_box = node_skin.face.box_;

    if missing {
        card_box.border = 1.5;
        card_box.border_colour = theme.t().error;
    } else if !node_skin.fixed_border {
        card_box.border = 1.0;
        card_box.border_colour = color_to_argb(set_alpha(accent, 0.72));
    }

    let mut tip = raw_name;

    if !subtitle.is_empty() {
        tip.push_str(" · ");
        tip.push_str(&subtitle);
    }

    if !arch_badge.is_empty() {
        tip.push_str(" · ");
        tip.push_str(&arch_badge);
    }

    let mut card = col()
        .key(format!("ro-node/{node_id}"))
        .w(card_w)
        .h(card_h)
        .items_center()
        .pt(CARD_PAD[1] + if has_thumb { THUMB_ROOM } else { 0.0 })
        .pb(CARD_PAD[2])
        .gap(PICTURE_GAP)
        .layer_opacity(if enabled { 1.0 } else { 0.5 })
        .help(tip);

    let card_r = if card_box.radius > 0.0 {
        card_box.radius
    } else {
        theme.corner(10.0)
    };
    let mut face = node_skin.face;
    face.box_ = card_box;
    card = apply_key_face(card, &face, node_bd, card_r, |rel| s.assets.image(rel));

    if !enabled {
        card = card.border_dash(4.0, 3.0);
    }

    if enabled && !node_skin.face.drawn {
        card = card.child(
            el().absolute(0.0, card_h - 22.0)
                .w(card_w)
                .h(22.0)
                .radius(card_r)
                .gradient(Color::TRANSPARENT, set_alpha(accent, 0.07)),
        );
    }

    if let Some(px) = equip_img {
        let tw = 48.0;
        let th = 32.0;
        card = card.child(
            el().size(tw, th)
                .absolute((card_w - tw) * 0.5, -THUMB_OVERHANG)
                .radius(theme.corner(5.0))
                .shadow(3.0, 8.0, argb(0x77000000))
                .pixels_fit(&px, SurfaceFit::Fit),
        );
    } else {
        card = card.child(icon_well(&node_skin.icon, accent).child(icon_el(&s.assets, &icon_name, 16.0, accent)));
    }

    let name_col = argb(node_skin.name.colour);
    let detail_col = argb(node_skin.detail);
    let mut info = col().items_center().gap(LINE_GAP).child(
        text(&title)
            .font(theme.control_text_style(&node_skin.name))
            .color(name_col)
            .truncate()
            .max_w(text_w),
    );

    if !subtitle.is_empty() {
        info = info.child(
            text(subtitle)
                .font(theme.ui_font(10.0, 500.0))
                .color(detail_col)
                .truncate()
                .max_w(text_w),
        );
    }

    if !arch_badge.is_empty() {
        let badge_col = if arch_badge == "A2" { theme.success() } else { accent };
        info = info.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .fill(set_alpha(badge_col, 0.22))
                .border(1.0, set_alpha(badge_col, 0.45))
                .child(text(arch_badge).font(theme.ui_font(7.5, 700.0)).color(badge_col)),
        );
    }

    card = card.child(info);

    if missing {
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .absolute(6.0, card_h - 17.0)
                .fill(set_alpha(theme.error(), 0.25))
                .border(1.0, theme.error())
                .help(tr("effects.missingModelOrIrFile"))
                .child(text("⚠").font(theme.ui_font(8.5, 700.0)).color(theme.error())),
        );
    } else if !enabled && !is_boundary {
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .absolute(6.0, card_h - 17.0)
                .fill(set_alpha(theme.bg(), 0.85))
                .border(1.0, set_alpha(theme.text_muted(), 0.45))
                .child(
                    text(tr("common.offCaps"))
                        .font(theme.ui_font(7.5, 700.0))
                        .color(theme.text_muted()),
                ),
        );
    }

    Piece {
        el: card,
        w: card_w,
        h: card_h,
    }
}

/// The lit well behind a card's icon (`.node-icon`). A theme's own well is opaque (Studio 1973's
/// dark jewel), the light themes' a flat tint, and the rest glow in the category's colour.
pub(super) fn icon_well(skin: &ControlBox, accent: Color) -> El {
    let well = el().size(ICON_WELL, ICON_WELL).radius(ICON_WELL * 0.5).center();
    // CSS runs a circle's gradient out to the box's farthest corner.
    let glow = |centre_y: f32, stops: [(f32, Color); 2]| {
        let reach = (0.5_f32.powi(2) + (1.0 - centre_y).powi(2)).sqrt() * ICON_WELL;
        ([0.5, centre_y], reach, stops)
    };

    if skin.fill_bottom >> 24 == 0xFF {
        let (centre, reach, stops) = glow(0.35, [(0.0, set_alpha(accent, 0.38)), (0.78, set_alpha(accent, 0.0))]);
        let mut base = *skin;
        base.fill_top = base.fill_bottom;
        return apply_control_box(well, &base, Some(ICON_WELL * 0.5)).radial_gradient(centre, reach, stops);
    }

    let well = well.border(1.0, set_alpha(accent, 0.24));

    if skin.fill_top == skin.fill_bottom {
        return well.fill(set_alpha(accent, 0.12));
    }

    let (centre, reach, stops) = glow(0.38, [(0.0, set_alpha(accent, 0.28)), (0.72, set_alpha(accent, 0.07))]);
    well.radial_gradient(centre, reach, stops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_as_tall_as_what_it_shows() {
        let near = |got: f32, wanted: f32| assert!((got - wanted).abs() < 0.01, "{got}, not {wanted}");
        // Input and Output; an effect with its type; one with artwork; an amp with artwork and a badge.
        near(card_height_for(false, false, false, 1.0), PLAIN_CARD_H);
        near(card_height_for(false, true, false, 1.0), 79.0);
        near(card_height_for(true, true, false, 1.0), 73.0);
        near(card_height_for(true, true, true, 1.0), 91.0);
        // Taller where its text is held to its size in a small window.
        assert!(card_height_for(false, true, false, 1.1) > 79.0);
    }

    #[test]
    fn a_name_cut_short_keeps_clear_of_the_edge() {
        let theme = Theme::by_name("dark");
        let name = &theme.skin.nodes.plain.name;
        let long = card_width_for("A NAME MUCH LONGER THAN ANY CARD IS WIDE", name, "", 1.0);
        assert_eq!(long, NAME_MAX + 2.0 * CARD_PAD[0]);
        assert_eq!(card_text_width(long, 1.0), NAME_MAX);
        assert_eq!(card_width_for("IN", name, "", 1.0), PLAIN_CARD_H);
    }
}

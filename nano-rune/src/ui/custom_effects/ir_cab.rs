//! The IR Cabinet's two IRs side by side: IR A's card, the blend between them, IR B's card
//! (`paramsPanel/irAbPanel.ts`). The rest of the cabinet is in the groups under the tabs.

use super::ir_align::{slot_colours, slot_filled, switched_on};
use super::ir_slot_list::{list_button, load_into, slot_irs, slot_list, slot_name};
use super::*;
use crate::ui::param_groups::param_cell;

/// Each slot's Level, Pan, the mic's Radial and Proximity, and Invert.
const SLOT_KEYS: [[&str; 5]; 2] = [
    ["slotAGain", "slotAPan", "micRadialA", "micProximityA", "slotAPolarity"],
    ["slotBGain", "slotBPan", "micRadialB", "micProximityB", "slotBPolarity"],
];

/// Why a control does nothing as things stand, if it does nothing.
fn inactive_reason(node: &GraphNode, key: &str) -> Option<&'static str> {
    let split = switched_on(node, "lrSplit");
    let both = slot_filled(node, 0) && slot_filled(node, 1);

    if key.starts_with("slot") && key.ends_with("Pan") && split {
        Some(tr("effects.lRSplitPlaysA"))
    } else if (key.starts_with("micRadial") || key.starts_with("micProximity")) && !switched_on(node, "micEmulation") {
        Some(tr("effects.turnOnMicsToMove"))
    } else if key == "irBlend" && split {
        Some(tr("effects.lRSplitPlaysBoth"))
    } else if (key == "irBlend" || key == "lrSplit") && !both {
        Some(tr("effects.loadBothIrsToBlend"))
    } else {
        None
    }
}

/// What share of the sound a slot's IR is.
fn share_text(node: &GraphNode, slot: usize) -> String {
    if !slot_filled(node, slot) {
        tr("common.empty").to_string()
    } else if !slot_filled(node, 1 - slot) {
        tr("common.alone").to_string()
    } else if switched_on(node, "lrSplit") {
        if slot == 0 {
            tr("common.left")
        } else {
            tr("common.right")
        }

        .to_string()
    } else {
        let blend = node.param("irBlend", 0.0).clamp(0.0, 1.0);
        let share = if slot == 0 { 1.0 - blend } else { blend };
        format!("{:.0}%", share * 100.0)
    }
}

/// A parameter's control under a name of the section's own, faded with the reason when it does
/// nothing.
fn control(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, key: &str, name: &str, theme: &Theme) -> Option<El> {
    let param = EffectParamInfo {
        name: name.to_string(),
        ..info.find_param(key)?.clone()
    };
    let cell = param_cell(s, node, info, &param, None, theme);
    Some(match inactive_reason(node, key) {
        Some(reason) => cell.opacity(0.4).help(reason),
        None => cell,
    })
}

pub(super) fn build_ir_cab_panel(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> El {
    let width = s.dynamic_widths.get("ir_ab").copied().unwrap_or(1000.0);
    let cards = [0, 1].map(|slot| slot_card(s, node, info, slot, theme));
    let [a, b] = cards;
    let stacked = width <= 520.0;
    let narrow = width <= 700.0;
    let centre = centre(s, node, info, narrow, theme);
    let list = s.ir_slot_drawer_open.then(|| slot_list(s, node, theme));
    let section = col()
        .key(format!("ir-ab/{}", node.id))
        .w_full()
        .gap(8.0)
        .label(tr("effects.irAAndIrB"))
        .on_layout_tx(|s: &mut AppState, r, tx| {
            if (s.dynamic_widths.get("ir_ab").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                s.dynamic_widths.insert("ir_ab".to_string(), r[2]);
            } else {
                tx.live_only();
            }
        });
    let section = if stacked {
        section.child(a.w_full()).child(centre).child(b.w_full())
    } else if narrow {
        section
            .child(
                row()
                    .w_full()
                    .gap(12.0)
                    .items_stretch()
                    .child(a.grow(1.0))
                    .child(b.grow(1.0)),
            )
            .child(centre)
    } else {
        section.child(
            row()
                .w_full()
                .gap(12.0)
                .items_stretch()
                .child(a.grow(1.0))
                .child(centre)
                .child(b.grow(1.0)),
        )
    };
    section.children(list)
}

/// Blend, L/R Split and Mics, down the middle or in a row under the cards.
fn centre(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, narrow: bool, theme: &Theme) -> El {
    let blend = blend_knob(s, node, theme);

    let blend = match inactive_reason(node, "irBlend") {
        Some(reason) => blend.opacity(0.4).help(reason),
        None => blend,
    };

    let controls = [
        Some(blend),
        control(s, node, info, "lrSplit", tr("effects.lRSplit"), theme),
        control(s, node, info, "micEmulation", tr("common.mics"), theme),
    ]
    .into_iter()
    .flatten();
    let button = (!s.ir_slot_drawer_open).then(|| list_button(s, theme));
    let centre = if narrow {
        row()
            .w_full()
            .px(12.0)
            .py(8.0)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .flex_wrap()
                    .justify_center()
                    .gaps(10.0, 24.0)
                    .children(controls),
            )
            .children(button)
    } else {
        col()
            .px(10.0)
            .pt(10.0)
            .pb(12.0)
            .min_w(86.0)
            .gap(12.0)
            .items_center()
            .child(col().min_h(26.0).children(button))
            .child(
                col()
                    .grow(1.0)
                    .gap(12.0)
                    .items_center()
                    .justify_center()
                    .children(controls),
            )
    };
    apply_control_box(centre, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)))
}

fn blend_knob(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let blend = node.param("irBlend", 0.0).clamp(0.0, 1.0);

    let shown = match (blend * 100.0).round() as i32 {
        0 => "A".to_string(),
        100 => "B".to_string(),
        b => format!("{}/{b}", 100 - b),
    };

    let set = |nid: String| {
        move |s: &mut AppState, to: f64| {
            s.proto
                .set_node_param(&mut s.client, &nid, "irBlend", to.clamp(0.0, 1.0));
            s.request_response_if_needed();
        }
    };
    let (turned, typed) = (set(node.id.clone()), set(node.id.clone()));
    with_midi_learn(
        rotary_knob_editable(
            s,
            &format!("ir/blend/{}", node.id),
            theme,
            38.0,
            blend as f32,
            0.0,
            tr_upper("common.blend"),
            &shown,
            format!("{:.0}", blend * 100.0),
            None,
            move |s, norm| turned(s, f64::from(norm)),
            // Typed as IR B's share in percent, so "1" is 1 %.
            move |s, percent| typed(s, percent / 100.0),
        ),
        crate::midi_address::node_param_address(&s.client, &node.id, "irBlend"),
        tr("customEffects.irBlend").to_string(),
    )
}

/// The slot's cab: its IR's own picture, or the stock one, faded while the slot is empty.
fn cab_picture(s: &AppState, node: &GraphNode, slot: usize, theme: &Theme) -> Option<El> {
    let own = node
        .resource_at(slot)
        .and_then(|r| s.client.find_library_resource("ir", &r.resource_id))
        .map(|ir| ir.image_url.trim())
        .filter(|url| !url.is_empty())
        .and_then(|url| {
            if url.starts_with("http://") || url.starts_with("https://") {
                s.assets.remote_image(url, 512.0)
            } else {
                s.assets.image(url)
            }
        });
    let picture = own.or_else(|| s.assets.image("images/equipment/cabs/cab-01.png"))?;
    let faded = if slot_filled(node, slot) { 1.0 } else { 0.35 };
    let radius = theme.corner(8.0);
    Some(
        el().w_full()
            .h(92.0)
            .radius(radius)
            .clip_rounded(radius)
            .fill(theme.input())
            .child(
                el().w_full()
                    .h(92.0)
                    .opacity(faded)
                    .pixels_fit(&picture, SurfaceFit::Fill),
            ),
    )
}

fn slot_card(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, slot: usize, theme: &Theme) -> El {
    let keys = SLOT_KEYS[slot];
    let filled = slot_filled(node, slot);
    let reference = node.resource_at(slot);
    let id = reference.map(|r| r.resource_id.clone()).unwrap_or_default();
    let path = reference.map(|r| r.file_path.clone()).unwrap_or_default();

    let irs = slot_irs(s, node, slot);
    let at = irs.iter().position(|ir| ir.id == id);
    let count = irs.len();
    let neighbour = |i: usize| irs.get(i).map(|ir| ir.id.clone());
    let previous = neighbour(at.map_or(0, |i| (i + count - 1) % count));
    let next = neighbour(at.map_or(0, |i| (i + 1) % count));

    let share = text(share_text(node, slot).to_uppercase())
        .font(theme.ui_font(10.0, 700.0).tracking(0.6))
        .color(theme.text_secondary())
        .opacity(if filled { 1.0 } else { 0.45 });
    let head = row()
        .w_full()
        .min_h(22.0)
        .center_y()
        .gap(8.0)
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(el().w(14.0).h(3.0).radius(2.0).fill(slot_colours(theme)[slot]))
                .child(
                    text(slot_name(slot).to_uppercase())
                        .font(theme.ui_font(10.0, 800.0).tracking(1.2))
                        .color(argb(theme.skin.group_title.colour)),
                ),
        )
        .child(spacer())
        .child(share)
        .child(invert_button(s, node, slot, theme));
    let picker = crate::ui::resource_rows::build_inline_resource_slot(
        s,
        theme,
        &node.id,
        "ir",
        slot as i32,
        "cab".to_string(),
        id,
        path,
        slot == 1,
        true,
        previous,
        next,
    );
    let cell = |key: &str, name: &str| control(s, node, info, key, name, theme);
    let mics = [
        cell(keys[2], tr("customEffects.radial")),
        cell(keys[3], tr("customEffects.proximity")),
    ];
    let divider = mics
        .iter()
        .any(Option::is_some)
        .then(|| el().w(1.0).h(64.0).fill(argb(theme.skin.group.border_colour)));
    let controls = row()
        .w_full()
        .flex_wrap()
        .justify_around()
        .gaps(10.0, 8.0)
        .opacity(if filled { 1.0 } else { 0.45 })
        .children(cell(keys[0], tr("common.level")))
        .children(cell(keys[1], tr("common.pan")))
        .children(divider)
        .children(mics.into_iter().flatten());

    let nid = node.id.clone();
    let card = col()
        .key(format!("ir-ab/{}/{slot}", node.id))
        .min_w(0.0)
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        // A row of the IR list lands anywhere on the card.
        .on_payload_drop_as::<AppState, IrListDrag>(move |s, ir, _at, _tx| load_into(s, &nid, ir, slot))
        .children(cab_picture(s, node, slot, theme))
        .child(head)
        .child(picker)
        .child(controls);
    apply_control_box(card, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)))
}

/// The slot's phase switch, lit while it plays inverted.
fn invert_button(s: &AppState, node: &GraphNode, slot: usize, theme: &Theme) -> El {
    let key = SLOT_KEYS[slot][4];
    let inverted = switched_on(node, key);
    let look = if inverted {
        ButtonLook::Active
    } else {
        ButtonLook::Edged
    };
    let nid = node.id.clone();
    let name = slot_name(slot);
    skinned_button(
        &format!("ir/inv/{}/{slot}", node.id),
        theme,
        &s.assets,
        look,
        None,
        Some("Ø"),
        Some(26.0),
        22.0,
        13.0,
        false,
        move |s| {
            let to = if inverted { 0.0 } else { 1.0 };
            s.proto.set_node_param(&mut s.client, &nid, key, to);
            s.request_response_if_needed();
        },
    )
    .label(tr_args("effects.invert", &[("slotName", &name)]))
    .help(tr_args("effects.invertSPolarity", &[("slotName", &name)]))
}

/// Whether a full-rig capture shares the cabinet's signal path (`chainRules.ts`).
pub(super) fn has_full_rig_nam_in_path(s: &AppState, cab_node: &GraphNode) -> bool {
    let Some(preset) = &s.client.active_preset else {
        return false;
    };
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();
    visited.insert(cab_node.id.as_str());
    queue.push_back(cab_node.id.as_str());

    while let Some(cur) = queue.pop_front() {
        for edge in &preset.graph.edges {
            let next = if edge.from == cur {
                Some(edge.to.as_str())
            } else if edge.to == cur {
                Some(edge.from.as_str())
            } else {
                None
            };

            if let Some(nid) = next
                && visited.insert(nid)
            {
                if let Some(cand) = preset.graph.find_node(nid) {
                    let is_nam = cand.node_type.eq_ignore_ascii_case(GUID_NAM_AMP)
                        || cand.node_type.eq_ignore_ascii_case(GUID_NAM_PEDAL)
                        || cand.node_type.eq_ignore_ascii_case(GUID_AMP_NAM_BLEND);

                    if is_nam
                        && let Some(res) = cand.resource_at(0)
                        && let Some(lr) = s.client.find_library_resource(&res.resource_type, &res.resource_id)
                    {
                        let cat_lc = lr.category.to_lowercase();
                        let gear_lc = lr.gear.to_lowercase();

                        if cat_lc.contains("full") || gear_lc.contains("full") || cat_lc == "full-rig" {
                            return true;
                        }
                    }
                }

                queue.push_back(nid);
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cab(resources: usize, params: &[(&str, f64)]) -> GraphNode {
        GraphNode {
            resources: (0..resources)
                .map(|i| ResourceRef {
                    resource_type: "ir".into(),
                    resource_id: format!("ir{i}"),
                    ..Default::default()
                })
                .collect(),
            params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_control_that_does_nothing_says_why() {
        let both = cab(2, &[("micEmulation", 1.0)]);
        assert_eq!(inactive_reason(&both, "irBlend"), None);
        assert_eq!(inactive_reason(&both, "slotAPan"), None);
        assert_eq!(inactive_reason(&both, "micRadialB"), None);

        let split = cab(2, &[("lrSplit", 1.0)]);
        assert_eq!(inactive_reason(&split, "slotBPan"), Some(tr("effects.lRSplitPlaysA")));
        assert_eq!(inactive_reason(&split, "irBlend"), Some(tr("effects.lRSplitPlaysBoth")));
        assert_eq!(inactive_reason(&split, "lrSplit"), None);
        assert_eq!(
            inactive_reason(&split, "micRadialA"),
            Some(tr("effects.turnOnMicsToMove"))
        );

        let alone = cab(1, &[]);
        assert_eq!(
            inactive_reason(&alone, "lrSplit"),
            Some(tr("effects.loadBothIrsToBlend"))
        );
        assert_eq!(inactive_reason(&alone, "slotAGain"), None);
    }

    #[test]
    fn a_card_says_how_much_of_the_sound_is_its_ir() {
        let both = cab(2, &[("irBlend", 0.25)]);
        assert_eq!(
            (share_text(&both, 0), share_text(&both, 1)),
            ("75%".into(), "25%".into())
        );
        assert_eq!(share_text(&cab(1, &[]), 0), tr("common.alone"));
        assert_eq!(share_text(&cab(1, &[]), 1), tr("common.empty"));
        assert_eq!(share_text(&cab(2, &[("lrSplit", 1.0)]), 1), tr("common.right"));
    }
}

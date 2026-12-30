mod context_menu;
mod fx_picker;
mod fx_picker_data;
mod multi_rig;
mod node_card;
mod readonly_card;
mod scene_bar;
mod tile_drop;

pub use context_menu::build_node_context_menu_overlay;
pub use fx_picker::{FxLibraryDrag, build_effect_picker_docked, build_effect_picker_overlay};
pub(super) use fx_picker_data::apply_fx_picker_entry_keep_open;
pub use fx_picker_data::step_fx_picker_focus;
use fx_picker_data::*;
pub use multi_rig::build_save_multi_rig_modal_overlay;
use multi_rig::*;
pub(super) use node_card::build_node_card;
use node_card::module_picture;
pub use readonly_card::ReadOnlyChainOpts;
pub(super) use readonly_card::build_readonly_node_card;
use readonly_card::{
    CARD_PAD, ICON_WELL, LINE_GAP, PICTURE_GAP, THUMB_ROOM, card_height_for, card_text_width, card_width_for,
};
use scene_bar::*;
use tile_drop::{takes_dragged_resource, with_node_drops};

use crate::app_config;
use crate::app_state::{AppState, DropdownItem, DropdownMenu, OpenForm};
use crate::chain_layout::{ChainItem, ChainLayout, build_chain_layout, drawn_order};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::layouts::{parse_preference_rules, resolve_layout_for_node};
use crate::model::*;
use crate::model_ext::{
    GUID_AMP_NAM_BLEND, GUID_EQ_PITCH_TRACKING, GUID_TRANSPOSE_HYBRID, GUID_TRANSPOSE_STFT, GUID_WASM_HOST,
};
use crate::name_order::compare_names;
use crate::protocol_ext::fx_item_key;
use crate::theme::ControlText;
use crate::theme::{
    Theme, apply_control_box, argb, backdrop_layers, color_to_argb, node_class_accent, saturate, set_alpha,
};
use crate::ui::chain_strip::{Piece, build_strip, edge_key};
use crate::ui::side_menu::tab_strip;
use crate::ui::widgets::{ButtonLook, dressed, dropdown, icon_el, record_anchor, rotary_knob_editable, skinned_button};
use rune::{Align, Color, Cursor, El, Side, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug)]
struct SceneDrag {
    scene_id: String,
    from_index: usize,
}

#[derive(Clone, Debug)]
pub(super) struct ChainNodeDrag {
    pub(super) node_id: String,
    visual_index: usize,
}

/// Matches `core/src/uiclient/ChainDropRules.h` (`kBypassFlickDistance = 36`, `kBypassFlickRatio = 1.2`).
pub(super) fn is_bypass_flick(dx: f32, dy: f32) -> bool {
    dy.abs() >= 36.0 && dy.abs() > dx.abs() * 1.2
}

/// A block let go where nothing takes it, `dx`, `dy` from where its drag began: a flick up or down
/// switches it on or off.
pub(super) fn apply_node_flick(s: &mut AppState, node_id: &str, dx: f32, dy: f32) {
    if !is_bypass_flick(dx, dy) {
        return;
    }

    let enabled = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(node_id))
        .map(|n| n.enabled);

    if let Some(enabled) = enabled {
        s.proto.set_node_bypassed(&mut s.client, node_id, enabled);
    }
}

/// Resolves the exact paired `(splitter_id, mixer_id)` for a Splitter or Join Mixer node
/// using the structured `ChainLayout` (safe for presets with multiple parallel splits).
pub fn find_paired_split_for_node(graph: &SignalGraph, node_id: &str) -> Option<(String, String)> {
    let layout = build_chain_layout(graph);
    fn walk(items: &[ChainItem], target: &str) -> Option<(String, String)> {
        for it in items {
            if let ChainItem::Parallel {
                split_node_id,
                join_node_id,
                branches,
                ..
            } = it
            {
                if split_node_id == target || join_node_id == target {
                    return Some((split_node_id.clone(), join_node_id.clone()));
                }

                for b in branches {
                    if let Some(found) = walk(&b.items, target) {
                        return Some(found);
                    }
                }
            }
        }

        None
    }
    walk(&layout.items, node_id)
}

/// Precomputed per-strip data shared across every node card so building a strip stays O(N)
/// instead of re-running DAG layout and JSON layout-preference parsing per card.
pub(super) struct ChainStripCtx<'a> {
    pub visual_order: std::collections::HashMap<&'a str, usize>,
    pub pref_rules: Vec<crate::layouts::LayoutPreferenceRule>,
}

impl<'a> ChainStripCtx<'a> {
    pub fn from_layout(s: &AppState, layout: &'a ChainLayout) -> Self {
        fn collect<'a>(items: &'a [ChainItem], out: &mut std::collections::HashMap<&'a str, usize>) {
            for it in items {
                match it {
                    ChainItem::Node { node_id } => {
                        let idx = out.len();
                        out.insert(node_id.as_str(), idx);
                    }
                    ChainItem::Parallel {
                        split_node_id,
                        join_node_id,
                        branches,
                        ..
                    } => {
                        let sidx = out.len();
                        out.insert(split_node_id.as_str(), sidx);

                        for b in branches {
                            collect(&b.items, out);
                        }

                        let jidx = out.len();
                        out.insert(join_node_id.as_str(), jidx);
                    }
                }
            }
        }
        let mut visual_order = std::collections::HashMap::new();
        collect(&layout.items, &mut visual_order);
        let pref_rules =
            parse_preference_rules(s.client.ext.app_settings.get(app_config::UI_EFFECT_LAYOUT_PREFERENCES));
        Self {
            visual_order,
            pref_rules,
        }
    }
}

/// The least a card is across and down (`.signal-node`): Input's and Output's height.
pub(super) const PLAIN_CARD_H: f32 = 72.0;
/// How far a card's artwork stands over its top edge, in the space round the lines.
const THUMB_OVERHANG: f32 = 7.0;
pub(super) const ICON_CARD_SZ: f32 = 42.0;

const SCENE_BAR_H: f32 = 32.0;
const COMPOSITE_BANNER_H: f32 = 34.0;
const MULTI_RIG_TABS_H: f32 = 28.0;
/// A compact stage shorter than this shows the chain as tiles.
const SHORT_STAGE: f32 = 480.0;

/// The tallest the chain's stage may grow to show its lines, so the editor under it keeps its room.
fn stage_height_cap(s: &AppState) -> f32 {
    // The bars round it keep their size when it is drawn larger.
    let height = s.viewport[1] / s.chain_zoom();
    let cap = if s.is_wide() {
        (height * 0.36).min(height - 440.0)
    } else {
        compact_stage_height(s) * 0.42
    };
    cap.max(138.0)
}

/// A compact window's height, less its header and tab bar.
fn compact_stage_height(s: &AppState) -> f32 {
    let portrait = s.viewport[1] >= s.viewport[0];
    s.viewport[1] - if portrait { 120.0 } else { 82.0 }
}

pub fn build_chain_stage(s: &AppState, theme: &Theme, full_height: bool) -> El {
    let theme = &theme.with_text_held(s.chain_zoom());

    if s.client.ext.ui_settings.signal_path_collapsed && !full_height {
        let unfold = row()
            .key("chain/unfold")
            .h(24.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| s.toggle_chain_collapsed())
            .child(icon_el(&s.assets, "ui-chevron-right", 10.0, theme.text_muted()))
            .child(
                text(tr("common.signalChainCaps"))
                    .font(theme.ui_font(9.5, 700.0).tracking(0.9))
                    .color(theme.text_muted()),
            );
        return dressed(
            theme,
            &s.assets,
            theme.bar(),
            &theme.skin.backdrops.chain,
            0.0,
            unfold.w_full(),
        )
        .w_full()
        .h(24.0);
    }

    let in_composite_edit = s.client.ext.composite_edit.active;
    let scene_bar = if in_composite_edit {
        build_composite_edit_banner(s, theme)
    } else {
        build_scene_bar(s, theme)
    };
    let multi_rig_on = s.client.ext.feature_enabled("multiRig") && !in_composite_edit;
    let multi_rig_tabs = if multi_rig_on {
        build_multi_rig_tabs(s, theme)
    } else {
        None
    };
    let mixer_view = multi_rig_on && s.chain_mixer_view && s.client.ext.mixer.active_preset_ids.len() >= 2;
    let bars = if mixer_view {
        0.0
    } else if in_composite_edit {
        COMPOSITE_BANNER_H
    } else {
        SCENE_BAR_H
    } + if multi_rig_tabs.is_some() {
        MULTI_RIG_TABS_H
    } else {
        0.0
    };
    let cap = stage_height_cap(s);
    let mut icons_mode = s.chain_tiles();
    let (chain_body, chain_h) = if mixer_view {
        (build_multi_rig_mixer_view(s, theme), 124.0)
    } else {
        // A compact split shows tiles where cards would crowd out the editor, unless the user has
        // picked the size.
        let may_shrink = !full_height && !s.is_wide() && s.compact_chain_tiles.is_none();
        icons_mode |= may_shrink && compact_stage_height(s) < SHORT_STAGE;
        let mut strip = build_strip(s, theme, icons_mode);

        if may_shrink && !icons_mode && strip.h + bars > cap {
            icons_mode = true;
            strip = build_strip(s, theme, true);
        }

        (strip.el, strip.h)
    };

    // A round + at the bottom right, for touch screens: the + on each connector is small there.
    let in_comp_fab = in_composite_edit;
    let mut fab_el = el()
        .key("chain/fab-add")
        .role("button")
        .focusable(true)
        .size(34.0, 34.0)
        .radius(17.0)
        .center();
    let fab_ink = if crate::ui::control_bar::tool_key_has_box(theme) {
        let ks = &theme.skin.keys.tool;
        fab_el = apply_control_box(fab_el, &ks.box_, Some(17.0));

        for layer in backdrop_layers(&theme.skin.backdrops.key_tool, 17.0, |rel| s.assets.image(rel)) {
            fab_el = fab_el.child(layer);
        }

        fab_el = fab_el.hover_brightness(1.08);

        if crate::theme::visible(ks.ink) {
            argb(ks.ink)
        } else {
            theme.text()
        }
    } else {
        fab_el = fab_el
            .fill(theme.elevated())
            .border(1.0, theme.border_medium())
            .shadow(3.0, 10.0, argb(0x55000000))
            .hover_fill(theme.accent())
            .hover_border(theme.accent());
        theme.text()
    };
    let fab = record_anchor(
        fab_el
            .cursor(Cursor::Pointer)
            .help(tr("effects.addEffectOrScene"))
            .on_press(move |s: &mut AppState| {
                if in_comp_fab {
                    s.open_fx_picker(PickerTarget::AppendEnd);
                    return;
                }

                if s.dropdown.as_ref().is_some_and(|d| d.key == "chain/fab-add") {
                    s.dropdown = None;
                    return;
                }

                s.close_all_popovers();
                let mut anchor = s.anchor_rects.get("chain/fab-add").copied().unwrap_or([
                    s.viewport[0] - 54.0,
                    s.viewport[1] * 0.35,
                    34.0,
                    34.0,
                ]);
                // No room is left under it, so the menu opens above the button.
                anchor[3] = s.viewport[1] - anchor[1];
                let items = vec![
                    DropdownItem::new(tr("common.addFx"), false),
                    DropdownItem::new(tr("app.addScene"), false),
                ];
                let highlighted = DropdownMenu::initial_highlight(&items);
                s.dropdown = Some(DropdownMenu {
                    key: "chain/fab-add".to_string(),
                    anchor,
                    items,
                    highlighted,
                    on_pick: std::rc::Rc::new(|s: &mut AppState, idx: usize| match idx {
                        0 => s.open_fx_picker(PickerTarget::AppendEnd),
                        1 => {
                            s.proto.add_scene(&s.client);
                            s.client.active_preset_dirty = true;
                        }
                        _ => {}
                    }),
                });
            })
            .child(icon_el(&s.assets, "ui-plus", 16.0, fab_ink)),
        "chain/fab-add",
    );

    let mut stage_inner = col().w_full().h_full().min_h(0.0);

    if let Some(mr_bar) = multi_rig_tabs {
        stage_inner = stage_inner.child(mr_bar);
    }

    if !mixer_view {
        stage_inner = stage_inner.child(scene_bar);
    }

    let mut body_slot = el().w_full().grow(1.0).min_h(0.0).child(chain_body);

    if !mixer_view && s.client.ext.touch_controls() {
        body_slot = body_slot.child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .items_end()
                .justify_end()
                .padding(12.0)
                .child(fab),
        );
    }

    stage_inner = stage_inner.child(body_slot);

    let mut box_el = dressed(
        theme,
        &s.assets,
        theme.bar(),
        &theme.skin.backdrops.chain,
        0.0,
        stage_inner,
    )
    .w_full();

    if full_height {
        box_el = box_el.grow(1.0).min_h(0.0);
    } else {
        let wanted = (chain_h + bars).max(if icons_mode { 0.0 } else { 150.0 });
        box_el = box_el.h(wanted.min(cap));
    }

    box_el
}

#[cfg(test)]
mod bypass_flick_tests {
    use super::{apply_node_flick, is_bypass_flick};
    use crate::app_state::AppState;
    use crate::model::{GraphNode, Preset, SignalGraph};

    #[test]
    fn a_flick_switches_the_block_off_and_the_next_one_on_again() {
        let mut s = AppState::for_tests();
        s.client.active_preset = Some(Preset {
            graph: SignalGraph {
                nodes: vec![GraphNode {
                    id: "drive".to_string(),
                    enabled: true,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        });
        let enabled = |s: &AppState| s.client.active_preset.as_ref().unwrap().graph.nodes[0].enabled;

        apply_node_flick(&mut s, "drive", 0.0, -20.0);
        assert!(enabled(&s), "too short to be a flick");
        apply_node_flick(&mut s, "drive", 0.0, -50.0);
        assert!(!enabled(&s), "a flick up switches it off");
        apply_node_flick(&mut s, "drive", 0.0, 50.0);
        assert!(enabled(&s), "a flick down switches it on again");
    }

    #[test]
    fn bypass_flick_matches_chain_drop_rules() {
        assert!(is_bypass_flick(0.0, -40.0), "straight drag up toggles bypass");
        assert!(is_bypass_flick(0.0, 40.0), "straight drag down toggles bypass");
        assert!(is_bypass_flick(20.0, -40.0), "mostly vertical drag up toggles bypass");
        assert!(!is_bypass_flick(0.0, -35.0), "too short vertically");
        assert!(!is_bypass_flick(40.0, -40.0), "diagonal 45deg is not steep enough");
        assert!(!is_bypass_flick(80.0, -20.0), "mostly horizontal reorder");
    }
}

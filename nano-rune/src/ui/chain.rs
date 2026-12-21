#![allow(dead_code)]

use crate::app_config;
use crate::app_state::{AppState, DropdownItem, DropdownMenu};
use crate::chain_layout::{ChainItem, ChainLayout, build_chain_layout};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::layouts::{parse_preference_rules, resolve_layout_for_node};
use crate::model::*;
use crate::model_ext::{
    GUID_AMP_NAM_BLEND, GUID_EQ_PITCH_TRACKING, GUID_TRANSPOSE_HYBRID, GUID_TRANSPOSE_STFT, GUID_WASM_HOST,
};
use crate::name_order::compare_names;
use crate::protocol_ext::fx_item_key;
use crate::theme::{
    Theme, apply_control_box, argb, backdrop_layers, color_to_argb, node_class_accent, saturate, set_alpha,
};
use crate::ui::chain_strip::{Piece, build_strip};
use crate::ui::side_menu::tab_strip;
use crate::ui::widgets::{ButtonLook, dressed, dropdown, icon_el, record_anchor, rotary_knob_editable, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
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

fn node_visual_order(preset: &Preset) -> Vec<String> {
    let layout = build_chain_layout(&preset.graph);
    fn collect(items: &[ChainItem], out: &mut Vec<String>) {
        for it in items {
            match it {
                ChainItem::Node { node_id } => out.push(node_id.clone()),
                ChainItem::Parallel {
                    split_node_id,
                    join_node_id,
                    branches,
                    ..
                } => {
                    out.push(split_node_id.clone());

                    for b in branches {
                        collect(&b.items, out);
                    }

                    out.push(join_node_id.clone());
                }
            }
        }
    }
    let mut out = Vec::new();
    collect(&layout.items, &mut out);
    out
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

pub(super) const PLAIN_CARD_H: f32 = 72.0;
const THUMB_CARD_H: f32 = 86.0;
/// How far a card's artwork stands over its top edge.
const THUMB_OVERHANG: f32 = 5.0;
pub(super) const ICON_CARD_SZ: f32 = 42.0;

const SCENE_BAR_H: f32 = 32.0;
const COMPOSITE_BANNER_H: f32 = 34.0;
const MULTI_RIG_TABS_H: f32 = 28.0;
/// A compact stage shorter than this shows the chain as tiles.
const SHORT_STAGE: f32 = 480.0;

/// The tallest the chain's stage may grow to show its lines, so the editor under it keeps its room.
fn stage_height_cap(s: &AppState) -> f32 {
    let height = s.viewport[1];
    let cap = if s.is_wide() {
        (height * 0.5).min(height - 370.0)
    } else {
        compact_stage_height(s) * 0.45
    };
    cap.max(138.0)
}

/// A compact window's height, less its header and tab bar.
fn compact_stage_height(s: &AppState) -> f32 {
    let portrait = s.viewport[1] >= s.viewport[0];
    s.viewport[1] - if portrait { 120.0 } else { 82.0 }
}

pub fn build_chain_stage(s: &AppState, theme: &Theme, full_height: bool) -> El {
    if s.chain_collapsed && !full_height {
        let unfold = row()
            .key("chain/unfold")
            .h(24.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| {
                s.chain_collapsed = false;
                s.proto
                    .set_app_setting(&mut s.client, app_config::UI_CHAIN_COLLAPSED, json!(false));
            })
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
    let bars = if in_composite_edit {
        COMPOSITE_BANNER_H
    } else {
        SCENE_BAR_H
    } + if multi_rig_tabs.is_some() {
        MULTI_RIG_TABS_H
    } else {
        0.0
    };
    let cap = stage_height_cap(s);
    let mixer_view = multi_rig_on && s.chain_mixer_view && s.client.ext.mixer.active_preset_ids.len() >= 2;
    let mut icons_mode = s.chain_icons_mode;
    let (chain_body, chain_h) = if mixer_view {
        (build_multi_rig_mixer_view(s, theme), 195.0)
    } else {
        // A compact split shows tiles where cards would crowd out the editor, unless the user has
        // picked the size.
        let may_shrink = !full_height && !s.is_wide() && !s.chain_size_chosen;
        icons_mode |= may_shrink && compact_stage_height(s) < SHORT_STAGE;
        let mut strip = build_strip(s, theme, icons_mode);

        if may_shrink && !icons_mode && strip.h + bars > cap {
            icons_mode = true;
            strip = build_strip(s, theme, true);
        }

        (strip.el, strip.h)
    };

    // Floating circular '+' button at bottom-right of chain stage: opens Add FX / Add Scene menu
    let in_comp_fab = in_composite_edit;
    let mut fab_el = el()
        .key("chain/fab-add")
        .role("button")
        .focusable(true)
        .size(34.0, 34.0)
        .radius(17.0)
        .center();
    let fab_ink = if theme.skin.keys.tool.drawn {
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
                    s.close_all_popovers();
                    s.effect_picker = Some(PickerTarget::AppendEnd);
                    return;
                }

                if s.dropdown.as_ref().is_some_and(|d| d.key == "chain/fab-add") {
                    s.dropdown = None;
                    return;
                }

                s.close_all_popovers();
                let anchor = s.anchor_rects.get("chain/fab-add").copied().unwrap_or([
                    s.viewport[0] - 54.0,
                    s.viewport[1] * 0.35,
                    34.0,
                    34.0,
                ]);
                let items = vec![
                    DropdownItem::new(tr("common.addFx"), false),
                    DropdownItem::new(tr("common.addScene"), false),
                ];
                let highlighted = DropdownMenu::initial_highlight(&items);
                s.dropdown = Some(DropdownMenu {
                    key: "chain/fab-add".to_string(),
                    anchor,
                    items,
                    highlighted,
                    on_pick: std::rc::Rc::new(|s: &mut AppState, idx: usize| match idx {
                        0 => {
                            s.effect_picker = Some(PickerTarget::AppendEnd);
                        }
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

    stage_inner = stage_inner.child(scene_bar).child(
        el().w_full().grow(1.0).min_h(0.0).child(chain_body).child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .items_end()
                .justify_end()
                .padding(12.0)
                .child(fab),
        ),
    );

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
        let wanted = (chain_h + bars).max(if icons_mode {
            0.0
        } else {
            s.chain_area_height.max(150.0)
        });
        let h = wanted.min(cap);
        s.chain_shown.set((icons_mode, h));
        box_el = box_el.h(h);
    }

    box_el
}

fn build_scene_bar(s: &AppState, theme: &Theme) -> El {
    let collapse_btn = el()
        .key("chain/collapse")
        .size(22.0, 22.0)
        .center()
        .radius(5.0)
        .hover_fill(set_alpha(theme.text(), 0.08))
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.chain_collapsed = !s.chain_collapsed;
            let val = s.chain_collapsed;
            s.proto
                .set_app_setting(&mut s.client, app_config::UI_CHAIN_COLLAPSED, json!(val));
        })
        .child(icon_el(&s.assets, "ui-caret-up", 11.0, theme.text_muted()));

    let mut chips = row().center_y().gap(6.0);
    let scene_count = s.client.active_preset.as_ref().map(|p| p.scenes.len()).unwrap_or(0);

    if let Some(preset) = &s.client.active_preset {
        let can_remove = preset.scenes.len() > 1;

        for (idx, sc) in preset.scenes.iter().enumerate() {
            let active = sc.id == s.client.active_scene_id
                || (s.client.active_scene_id.is_empty() && preset.scenes.first().is_some_and(|f| f.id == sc.id));
            let sid_select = sc.id.clone();
            let sid_rename = sc.id.clone();
            let sid_commit = sc.id.clone();
            let sid_commit_sub = sc.id.clone();
            let sid_remove = sc.id.clone();
            let title_init = sc.title.clone();
            let is_renaming = s.scene_rename_id.as_deref() == Some(sc.id.as_str());
            let hover_ind = s.scene_drag_hover.filter(|(ti, _)| *ti == idx);

            let mut chip = row()
                .key(format!("scene/{}", sc.id))
                .role("tab")
                .focusable(true)
                .h(20.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    set_alpha(theme.elevated(), 0.85)
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.7)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.select_scene(&mut s.client, &sid_select);
                    s.ensure_valid_selection();
                })
                .on_double_press(move |s: &mut AppState| {
                    s.scene_rename_id = Some(sid_rename.clone());
                    s.scene_rename_edit = crate::text_field::TextEdit::new(&title_init);
                    s.pending_focus_key = Some(format!("sc/ren-input/{sid_rename}"));
                });

            if !is_renaming && can_remove {
                let drag_sid = sc.id.clone();
                let drag_lbl = sc.title.clone();
                chip = chip
                    .drag_payload(SceneDrag {
                        scene_id: drag_sid,
                        from_index: idx,
                    })
                    .drag_preview_label(drag_lbl)
                    .on_payload_drag_end(|s: &mut AppState, _outcome, _tx| {
                        s.scene_drag_hover = None;
                    })
                    .accepts_payload(move |_s: &AppState, payload| {
                        payload.downcast_ref::<SceneDrag>().is_some_and(|d| d.from_index != idx)
                    })
                    .on_payload_hover(move |s: &mut AppState, hover, _tx| {
                        if hover.left() {
                            if s.scene_drag_hover.is_some_and(|(ti, _)| ti == idx) {
                                s.scene_drag_hover = None;
                            }
                        } else if let Some(d) = hover.payload().downcast_ref::<SceneDrag>() {
                            s.scene_drag_hover = Some((idx, idx > d.from_index));
                        }
                    })
                    .on_payload_drop_as::<AppState, SceneDrag>(move |s, drag, _pt, _tx| {
                        s.scene_drag_hover = None;

                        if idx != drag.from_index {
                            s.proto.move_scene(&drag.scene_id, idx);
                            s.client.active_preset_dirty = true;
                        }
                    });
            }

            if is_renaming {
                let sc_key = format!("sc/ren-input/{}", sc.id);
                let sc_key_l = sc_key.clone();
                chip = chip
                    .child(
                        text_input(&s.scene_rename_edit, theme.ui_font(11.0, 600.0))
                            .key(sc_key)
                            .single_line()
                            .label(tr("effects.sceneName"))
                            .color(theme.text())
                            .w(88.0)
                            .autofocus()
                            .select_all_on_focus(true)
                            .on_layout_tx(move |s: &mut AppState, _r, tx: &mut rune::Tx| {
                                if s.pending_focus_key.as_deref() == Some(sc_key_l.as_str()) {
                                    s.pending_focus_key = None;
                                    tx.focus(sc_key_l.clone(), true);
                                } else {
                                    tx.live_only();
                                }
                            })
                            .on_edit(|s: &mut AppState| &mut s.scene_rename_edit)
                            .on_submit({
                                let sid_sub = sid_commit_sub.clone();
                                move |s: &mut AppState, _tx| {
                                    let t = s.scene_rename_edit.text.trim().to_string();

                                    if !t.is_empty() {
                                        s.proto.rename_scene(&sid_sub, &t);
                                        s.client.active_preset_dirty = true;
                                    }

                                    s.scene_rename_id = None;
                                }
                            })
                            .on_focus_lost(move |s: &mut AppState, _tx| {
                                if s.scene_rename_id.as_deref() == Some(sid_commit_sub.as_str()) {
                                    let t = s.scene_rename_edit.text.trim().to_string();

                                    if !t.is_empty() {
                                        s.proto.rename_scene(&sid_commit_sub, &t);
                                        s.client.active_preset_dirty = true;
                                    }

                                    s.scene_rename_id = None;
                                }
                            }),
                    )
                    .child(
                        el().size(14.0, 14.0)
                            .center()
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                let t = s.scene_rename_edit.text.trim().to_string();

                                if !t.is_empty() {
                                    s.proto.rename_scene(&sid_commit, &t);
                                    s.client.active_preset_dirty = true;
                                }

                                s.scene_rename_id = None;
                            })
                            .child(icon_el(&s.assets, "ui-check", 9.0, theme.success())),
                    );
            } else {
                chip = chip.child(
                    text(sc.title.as_str())
                        .font(theme.ui_font(10.5, 700.0))
                        .color(if active { theme.accent() } else { theme.text_secondary() }),
                );
            }

            if can_remove {
                let sc_title_del = sc.title.clone();
                chip = chip.child(
                    el().size(14.0, 14.0)
                        .center()
                        .radius(7.0)
                        .hover_fill(set_alpha(theme.text(), 0.14))
                        .cursor(Cursor::Pointer)
                        .help(tr("effects.deleteScene"))
                        .on_press(move |s: &mut AppState| {
                            s.ask_confirm(
                                tr("effects.deleteScene2"),
                                tr_args("effects.removeTheSceneFromThis", &[("title", &sc_title_del)]),
                                tr("effects.deleteScene"),
                                crate::app_state::ConfirmAction::DeleteScene(sid_remove.clone()),
                            );
                        })
                        .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_muted())),
                );
            }

            if idx < 4 {
                chip = crate::ui::widgets::with_midi_learn(
                    chip,
                    format!("scene.select{}", idx + 1),
                    tr_args("effects.scene", &[("idx", &(idx + 1)), ("title", &sc.title)]),
                );
            }

            if let Some((_, after)) = hover_ind {
                let bar = el().w(2.5).h(20.0).radius(1.5).fill(theme.accent());
                let wrapped = if after {
                    row().center_y().gap(3.0).child(chip).child(bar)
                } else {
                    row().center_y().gap(3.0).child(bar).child(chip)
                };
                chips = chips.child(wrapped);
            } else {
                chips = chips.child(chip);
            }
        }
    }

    let add_scene = el()
        .key("scene/add")
        .role("button")
        .focusable(true)
        .size(18.0, 18.0)
        .radius(9.0)
        .center()
        .fill(set_alpha(theme.elevated(), 0.85))
        .border(1.0, Color::TRANSPARENT)
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.proto.add_scene(&s.client);
            s.client.active_preset_dirty = true;
        })
        .accepts_payload(|_s: &AppState, payload| payload.is::<SceneDrag>())
        .on_payload_drop_as::<AppState, SceneDrag>(move |s, drag, _pt, _tx| {
            s.scene_drag_hover = None;

            if scene_count > 1 && drag.from_index + 1 < scene_count {
                s.proto.move_scene(&drag.scene_id, scene_count - 1);
                s.client.active_preset_dirty = true;
            }
        })
        .child(icon_el(&s.assets, "ui-plus", 11.0, theme.text_secondary()));
    chips = chips.child(add_scene);

    let wrap_btn = el()
        .key("chain/wrap-toggle")
        .size(24.0, 24.0)
        .radius(5.0)
        .center()
        .fill(Color::TRANSPARENT)
        .hover_fill(set_alpha(theme.text(), 0.08))
        .cursor(Cursor::Pointer)
        .help(if s.chain_wrap {
            tr("effects.wrappedMultiRowChainClick")
        } else {
            tr("effects.singleRowChainClickTo")
        })
        .on_press(|s: &mut AppState| s.chain_wrap = !s.chain_wrap)
        .child(icon_el(
            &s.assets,
            "ui-wrap",
            14.0,
            if s.chain_wrap {
                theme.text_secondary()
            } else {
                theme.text_muted()
            },
        ));

    row()
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .child(collapse_btn)
        .child(chips)
        .child(spacer())
        .child(wrap_btn)
}

fn build_composite_edit_banner(s: &AppState, theme: &Theme) -> El {
    let ce = &s.client.ext.composite_edit;
    row()
        .w_full()
        .h(34.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(set_alpha(theme.accent(), 0.16))
        .border(1.0, set_alpha(theme.accent(), 0.5))
        .child(icon_el(&s.assets, "ui-effect", 13.0, theme.accent()))
        .child(
            text(tr_args(
                "effects.editingComposite",
                &[("name", &ce.name), ("dirty", &(if ce.dirty { " *" } else { "" }))],
            ))
            .font(theme.ui_font(11.5, 700.0))
            .color(theme.text())
            .truncate()
            .grow(1.0)
            .min_w(0.0),
        )
        .child(skinned_button(
            "comp-edit/props",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.properties")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                let cid = s.client.ext.composite_edit.composite_id.clone();
                crate::ui::designers::open_composite_editor_for_active(s, &cid);
            },
        ))
        .child(skinned_button(
            "comp-edit/save",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-save"),
            Some(tr("common.save")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                let cid = s.client.ext.composite_edit.composite_id.clone();
                let name = s.client.ext.composite_edit.name.trim().to_string();

                if !cid.is_empty() && !name.is_empty() {
                    let existing = s.client.ext.composites.iter().find(|c| c.id == cid).cloned();
                    let (cat, desc, tags, params, resources) = if let Some(c) = existing {
                        (c.category, c.description, c.tags, c.exposed_params, c.exposed_resources)
                    } else if s.composite_editor_id == cid {
                        let tags: Vec<String> = s
                            .composite_editor_tags
                            .text
                            .split(',')
                            .map(|t| t.trim().to_string())
                            .filter(|t| !t.is_empty())
                            .collect();
                        (
                            s.composite_editor_category.clone(),
                            s.composite_editor_desc.text.trim().to_string(),
                            tags,
                            s.composite_editor_params.clone(),
                            s.composite_editor_resources.clone(),
                        )
                    } else {
                        let cat = s
                            .client
                            .active_preset
                            .as_ref()
                            .map(|p| p.category.clone())
                            .filter(|c| !c.is_empty())
                            .unwrap_or_else(|| "channel".to_string());
                        let desc = s
                            .client
                            .active_preset
                            .as_ref()
                            .map(|p| p.description.clone())
                            .unwrap_or_default();
                        let tags = s
                            .client
                            .active_preset
                            .as_ref()
                            .map(|p| p.tags.clone())
                            .unwrap_or_default();
                        (cat, desc, tags, Vec::new(), Vec::new())
                    };
                    s.proto
                        .save_active_as_composite(false, &cid, &name, &cat, &desc, &tags, &params, &resources);
                } else {
                    crate::ui::designers::open_composite_editor_for_active(s, &cid);
                }
            },
        ))
        .child(skinned_button(
            "comp-edit/save-as",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.saveAs")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                crate::ui::designers::open_composite_editor_for_active(s, "");
            },
        ))
        .child(skinned_button(
            "comp-edit/cancel",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("effects.exitEdit")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                s.proto.cancel_composite_edit();
                s.client.ext.composite_edit.active = false;
            },
        ))
}

fn card_width_for(name: &str, detail: &str) -> f32 {
    let nc = name.chars().count() as f32;
    let dc = detail.chars().count() as f32;
    let wanted = (nc * 7.8).max(dc * 5.0).min(164.0) + 28.0;
    wanted.clamp(82.0, 192.0)
}

/// Options for rendering a read-only signal chain diagram (e.g. inside Preset Details).
pub struct ReadOnlyChainOpts<'a> {
    pub show_missing_badges: bool,
    pub preset_id: &'a str,
    pub resource_names: Option<&'a std::collections::HashMap<String, String>>,
    pub blend_names: Option<&'a std::collections::HashMap<String, String>>,
}

/// Non-interactive skinned signal chain node card for read-only mini chain previews.
pub(super) fn build_readonly_node_card(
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

    if let Some(n) = node {
        if !is_boundary {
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

            if resolved_res.is_empty() {
                if let Some(bid) = n.config.get("blendId").filter(|id| !id.is_empty()) {
                    if let Some(b) = s.client.ext.blends.iter().find(|b| b.id == *bid && !b.name.is_empty()) {
                        resolved_res = b.name.clone();
                    } else if let Some(nm) = opts.blend_names.and_then(|m| m.get(bid)) {
                        resolved_res = nm.clone();
                    }
                }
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
            let disp = s.client.node_display_name(n);
            let resolved_thumb = resolve_layout_for_node(
                &s.client.ext.layout_library,
                pref_rules,
                n,
                effect_info,
                &disp,
                opts.preset_id,
            )
            .filter(|e| !e.layout.thumbnail_data_url.is_empty())
            .and_then(|e| {
                s.assets
                    .image_data_url(&e.layout_id, &e.layout.thumbnail_data_url, 128.0)
            });
            resolved_thumb.or_else(|| {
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

    let card_w = if is_boundary {
        76.0
    } else {
        card_width_for(&title, &subtitle)
    };
    let has_thumb = equip_img.is_some();
    let card_h = if has_thumb { THUMB_CARD_H } else { PLAIN_CARD_H };

    let mut card_box = node_skin.face.box_;

    if missing {
        card_box.border = 1.5;
        card_box.border_colour = theme.t().error;
    } else if !node_skin.fixed_border {
        card_box.border = 1.0;
        card_box.border_colour = color_to_argb(set_alpha(accent, 0.52));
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
        .justify_center()
        .px(10.0)
        .pt(if has_thumb { 26.0 } else { 8.0 })
        .pb(8.0)
        .gap(3.0)
        .opacity(if enabled { 1.0 } else { 0.5 })
        .help(tip);

    let card_r = if card_box.radius > 0.0 {
        card_box.radius
    } else {
        theme.corner(10.0)
    };
    card = apply_control_box(card, &card_box, Some(card_r));

    for layer in backdrop_layers(node_bd, card_r, |rel| s.assets.image(rel)) {
        card = card.child(layer);
    }

    if enabled && !theme.is_light() {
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
        let icon_well = el()
            .size(28.0, 28.0)
            .radius(14.0)
            .center()
            .fill(set_alpha(accent, 0.16))
            .border(1.0, set_alpha(accent, 0.35))
            .child(icon_el(&s.assets, &icon_name, 15.0, accent));
        card = card.child(icon_well);
    }

    let name_col = argb(node_skin.name.colour);
    let detail_col = argb(node_skin.detail);
    card = card.child(
        text(&title)
            .font(theme.control_text_style(&node_skin.name))
            .color(name_col)
            .truncate()
            .max_w(card_w - 18.0),
    );

    if !subtitle.is_empty() {
        card = card.child(
            text(subtitle)
                .font(theme.ui_font(8.5, 500.0))
                .color(detail_col)
                .truncate()
                .max_w(card_w - 18.0),
        );
    }

    if !arch_badge.is_empty() {
        let badge_col = if arch_badge == "A2" { theme.success() } else { accent };
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .fill(set_alpha(badge_col, 0.22))
                .border(1.0, set_alpha(badge_col, 0.45))
                .child(text(arch_badge).font(theme.ui_font(7.5, 700.0)).color(badge_col)),
        );
    }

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

/// Skinned signal chain node card (`NodeCard.h` + `NodeSkin` from `ThemeControls.generated.h`).
pub(super) fn build_node_card(
    s: &AppState,
    theme: &Theme,
    node_id: &str,
    icons_mode: bool,
    ctx: &ChainStripCtx<'_>,
) -> Piece {
    let is_input = node_id == INPUT_NODE_ID;
    let is_output = node_id == OUTPUT_NODE_ID;
    let is_boundary = is_input || is_output;
    let selected = s.selected_node_id == node_id;

    let node = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id));

    let enabled = node.map(|n| n.enabled).unwrap_or(true);
    let effect_info = node.and_then(|n| s.client.find_effect_type(&n.node_type));
    let category = effect_info.map(|e| e.category.as_str()).unwrap_or("utility");

    let node_class = if is_input {
        "delay" // green-tinted boundary accent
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

    let missing = s.client.missing_node_resources.contains(node_id);

    let title = if is_input {
        tr_upper("common.input").to_string()
    } else if is_output {
        tr_upper("common.output").to_string()
    } else if let Some(n) = node {
        s.client.node_display_name(n).to_uppercase()
    } else {
        node_id.to_uppercase()
    };

    let subtitle = if is_boundary {
        String::new()
    } else if let Some(n) = node {
        s.client.node_subtitle(n)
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

    // Equipment artwork thumbnail: prefer active custom layout thumbnailDataUrl over stock equipment art
    let equip_img = if !is_boundary {
        node.and_then(|n| {
            let disp = s.client.node_display_name(n);
            let resolved_thumb = resolve_layout_for_node(
                &s.client.ext.layout_library,
                &ctx.pref_rules,
                n,
                effect_info,
                &disp,
                &s.client.active_preset_id,
            )
            .filter(|e| !e.layout.thumbnail_data_url.is_empty())
            .and_then(|e| {
                s.assets
                    .image_data_url(&e.layout_id, &e.layout.thumbnail_data_url, 128.0)
            });
            resolved_thumb.or_else(|| {
                s.assets
                    .presentation
                    .equipment_image(&n.node_type, category)
                    .and_then(|rel| s.assets.image_sized(&rel, 128.0, 1.5))
            })
        })
    } else {
        None
    };

    let is_protected =
        is_boundary || node.is_some_and(|n| is_splitter_type(&n.node_type) || is_mixer_type(&n.node_type));
    let visual_index = ctx.visual_order.get(node_id).copied().unwrap_or(0);
    let is_being_dragged = s.dragging_node_id.as_deref() == Some(node_id);
    let node_drop_key = format!("node-drop/{node_id}");
    let is_drop_hover = s.drag_hover_target.as_deref() == Some(node_drop_key.as_str());

    // Telemetry LED state
    let led = |name: &str, clip: Color, on: Color, idle: Color| {
        let id = node_id.to_string();
        let scoped = format!("{}::{node_id}", s.client.active_preset_id);
        s.live_levels
            .color(&format!("{name}/{node_id}"), &s.client.telemetry, move |t| {
                let reading = if is_input {
                    t.input
                } else if is_output {
                    t.output
                } else {
                    t.nodes
                        .get(&scoped)
                        .or_else(|| t.nodes.get(&id))
                        .copied()
                        .unwrap_or_default()
                };

                if reading.clipped {
                    clip
                } else if reading.peak_db > -60.0 {
                    on
                } else {
                    idle
                }
            })
    };
    let led_col = enabled.then(|| {
        led(
            "led",
            theme.error(),
            theme.success(),
            set_alpha(theme.text_muted(), 0.45),
        )
    });
    let led_glow = enabled.then(|| {
        let lit = |colour| set_alpha(colour, 0.7);
        led("led-glow", lit(theme.error()), lit(theme.success()), Color::TRANSPARENT)
    });

    let node_skin = if selected {
        &theme.skin.nodes.selected
    } else {
        &theme.skin.nodes.plain
    };
    let node_bd = if selected {
        &theme.skin.backdrops.node_selected
    } else {
        &theme.skin.backdrops.node_plain
    };

    // Compact icon-tile mode (42x42)
    if icons_mode {
        let nid = node_id.to_string();
        let mut tile = el()
            .key(format!("node-tile/{node_id}"))
            .role("button")
            .focusable(true)
            .size(ICON_CARD_SZ, ICON_CARD_SZ)
            .center()
            .radius(9.0)
            .fill(theme.card())
            .border(
                if selected || is_drop_hover { 2.0 } else { 1.0 },
                if is_drop_hover {
                    theme.accent()
                } else if missing {
                    theme.error()
                } else if selected {
                    accent
                } else {
                    set_alpha(accent, 0.55)
                },
            )
            .opacity(if is_being_dragged {
                0.35
            } else if enabled {
                1.0
            } else {
                0.45
            })
            .cursor(Cursor::Pointer)
            .help(title.as_str())
            .on_press(move |s: &mut AppState| s.select_node(nid.clone()));

        if s.is_split() {
            tile = tile.press_on_down();
        }

        tile = tile.child(match &equip_img {
            Some(px) => el().size(36.0, 36.0).radius(6.0).pixels_fit(px, SurfaceFit::Fit),
            None => icon_el(&s.assets, &icon_name, 19.0, accent),
        });

        if !is_boundary {
            let ctx_nid = node_id.to_string();
            let bp_nid = node_id.to_string();
            let pwr_rest_op = if !enabled { 0.85 } else { 0.0 };
            tile = tile
                .hover_group()
                .on_secondary_press(move |s: &mut AppState, pt, _tx| {
                    s.close_all_popovers();
                    s.context_menu = Some(ContextMenuState {
                        node_id: ctx_nid.clone(),
                        x: pt.x,
                        y: pt.y,
                    });
                })
                .child(
                    el().key(format!("node-tile/{node_id}/pwr"))
                        .size(14.0, 14.0)
                        .radius(7.0)
                        .center()
                        .absolute(ICON_CARD_SZ - 15.0, 1.0)
                        .fill(if enabled {
                            set_alpha(theme.success(), 0.28)
                        } else {
                            set_alpha(theme.error(), 0.34)
                        })
                        .border(1.0, if enabled { theme.success() } else { theme.error() })
                        .group_opacity(pwr_rest_op, 1.0)
                        .cursor(Cursor::Pointer)
                        .help(if enabled {
                            tr("effects.bypassEffectSpace")
                        } else {
                            tr("effects.enableEffectSpace")
                        })
                        .on_press(move |s: &mut AppState| {
                            s.proto.set_node_bypassed(&mut s.client, &bp_nid, enabled);
                        })
                        .child(icon_el(
                            &s.assets,
                            "ui-power",
                            8.0,
                            if enabled { theme.success() } else { theme.error() },
                        )),
                );

            if !is_protected {
                let rm_nid = node_id.to_string();
                tile = tile.child(
                    el().key(format!("node-tile/{node_id}/rm"))
                        .size(14.0, 14.0)
                        .radius(7.0)
                        .center()
                        .absolute(1.0, 1.0)
                        .fill(set_alpha(theme.bg(), 0.85))
                        .border(1.0, theme.border())
                        .hover_fill(theme.error())
                        .group_opacity(0.0, 1.0)
                        .cursor(Cursor::Pointer)
                        .help(tr("effects.removeEffectDelete"))
                        .on_press(move |s: &mut AppState| {
                            s.proto.remove_node(&mut s.client, &rm_nid);
                        })
                        .child(icon_el(&s.assets, "ui-close", 7.0, theme.text())),
                );
            }
        }

        if !is_protected {
            let drag_nid = node_id.to_string();
            let drag_lbl = title.clone();
            let acc_nid = node_id.to_string();
            let drop_nid = node_id.to_string();
            let hkey = node_drop_key.clone();
            tile = tile
                .drag_payload(ChainNodeDrag {
                    node_id: drag_nid.clone(),
                    visual_index,
                })
                .drag_preview_label(drag_lbl)
                .on_payload_drag_start(move |s: &mut AppState, _p, tx| {
                    s.dragging_node_id = Some(drag_nid.clone());
                    s.chain_drag_start = tx.active_app_drag().and_then(|d| d.pointer());
                    s.chain_drag_bypass_armed = false;
                })
                .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                    s.dragging_node_id = None;
                    s.drag_hover_target = None;
                    s.chain_drag_start = None;
                    s.chain_drag_bypass_armed = false;
                })
                .accepts_payload(move |_s: &AppState, payload| {
                    payload
                        .downcast_ref::<ChainNodeDrag>()
                        .is_some_and(|d| d.node_id != acc_nid)
                })
                .on_payload_hover(move |s: &mut AppState, hover, _tx| {
                    if hover.left() {
                        if s.drag_hover_target.as_deref() == Some(hkey.as_str()) {
                            s.drag_hover_target = None;
                        }
                    } else {
                        s.drag_hover_target = Some(hkey.clone());
                    }
                })
                .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
                    apply_node_drop_on_node(s, &drag.node_id, drag.visual_index, &drop_nid, visual_index);
                });
        }

        if let (Some(led), Some(glow)) = (&led_col, &led_glow) {
            tile = tile.child(
                el().size(5.0, 5.0)
                    .radius(2.5)
                    .fill(led.get())
                    .live_fill(led)
                    .shadow(0.0, 6.0, glow.get())
                    .live_shadow(glow)
                    .absolute(ICON_CARD_SZ - 9.0, ICON_CARD_SZ - 9.0),
            );
        }

        return Piece {
            el: tile,
            w: ICON_CARD_SZ,
            h: ICON_CARD_SZ,
        };
    }

    let card_w = if is_boundary {
        76.0
    } else {
        card_width_for(&title, &subtitle)
    };
    let has_thumb = equip_img.is_some();
    let card_h = if has_thumb { THUMB_CARD_H } else { PLAIN_CARD_H };

    // Build card box styled from NodeSkin + category accent border
    let mut card_box = node_skin.face.box_;

    if is_drop_hover {
        card_box.border = 2.0;
        card_box.border_colour = color_to_argb(theme.accent());
        card_box.ring = 3.0;
        card_box.ring_colour = color_to_argb(set_alpha(theme.accent(), 0.35));
    } else if missing {
        card_box.border = 1.5;
        card_box.border_colour = theme.t().error;
    } else if !node_skin.fixed_border {
        let border_col = if selected { accent } else { set_alpha(accent, 0.52) };
        card_box.border = if selected { 1.5 } else { 1.0 };
        card_box.border_colour = color_to_argb(border_col);

        if selected {
            card_box.ring = 2.0;
            card_box.ring_colour = color_to_argb(set_alpha(accent, 0.25));
        }
    }

    let mut card = col()
        .key(format!("node/{node_id}"))
        .w(card_w)
        .h(card_h)
        .items_center()
        .justify_center()
        .px(10.0)
        .pt(if has_thumb { 26.0 } else { 8.0 })
        .pb(8.0)
        .gap(3.0)
        .hover_group()
        .cursor(Cursor::Pointer);

    let card_r = if card_box.radius > 0.0 {
        card_box.radius
    } else {
        theme.corner(10.0)
    };
    card = apply_control_box(card, &card_box, Some(card_r));

    if !selected && !is_drop_hover && !missing && !node_skin.fixed_border {
        card = card.hover_border(accent);
    }

    for layer in backdrop_layers(node_bd, card_r, |rel| s.assets.image(rel)) {
        card = card.child(layer);
    }

    // Subtle category underglow tint along bottom edge when enabled
    if enabled && !theme.is_light() {
        card = card.child(
            el().absolute(0.0, card_h - 22.0)
                .w(card_w)
                .h(22.0)
                .radius(card_r)
                .gradient(
                    Color::TRANSPARENT,
                    set_alpha(accent, if selected { 0.14 } else { 0.07 }),
                ),
        );
    }

    // Either overhanging equipment artwork thumbnail OR circular category icon badge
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
        let icon_well = el()
            .size(28.0, 28.0)
            .radius(14.0)
            .center()
            .fill(set_alpha(accent, 0.16))
            .border(1.0, set_alpha(accent, 0.35))
            .child(icon_el(&s.assets, &icon_name, 15.0, accent));
        card = card.child(icon_well);
    }

    // Title & subtitle
    let name_col = argb(node_skin.name.colour);
    let detail_col = argb(node_skin.detail);
    card = card.child(
        text(&title)
            .font(theme.control_text_style(&node_skin.name))
            .color(name_col)
            .truncate()
            .max_w(card_w - 18.0),
    );

    if !subtitle.is_empty() {
        card = card.child(
            text(subtitle)
                .font(theme.ui_font(8.5, 500.0))
                .color(detail_col)
                .truncate()
                .max_w(card_w - 18.0),
        );
    }

    // NAM architecture badge
    if !arch_badge.is_empty() {
        let badge_col = if arch_badge == "A2" { theme.success() } else { accent };
        card = card.child(
            el().px(4.0)
                .py(1.0)
                .radius(3.0)
                .fill(set_alpha(badge_col, 0.22))
                .border(1.0, set_alpha(badge_col, 0.45))
                .child(text(arch_badge).font(theme.ui_font(7.5, 700.0)).color(badge_col)),
        );
    }

    // Signal LED dot at bottom-right
    if let (Some(led), Some(glow)) = (&led_col, &led_glow) {
        card = card.child(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(led.get())
                .live_fill(led)
                .shadow(0.0, 6.0, glow.get())
                .live_shadow(glow)
                .absolute(card_w - 12.0, card_h - 12.0),
        );
    }

    // Missing resource warning badge & OFF bypass pill (matches WebView graphRender.ts)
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

    // Hover corner controls for non-boundary cards (top-left × remove/collapse, top-right power bypass)
    if !is_boundary {
        let rest_op = if !enabled { 0.85 } else { 0.0 };
        let rm_rest_op = 0.0;
        let node_opt = s.client.active_preset.as_ref().and_then(|p| p.graph.find_node(node_id));
        let node_is_splitter = node_opt.is_some_and(|n| is_splitter_type(&n.node_type));
        let node_is_mixer = node_opt.is_some_and(|n| is_mixer_type(&n.node_type));
        let paired_split = if node_is_mixer {
            s.client
                .active_preset
                .as_ref()
                .and_then(|p| find_paired_split_for_node(&p.graph, node_id))
        } else {
            None
        };

        if !node_is_splitter {
            let nid_rm = node_id.to_string();
            let rm_help = if paired_split.is_some() {
                tr("effects.collapseParallelSplit")
            } else {
                tr("effects.removeEffectDelete")
            };
            let remove_btn = el()
                .key(format!("node/{node_id}/rm"))
                .size(16.0, 16.0)
                .radius(8.0)
                .center()
                .absolute(5.0, 5.0)
                .fill(set_alpha(theme.bg(), 0.8))
                .border(1.0, theme.border())
                .hover_fill(theme.error())
                .group_opacity(rm_rest_op, 1.0)
                .cursor(Cursor::Pointer)
                .help(rm_help)
                .on_press(move |s: &mut AppState| {
                    if let Some((sp, mx)) = &paired_split {
                        s.proto.collapse_split(sp, mx);
                    } else {
                        s.proto.remove_node(&mut s.client, &nid_rm);
                    }
                })
                .child(icon_el(&s.assets, "ui-close", 8.0, theme.text()));
            card = card.child(remove_btn);
        }

        let nid_bp = node_id.to_string();
        let power_btn = el()
            .key(format!("node/{node_id}/pwr"))
            .size(16.0, 16.0)
            .radius(8.0)
            .center()
            .absolute(card_w - 21.0, 5.0)
            .fill(if enabled {
                set_alpha(theme.success(), 0.22)
            } else {
                set_alpha(theme.error(), 0.28)
            })
            .border(1.0, if enabled { theme.success() } else { theme.error() })
            .group_opacity(rest_op, 1.0)
            .cursor(Cursor::Pointer)
            .help(if enabled {
                tr("effects.bypassEffectSpace")
            } else {
                tr("effects.enableEffectSpace")
            })
            .on_press(move |s: &mut AppState| {
                s.proto.set_node_bypassed(&mut s.client, &nid_bp, enabled);
            })
            .child(icon_el(
                &s.assets,
                "ui-power",
                9.0,
                if enabled { theme.success() } else { theme.error() },
            ));

        card = card.child(power_btn);
    }

    if is_being_dragged {
        card = card.opacity(0.35);
    } else if !enabled {
        card = card.opacity(0.48);
    }

    // Wire click (select), double-click (replace), right-click (context menu), and drag-and-drop reorder
    let nid_click = node_id.to_string();
    let nid_dbl = node_id.to_string();
    let nid_ctx = node_id.to_string();
    card = card.role("button").focusable(true).on_press(move |s: &mut AppState| {
        s.select_node(nid_click.clone());
    });

    // In split Play view the chain stays visible, so select immediately on mouse down (matching
    // WebView) without breaking touch scrolling or desktop drag-to-reorder.
    if s.is_split() {
        card = card.press_on_down();
    }

    card = card
        .on_double_press(move |s: &mut AppState| {
            let protected = s
                .client
                .active_preset
                .as_ref()
                .and_then(|p| p.graph.find_node(&nid_dbl))
                .is_some_and(|n| {
                    crate::model::is_splitter_type(&n.node_type) || crate::model::is_mixer_type(&n.node_type)
                });

            if !is_boundary && !protected {
                s.close_all_popovers();
                s.effect_picker = Some(PickerTarget::ReplaceNode(nid_dbl.clone()));
            }
        })
        .on_secondary_press(move |s: &mut AppState, p, _tx| {
            if !is_boundary {
                s.close_all_popovers();
                s.context_menu = Some(ContextMenuState {
                    node_id: nid_ctx.clone(),
                    x: p.x,
                    y: p.y,
                });
            }
        });

    if !is_protected {
        let drag_nid = node_id.to_string();
        let drag_lbl = title;
        let acc_nid = node_id.to_string();
        let drop_nid = node_id.to_string();
        let hkey = node_drop_key;
        card = card
            .drag_payload(ChainNodeDrag {
                node_id: drag_nid.clone(),
                visual_index,
            })
            .drag_preview_label(drag_lbl)
            .on_payload_drag_start(move |s: &mut AppState, _p, tx| {
                s.dragging_node_id = Some(drag_nid.clone());
                s.chain_drag_start = tx.active_app_drag().and_then(|d| d.pointer());
                s.chain_drag_bypass_armed = false;
            })
            .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                s.dragging_node_id = None;
                s.drag_hover_target = None;
                s.chain_drag_start = None;
                s.chain_drag_bypass_armed = false;
            })
            .accepts_payload(move |_s: &AppState, payload| {
                payload
                    .downcast_ref::<ChainNodeDrag>()
                    .is_some_and(|d| d.node_id != acc_nid)
            })
            .on_payload_hover(move |s: &mut AppState, hover, _tx| {
                if hover.left() {
                    if s.drag_hover_target.as_deref() == Some(hkey.as_str()) {
                        s.drag_hover_target = None;
                    }
                } else {
                    s.drag_hover_target = Some(hkey.clone());
                }
            })
            .on_payload_drop_as::<AppState, ChainNodeDrag>(move |s, drag, _pt, _tx| {
                apply_node_drop_on_node(s, &drag.node_id, drag.visual_index, &drop_nid, visual_index);
            });
    }

    // The artwork's overhang is counted at both ends, so the cables still meet the card's middle.
    let h = if has_thumb {
        card_h + 2.0 * THUMB_OVERHANG
    } else {
        card_h
    };
    Piece { el: card, w: card_w, h }
}

fn apply_node_drop_on_node(
    s: &mut AppState,
    drag_node_id: &str,
    drag_visual_index: usize,
    target_node_id: &str,
    target_visual_index: usize,
) {
    s.dragging_node_id = None;
    s.drag_hover_target = None;

    if drag_node_id == target_node_id {
        return;
    }

    // Mirror core/ui/ts/signalPathDropTargets.ts `resolveNodeDropAction`:
    // If dropping onto an earlier node with a single incoming edge not touching dragged, insert BEFORE it;
    // otherwise insert AFTER the target node.
    if target_visual_index < drag_visual_index {
        let incoming: Vec<GraphEdge> = s
            .client
            .active_preset
            .as_ref()
            .map(|p| {
                p.graph
                    .edges
                    .iter()
                    .filter(|e| e.to == target_node_id)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();

        if incoming.len() == 1 && incoming[0].from != drag_node_id && incoming[0].to != drag_node_id {
            s.proto.reorder_node_to_edge(&mut s.client, drag_node_id, &incoming[0]);
            return;
        }
    }

    s.proto.reorder_node(&mut s.client, drag_node_id, target_node_id);
}

/// Right-click context menu on a chain card (Bypass, Replace Effect, Move Left/Right, Remove).
pub fn build_node_context_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(ctx) = &s.context_menu else {
        return el();
    };
    let node_id = ctx.node_id.clone();
    let enabled = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&node_id))
        .map(|n| n.enabled)
        .unwrap_or(true);

    let item = |key: &str, icon_name: &str, label: &str, danger: bool, on_click: Box<dyn Fn(&mut AppState)>| {
        let ink = if danger { theme.error() } else { theme.modal_text() };
        row()
            .key(key)
            .w_full()
            .h(30.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                on_click(s);
                s.context_menu = None;
            })
            .child(icon_el(&s.assets, icon_name, 13.0, ink))
            .child(text(label).font(theme.ui_font(12.0, 500.0)).color(ink))
    };

    let node_obj = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&node_id));
    let is_splitter = node_obj.is_some_and(|n| is_splitter_type(&n.node_type));
    let is_mixer = node_obj.is_some_and(|n| is_mixer_type(&n.node_type));
    let visual_ids: Vec<String> = s
        .client
        .active_preset
        .as_ref()
        .map(node_visual_order)
        .unwrap_or_default();
    let non_boundary_ids: Vec<String> = visual_ids
        .into_iter()
        .filter(|id| id != INPUT_NODE_ID && id != OUTPUT_NODE_ID)
        .collect();
    let cur_pos = non_boundary_ids.iter().position(|id| id == &node_id);

    let nid1 = node_id.clone();
    let nid2 = node_id.clone();
    let nid3 = node_id.clone();
    let nid_l = node_id.clone();
    let nid_r = node_id.clone();
    let nid_ren = node_id.clone();
    let cur_title = node_obj.map(|n| s.client.node_display_name(n)).unwrap_or_default();

    let mut menu = col()
        .key("ctx-menu/card")
        .w(s.fit_w(200.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(8.0, 24.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item(
            "ctx/bypass",
            "ui-power",
            if enabled {
                tr("effects.bypassEffect")
            } else {
                tr("effects.enableEffect")
            },
            false,
            Box::new(move |s| s.proto.set_node_bypassed(&mut s.client, &nid1, enabled)),
        ));

    let mut menu_rows: usize = 1;

    if !is_splitter && !is_mixer {
        if let Some(pos) = cur_pos {
            if pos > 0 {
                menu_rows += 1;
                // Move earlier = insert onto the incoming edge BEFORE `non_boundary_ids[pos - 1]`
                let prev_id = non_boundary_ids[pos - 1].clone();
                let incoming_edge = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.edges.iter().find(|e| e.to == prev_id).cloned());
                menu = menu.child(item(
                    "ctx/move-left",
                    "ui-prev",
                    tr("common.moveEarlier"),
                    false,
                    Box::new(move |s| {
                        if let Some(edge) = &incoming_edge {
                            s.proto.reorder_node_to_edge(&mut s.client, &nid_l, edge);
                        } else {
                            s.proto.reorder_node(&mut s.client, &nid_l, &prev_id);
                        }
                    }),
                ));
            }

            if pos + 1 < non_boundary_ids.len() {
                menu_rows += 1;
                let target_r = non_boundary_ids[pos + 1].clone();
                let outgoing_edge = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|p| p.graph.edges.iter().find(|e| e.from == target_r).cloned());
                menu = menu.child(item(
                    "ctx/move-right",
                    "ui-next",
                    tr("common.moveLater"),
                    false,
                    Box::new(move |s| {
                        if let Some(edge) = &outgoing_edge {
                            s.proto.reorder_node_to_edge(&mut s.client, &nid_r, edge);
                        } else {
                            s.proto.reorder_node(&mut s.client, &nid_r, &target_r);
                        }
                    }),
                ));
            }
        }

        // Discoverable "Split Parallel After This Node" option
        if let Some(out_edge) = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.edges.iter().find(|e| e.from == node_id).cloned())
        {
            menu_rows += 1;
            menu = menu.child(item(
                "ctx/split-after",
                "ui-plus",
                tr("effects.splitParallelAfter"),
                false,
                Box::new(move |s| s.proto.split_edge(&out_edge)),
            ));
        }

        menu_rows += 3;
        menu = menu
            .child(item(
                "ctx/rename",
                "ui-pencil",
                tr("effects.renameEffect2"),
                false,
                Box::new(move |s| {
                    s.select_node(nid_ren.clone());
                    s.effect_rename_node_id = Some(nid_ren.clone());
                    s.effect_rename_edit = crate::text_field::TextEdit::new(&cur_title);
                }),
            ))
            .child(item(
                "ctx/replace",
                "ui-swap",
                tr("effects.replaceEffect"),
                false,
                Box::new(move |s| {
                    s.effect_picker = Some(PickerTarget::ReplaceNode(nid2.clone()));
                }),
            ))
            .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
            .child(item(
                "ctx/remove",
                "ui-trash",
                tr("common.removeEffect"),
                true,
                Box::new(move |s| s.proto.remove_node(&mut s.client, &nid3)),
            ));
    } else if is_mixer || is_splitter {
        if let Some((split_id, mix_id)) = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| find_paired_split_for_node(&p.graph, &node_id))
        {
            menu_rows += 1;
            menu = menu
                .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
                .child(item(
                    "ctx/collapse",
                    "ui-trash",
                    tr("effects.collapseParallelSplit"),
                    true,
                    Box::new(move |s| s.proto.collapse_split(&split_id, &mix_id)),
                ));
        }
    }

    let menu_w = s.fit_w(200.0);
    let est_h = ((menu_rows as f32) * 32.0 + 24.0).min(s.dialog_room());
    let mx = ctx.x.clamp(8.0, (s.viewport[0] - menu_w - 8.0).max(8.0));
    let my = ctx.y.clamp(8.0, (s.viewport[1] - est_h - 8.0).max(8.0));

    el().key("ctx-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.context_menu = None)
        .child(menu.absolute(mx, my))
}

#[derive(Clone)]
enum FxPickerKind {
    Catalog {
        effect_type: String,
    },
    Blend {
        blend_id: String,
        name: String,
        blend_category: String,
    },
    CustomWasm {
        id: String,
        name: String,
        category: String,
        mod_type: String,
        mod_id: String,
        default_params: serde_json::Map<String, serde_json::Value>,
    },
    Composite {
        name: String,
        ctype: String,
    },
}

#[derive(Clone)]
struct FxPickerEntry {
    key_id: String,
    effect_type: String,
    blend_id: String,
    custom_effect_id: String,
    name: String,
    category: String,
    subtitle: String,
    description: String,
    badge: Option<&'static str>,
    icon_name: String,
    accent: Color,
    item_key: String,
    kind: FxPickerKind,
}

fn composite_depends_on(
    composites: &[crate::model_ext::CompositeDefinition],
    composite_id: &str,
    target_id: &str,
    visited: &mut HashSet<String>,
) -> bool {
    if composite_id == target_id {
        return true;
    }

    if !visited.insert(composite_id.to_string()) {
        return false;
    }

    let Some(def) = composites.iter().find(|c| c.id == composite_id) else {
        return false;
    };

    for child in &def.child_composite_ids {
        if composite_depends_on(composites, child, target_id, visited) {
            return true;
        }
    }

    false
}

fn collect_fx_picker_entries(s: &AppState) -> Vec<FxPickerEntry> {
    let allow_custom_fx = s.client.ext.feature_enabled("customEffects");
    let allow_experimental = s.client.ext.feature_enabled("experimentalEffects");
    let allow_blends = s.client.ext.feature_enabled("blendTools");
    let editing_comp_id = if s.client.ext.composite_edit.active {
        s.client.ext.composite_edit.composite_id.as_str()
    } else {
        ""
    };
    let is_experimental = |et: &str| {
        et.eq_ignore_ascii_case(GUID_EQ_PITCH_TRACKING)
            || et.eq_ignore_ascii_case(GUID_TRANSPOSE_STFT)
            || et.eq_ignore_ascii_case(GUID_TRANSPOSE_HYBRID)
    };
    let creates_cycle = |cid: &str| {
        !editing_comp_id.is_empty()
            && composite_depends_on(&s.client.ext.composites, cid, editing_comp_id, &mut HashSet::new())
    };

    let mut entries = Vec::new();

    for eff in &s.client.catalog {
        if eff.catalog_hidden || is_mixer_type(&eff.effect_type) {
            continue;
        }

        // Raw NAM Blend is represented through saved blend definitions below (WebView catalog.ts).
        if eff.effect_type.eq_ignore_ascii_case(GUID_AMP_NAM_BLEND) {
            continue;
        }

        if eff.effect_type.eq_ignore_ascii_case(GUID_WASM_HOST) && !allow_custom_fx {
            continue;
        }

        if !allow_experimental && is_experimental(&eff.effect_type) {
            continue;
        }

        if let Some(cid) = eff.effect_type.strip_prefix("composite:") {
            if creates_cycle(cid) {
                continue;
            }
        }

        let cat = if eff.effect_type.starts_with("composite:") {
            "composite".to_string()
        } else {
            s.assets.presentation.alias_category(&eff.category)
        };
        let accent = s.assets.presentation.category_colour(&cat);
        let icon_name = s.assets.presentation.icon_for(&eff.effect_type, &cat);
        let badge = if eff.requires_resource {
            if eff.resource_type.eq_ignore_ascii_case("nam") {
                Some("NAM")
            } else if eff.resource_type.eq_ignore_ascii_case("ir") {
                Some(tr("common.ir"))
            } else {
                Some(tr_upper("common.file2"))
            }
        } else {
            None
        };
        let item_key = fx_item_key(&eff.effect_type, "", "");
        entries.push(FxPickerEntry {
            key_id: format!("cat/{}", eff.effect_type),
            effect_type: eff.effect_type.clone(),
            blend_id: String::new(),
            custom_effect_id: String::new(),
            name: eff.name.clone(),
            subtitle: cat.to_uppercase(),
            category: cat,
            description: eff.description.clone(),
            badge,
            icon_name,
            accent,
            item_key,
            kind: FxPickerKind::Catalog {
                effect_type: eff.effect_type.clone(),
            },
        });
    }

    // Saved NAM Blends (categorized through blendCategories / defaultBlendCategory)
    if allow_blends || !s.client.ext.blends.is_empty() {
        for blend in &s.client.ext.blends {
            let cat = s.assets.presentation.blend_category(&blend.category);
            let accent = s.assets.presentation.category_colour(&cat);
            let item_key = fx_item_key(GUID_AMP_NAM_BLEND, &blend.id, "");
            let bcat = if blend.category.is_empty() {
                "amp".to_string()
            } else {
                blend.category.clone()
            };
            entries.push(FxPickerEntry {
                key_id: format!("blend/{}", blend.id),
                effect_type: GUID_AMP_NAM_BLEND.to_string(),
                blend_id: blend.id.clone(),
                custom_effect_id: String::new(),
                name: if blend.name.is_empty() {
                    tr("common.customBlend").to_string()
                } else {
                    blend.name.clone()
                },
                subtitle: tr("common.namBlend").to_string(),
                category: cat,
                description: tr_args("common.namBlend2", &[("category", &blend.category)]),
                badge: Some("NAM"),
                icon_name: "fx-amp".to_string(),
                accent,
                item_key,
                kind: FxPickerKind::Blend {
                    blend_id: blend.id.clone(),
                    name: blend.name.clone(),
                    blend_category: bcat,
                },
            });
        }
    }

    // Saved Custom WASM Effects
    if allow_custom_fx {
        for ce in &s.client.ext.custom_effects {
            let raw_cat = if ce.category.is_empty() {
                "utility"
            } else {
                ce.category.as_str()
            };
            let cat = s.assets.presentation.alias_category(raw_cat);
            let accent = s.assets.presentation.category_colour(&cat);
            let item_key = fx_item_key(GUID_WASM_HOST, "", &ce.id);
            entries.push(FxPickerEntry {
                key_id: format!("wasm/{}", ce.id),
                effect_type: GUID_WASM_HOST.to_string(),
                blend_id: String::new(),
                custom_effect_id: ce.id.clone(),
                name: if ce.name.is_empty() {
                    tr("common.customEffect").to_string()
                } else {
                    ce.name.clone()
                },
                subtitle: tr("effects.customWasm").to_string(),
                category: cat,
                description: tr_args("effects.customWasm2", &[("description", &ce.description)]),
                badge: None,
                icon_name: "ui-effect".to_string(),
                accent,
                item_key,
                kind: FxPickerKind::CustomWasm {
                    id: ce.id.clone(),
                    name: ce.name.clone(),
                    category: raw_cat.to_string(),
                    mod_type: if ce.module_resource_type.is_empty() {
                        "wasm".to_string()
                    } else {
                        ce.module_resource_type.clone()
                    },
                    mod_id: ce.wasm_resource_id.clone(),
                    default_params: ce.default_params.clone(),
                },
            });
        }
    }

    // Extra user-created Composite Effects not already registered in `catalog`
    let comp_accent = s.assets.presentation.category_colour("composite");

    for comp in &s.client.ext.composites {
        if creates_cycle(&comp.id) {
            continue;
        }

        let ctype = format!("composite:{}", comp.id);

        if s.client.catalog.iter().any(|e| e.effect_type == ctype) {
            continue;
        }

        let item_key = fx_item_key(&ctype, "", "");
        entries.push(FxPickerEntry {
            key_id: format!("comp/{}", comp.id),
            effect_type: ctype.clone(),
            blend_id: String::new(),
            custom_effect_id: String::new(),
            name: comp.name.clone(),
            subtitle: tr_upper("common.composite3").to_string(),
            category: "composite".to_string(),
            description: tr_args("common.composite", &[("name", &comp.description)]),
            badge: None,
            icon_name: "ui-layout".to_string(),
            accent: comp_accent,
            item_key,
            kind: FxPickerKind::Composite {
                name: comp.name.clone(),
                ctype,
            },
        });
    }

    entries
}

fn filter_fx_picker_entries(s: &AppState, entries: &[FxPickerEntry]) -> Vec<usize> {
    let query = s.picker_search.text.trim().to_lowercase();
    let mut visible: Vec<usize> = Vec::new();

    if !query.is_empty() {
        for (i, e) in entries.iter().enumerate() {
            if e.name.to_lowercase().contains(&query)
                || e.category.to_lowercase().contains(&query)
                || e.effect_type.to_lowercase().contains(&query)
                || e.description.to_lowercase().contains(&query)
                || e.subtitle.to_lowercase().contains(&query)
            {
                visible.push(i);
            }
        }

        visible.sort_by(|&a, &b| compare_names(&entries[a].name, &entries[b].name));
    } else if s.picker_category == "recent" {
        for rk in &s.client.ext.fx_recents {
            if let Some(idx) = entries.iter().position(|e| e.item_key == *rk) {
                if !visible.contains(&idx) {
                    visible.push(idx);
                }
            }
        }
    } else if s.picker_category == "favorites" {
        for (i, e) in entries.iter().enumerate() {
            if s.client.ext.fx_favorites.iter().any(|f| f == &e.item_key) {
                visible.push(i);
            }
        }

        visible.sort_by(|&a, &b| compare_names(&entries[a].name, &entries[b].name));
    } else {
        for (i, e) in entries.iter().enumerate() {
            if s.picker_category != "all" && e.category != s.picker_category {
                continue;
            }

            visible.push(i);
        }

        visible.sort_by(|&a, &b| compare_names(&entries[a].name, &entries[b].name));
    }

    visible
}

fn apply_fx_picker_entry(s: &mut AppState, target: &PickerTarget, entry: &FxPickerEntry) {
    // Replacing a node with its own effect type is a no-op (WebView parity: do not reset params).
    if let (PickerTarget::ReplaceNode(nid), FxPickerKind::Catalog { effect_type }) = (target, &entry.kind) {
        if s.client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(nid))
            .is_some_and(|n| n.node_type == *effect_type)
        {
            return;
        }
    }

    // Snapshot existing node IDs so the newly inserted node is auto-selected once the engine replies.
    if matches!(target, PickerTarget::AppendEnd | PickerTarget::InsertOnEdge(_)) {
        if let Some(p) = &s.client.active_preset {
            s.pending_select_new_node = Some(p.graph.nodes.iter().map(|n| n.id.clone()).collect());
        }
    }

    s.proto.record_fx_recent(&mut s.client, &entry.item_key);

    match &entry.kind {
        FxPickerKind::Catalog { effect_type } => match target {
            PickerTarget::AppendEnd => s.proto.add_node_end(&mut s.client, effect_type),
            PickerTarget::InsertOnEdge(edge) => s.proto.add_node_on_edge(&mut s.client, effect_type, edge),
            PickerTarget::ReplaceNode(nid) => s.proto.replace_node(&mut s.client, nid, effect_type),
        },
        FxPickerKind::Blend {
            blend_id,
            name,
            blend_category,
        } => {
            let opts = serde_json::json!({
                "config": { "blendId": blend_id },
                "label": name,
                "category": blend_category,
            });

            match target {
                PickerTarget::AppendEnd => s.proto.add_node_end_with(&mut s.client, GUID_AMP_NAM_BLEND, &opts),
                PickerTarget::InsertOnEdge(edge) => {
                    s.proto
                        .add_node_on_edge_with(&mut s.client, GUID_AMP_NAM_BLEND, edge, &opts)
                }
                PickerTarget::ReplaceNode(nid) => {
                    s.proto.replace_node_with(&mut s.client, nid, GUID_AMP_NAM_BLEND, &opts)
                }
            }

            s.client.set_toast(tr_args("effects.addedNamBlend", &[("name", &name)]));
        }
        FxPickerKind::CustomWasm {
            id,
            name,
            category,
            mod_type,
            mod_id,
            default_params,
        } => {
            let mut opts = serde_json::json!({
                "config": { "customEffectId": id },
                "label": name,
                "category": category,
                "resources": [{ "resourceType": mod_type, "resourceId": mod_id }],
            });

            if !default_params.is_empty() {
                opts["params"] = serde_json::Value::Object(default_params.clone());
            }

            match target {
                PickerTarget::AppendEnd => s.proto.add_node_end_with(&mut s.client, GUID_WASM_HOST, &opts),
                PickerTarget::InsertOnEdge(edge) => {
                    s.proto
                        .add_node_on_edge_with(&mut s.client, GUID_WASM_HOST, edge, &opts)
                }
                PickerTarget::ReplaceNode(nid) => s.proto.replace_node_with(&mut s.client, nid, GUID_WASM_HOST, &opts),
            }

            s.client
                .set_toast(tr_args("effects.addedCustomEffect", &[("name", &name)]));
        }
        FxPickerKind::Composite { name, ctype } => {
            match target {
                PickerTarget::AppendEnd => s.proto.add_node_end(&mut s.client, ctype),
                PickerTarget::InsertOnEdge(edge) => s.proto.add_node_on_edge(&mut s.client, ctype, edge),
                PickerTarget::ReplaceNode(nid) => s.proto.replace_node(&mut s.client, nid, ctype),
            }

            s.client
                .set_toast(tr_args("effects.addedComposite", &[("name", &name)]));
        }
    }

    s.effect_picker = None;
}

/// Picks the first visible FX Library item (used when pressing Enter in the FX Library).
pub fn pick_first_effect_picker_item(s: &mut AppState) -> bool {
    let Some(target) = s.effect_picker.clone() else {
        return false;
    };
    let entries = collect_fx_picker_entries(s);
    let visible = filter_fx_picker_entries(s, &entries);
    let Some(&first_idx) = visible.first() else {
        return false;
    };
    apply_fx_picker_entry(s, &target, &entries[first_idx]);
    true
}

/// FX Library Effect Picker overlay (`EffectPicker.cpp`): category sidebar with counts, search, effect cards.
pub fn build_effect_picker_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(target) = s.effect_picker.clone() else {
        return el();
    };

    let heading = match &target {
        PickerTarget::AppendEnd => tr("effects.fxLibraryAddEffect"),
        PickerTarget::InsertOnEdge(_) => tr("effects.fxLibraryInsertEffect"),
        PickerTarget::ReplaceNode(_) => tr("effects.fxLibraryReplaceEffect"),
    };

    let query = s.picker_search.text.trim().to_lowercase();
    let entries = collect_fx_picker_entries(s);
    let visible_indices = filter_fx_picker_entries(s, &entries);

    // Current node identity when replacing an existing node (shows a "Current" badge)
    let replace_current: Option<(String, String, String)> = match &target {
        PickerTarget::ReplaceNode(nid) => s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(nid))
            .map(|n| {
                let bid = n.config.get("blendId").cloned().unwrap_or_default();
                let cid = n.config.get("customEffectId").cloned().unwrap_or_default();
                (n.node_type.to_lowercase(), bid, cid)
            }),
        _ => None,
    };

    // Count all entries (catalog + blends + custom WASM + composites) by aliased category
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let total_allowed = entries.len();

    for entry in &entries {
        *counts.entry(entry.category.clone()).or_default() += 1;
    }

    // Category sidebar
    let narrow = s.is_narrow();
    let mut cats: Vec<El> = Vec::new();
    let make_cat_row = |id: String, name: String, count: usize, dot_col: Color| {
        let active = s.picker_category == id;
        let id_click = id.clone();
        let name = text(name)
            .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
            .color(if active { theme.accent() } else { theme.modal_text() });
        let cat = row()
            .key(format!("fxp/cat/{id}"))
            .h(28.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.5)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.picker_category = id_click.clone())
            .child(el().size(7.0, 7.0).radius(3.5).fill(dot_col))
            .child(if narrow {
                name
            } else {
                name.truncate().grow(1.0).min_w(0.0)
            })
            .child(
                text(format!("{count}"))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.modal_text_muted()),
            );

        if narrow { cat } else { cat.w_full() }
    };

    // Count favourites and recents across ALL allowed FX items (catalog, blends, custom WASM, composites)
    let fav_count = entries
        .iter()
        .filter(|e| s.client.ext.fx_favorites.iter().any(|f| f == &e.item_key))
        .count();
    let rec_count = s
        .client
        .ext
        .fx_recents
        .iter()
        .filter(|rk| entries.iter().any(|e| e.item_key == **rk))
        .count();

    let make_mark_row =
        |id: &'static str, name: &'static str, icon_name: &'static str, count: usize, icon_col: Color| {
            let active = s.picker_category == id;
            let name = text(name)
                .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                .color(if active { theme.accent() } else { theme.modal_text() });
            let cat = row()
                .key(format!("fxp/cat/{id}"))
                .role("tab")
                .focusable(true)
                .h(28.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.5)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.picker_category = id.to_string())
                .child(icon_el(
                    &s.assets,
                    icon_name,
                    12.0,
                    if active { theme.accent() } else { icon_col },
                ))
                .child(if narrow {
                    name
                } else {
                    name.truncate().grow(1.0).min_w(0.0)
                })
                .child(
                    text(format!("{count}"))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.modal_text_muted()),
                );

            if narrow { cat } else { cat.w_full() }
        };

    cats.push(make_mark_row(
        "favorites",
        tr("common.favourites"),
        "ui-star-filled",
        fav_count,
        theme.warning(),
    ));
    cats.push(make_mark_row(
        "recent",
        tr("common.recent"),
        "ui-clock",
        rec_count,
        theme.modal_text_secondary(),
    ));
    let rule = el().fill(theme.modal_border());
    cats.push(if narrow {
        rule.w(1.0).h(16.0).mx(2.0)
    } else {
        rule.w_full().h(1.0).my(3.0)
    });
    cats.push(make_cat_row(
        "all".to_string(),
        tr("effects.allEffects").to_string(),
        total_allowed,
        theme.accent(),
    ));
    let mut emitted_cats: HashSet<String> = HashSet::new();

    for cat_id in &s.assets.presentation.category_order {
        if let Some(&cnt) = counts.get(cat_id) {
            if cnt > 0 {
                emitted_cats.insert(cat_id.clone());
                let cname = s
                    .assets
                    .presentation
                    .categories
                    .get(cat_id)
                    .map(|c| tr_text(&c.name).to_string())
                    .unwrap_or_else(|| cat_id.clone());
                let ccol = s.assets.presentation.category_colour(cat_id);
                cats.push(make_cat_row(cat_id.clone(), cname, cnt, ccol));
            }
        }
    }

    for (cat_id, &cnt) in &counts {
        if cnt > 0 && !emitted_cats.contains(cat_id) {
            let cname = s
                .assets
                .presentation
                .categories
                .get(cat_id)
                .map(|c| tr_text(&c.name).to_string())
                .unwrap_or_else(|| cat_id.clone());
            let ccol = s.assets.presentation.category_colour(cat_id);
            cats.push(make_cat_row(cat_id.clone(), cname, cnt, ccol));
        }
    }

    // Effect cards grid (3 equal columns per row inside vertical scroll)
    let mut cards: Vec<El> = Vec::new();

    for idx in visible_indices {
        let entry = &entries[idx];
        let col_acc = entry.accent;
        let item_key_fav = entry.item_key.clone();
        let is_fav = s.client.ext.fx_favorites.iter().any(|f| f == &entry.item_key);
        let is_current = replace_current.as_ref().is_some_and(|(et, bid, cid)| {
            entry.effect_type.eq_ignore_ascii_case(et) && entry.blend_id == *bid && entry.custom_effect_id == *cid
        });
        let entry_click = entry.clone();
        let target_click = target.clone();

        let star_btn = el()
            .key(format!("fxp/star/{}", entry.key_id))
            .role("button")
            .focusable(true)
            .size(22.0, 22.0)
            .center()
            .radius(5.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.1))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.proto.toggle_fx_favorite(&mut s.client, &item_key_fav);
            })
            .child(icon_el(
                &s.assets,
                if is_fav { "ui-star-filled" } else { "ui-star" },
                12.0,
                if is_fav {
                    theme.warning()
                } else {
                    set_alpha(theme.modal_text_muted(), 0.65)
                },
            ));

        let mut card = row()
            .key(format!("fxp/card/{}", entry.key_id))
            .role("button")
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .h(54.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(if is_current {
                set_alpha(theme.accent(), 0.14)
            } else {
                theme.modal_bg_raised()
            })
            .border(
                1.0,
                if is_current {
                    theme.accent()
                } else {
                    theme.modal_border()
                },
            )
            .hover_border(col_acc)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                apply_fx_picker_entry(s, &target_click, &entry_click);
            })
            .child(
                el().size(32.0, 32.0)
                    .radius(16.0)
                    .center()
                    .fill(set_alpha(col_acc, 0.16))
                    .border(1.0, set_alpha(col_acc, 0.4))
                    .child(icon_el(&s.assets, &entry.icon_name, 16.0, col_acc)),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(entry.name.as_str())
                            .font(theme.ui_font(12.0, 600.0))
                            .color(theme.modal_text())
                            .truncate(),
                    )
                    .child(
                        text(entry.subtitle.as_str())
                            .font(theme.ui_font(9.0, 600.0).tracking(0.5))
                            .color(col_acc),
                    ),
            );

        if is_current {
            card = card.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.accent(), 0.22))
                    .child(
                        text(tr("common.current"))
                            .font(theme.ui_font(8.0, 700.0))
                            .color(theme.accent()),
                    ),
            );
        } else if let Some(badge) = entry.badge {
            card = card.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(col_acc, 0.16))
                    .child(text(badge).font(theme.ui_font(8.0, 700.0)).color(col_acc)),
            );
        }

        card = card.child(star_btn);
        cards.push(card);
    }

    let mut grid = col().w_full().gap(8.0);

    if cards.is_empty() {
        let empty_msg = if !query.is_empty() {
            tr("effects.noEffectsMatchYourSearch")
        } else if s.picker_category == "favorites" {
            tr("effects.starAnEffectToKeep")
        } else if s.picker_category == "recent" {
            tr("effects.effectsYouAddToThe")
        } else {
            tr("effects.noEffectsInThisCategory")
        };
        grid = grid.child(
            el().w_full().py(40.0).center().child(
                text(empty_msg)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text_muted()),
            ),
        );
    }

    let cols = if !narrow {
        3
    } else if s.viewport[0] >= 480.0 {
        2
    } else {
        1
    };
    let mut iter = cards.into_iter();

    loop {
        let mut r = row().w_full().gap(8.0);
        let mut count = 0;

        for _ in 0..cols {
            if let Some(c) = iter.next() {
                r = r.child(c);
                count += 1;
            }
        }

        if count == 0 {
            break;
        }

        for _ in count..cols {
            r = r.child(el().grow(1.0).min_w(0.0));
        }

        grid = grid.child(r);
    }

    let search_bar = row()
        .w(0.0)
        .grow(1.0)
        .max_w(240.0)
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
        .child(
            text_input(&s.picker_search, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(tr("effects.searchEffects"))
                .placeholder(tr("common.searchEffects"), theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .autofocus()
                .on_edit(|s: &mut AppState| &mut s.picker_search)
                .on_submit(|s: &mut AppState, _tx| {
                    pick_first_effect_picker_item(s);
                }),
        );

    let panel_w = (s.viewport[0] - 80.0).clamp(560.0, 860.0);
    let panel_h = (s.viewport[1] - 110.0).clamp(360.0, 560.0);

    // Beside the title a phone leaves no room to read what is typed.
    let (head_search, own_search) = if narrow {
        (None, Some(row().w_full().child(search_bar.max_w(f32::INFINITY))))
    } else {
        (Some(search_bar), None)
    };
    let modal = col()
        .key("fxp/modal")
        .w(s.fit_w(panel_w))
        .h(s.fit_h(panel_h))
        .padding(16.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(text(heading).font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .children(head_search)
                .child(skinned_button(
                    "fxp/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    14.0,
                    false,
                    |s| s.effect_picker = None,
                )),
        )
        .children(own_search)
        .child(if narrow {
            let strip = tab_strip("fxp/cats", format!("fxp/cat/{}", s.picker_category), cats);
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(strip)
                .child(el().w_full().h(1.0).fill(theme.modal_border()))
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(grid),
                )
        } else {
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(12.0)
                .child(
                    col()
                        .w(166.0)
                        .h_full()
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(col().w(160.0).gap(3.0).children(cats)),
                )
                .child(el().w(1.0).h_full().fill(theme.modal_border()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .child(grid),
                )
        });

    el().key("fxp/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.effect_picker = None)
        .child(modal)
}

/// Multi-Rig Mixer tab strip shown when >=2 presets are active (`signalPath/mixer.ts`).
fn build_multi_rig_tabs(s: &AppState, theme: &Theme) -> Option<El> {
    let ids = &s.client.ext.mixer.active_preset_ids;

    if ids.len() < 2 {
        return None;
    }

    let mut tabs = row()
        .w_full()
        .h(28.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .fill(set_alpha(theme.bg(), 0.55));

    for pid in ids {
        let active = !s.chain_mixer_view && s.client.active_preset_id == *pid;
        let name = s
            .client
            .find_preset_summary(pid)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| pid.clone());
        let slot = s.client.ext.mixer.slots.get(pid);
        let muted = slot.is_some_and(|x| x.muted);
        let solo = slot.is_some_and(|x| x.solo);
        let pid_focus = pid.clone();
        let pid_rm = pid.clone();

        let mut tab = row()
            .key(format!("mr/tab/{pid}"))
            .h(22.0)
            .px(8.0)
            .gap(5.0)
            .center_y()
            .radius(5.0)
            .fill(if active { theme.accent_tint() } else { theme.elevated() })
            .border(1.0, if active { theme.accent() } else { theme.border() })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.chain_mixer_view = false;
                s.proto.focus_mixer_preset(&pid_focus);
            })
            .child(
                text(name)
                    .font(theme.ui_font(10.5, 600.0))
                    .color(if active { theme.accent() } else { theme.text() })
                    .truncate()
                    .max_w(130.0),
            );

        if let Some(slot) = slot {
            if slot.input_source == "input1" || slot.input_source == "input2" {
                let badge = if slot.input_source == "input1" {
                    tr("common.in1")
                } else {
                    tr("common.in2")
                };
                tab = tab.child(text(badge).font(theme.ui_font(8.5, 700.0)).color(theme.accent()));
            }
        }

        if muted {
            tab = tab.child(text("M").font(theme.ui_font(8.5, 700.0)).color(theme.error()));
        }

        if solo {
            tab = tab.child(text("S").font(theme.ui_font(8.5, 700.0)).color(theme.warning()));
        }

        tab = tab.child(
            el().size(14.0, 14.0)
                .center()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.proto.remove_active_preset_from_mixer(&pid_rm))
                .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_muted())),
        );
        tabs = tabs.child(tab);
    }

    tabs = tabs.child(skinned_button(
        "mr/mix-tab",
        theme,
        &s.assets,
        if s.chain_mixer_view {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        },
        None,
        Some(tr("common.mix")),
        None,
        22.0,
        10.5,
        false,
        |s| s.chain_mixer_view = !s.chain_mixer_view,
    ));

    Some(tabs)
}

/// Inline Multi-Rig Mixer strips (`signalPath/mixer.ts`): per-rig Mix/Pan/Mute/Solo/Input + Master Out.
fn build_multi_rig_mixer_view(s: &AppState, theme: &Theme) -> El {
    let mut strips = row().w_full().h_full().px(14.0).py(8.0).gap(12.0).center_y().scroll_x();
    // Match WebView signalPath/mixer.ts: sort active rig strips alphabetically by display name.
    let mut sorted_ids: Vec<(String, String)> = s
        .client
        .ext
        .mixer
        .active_preset_ids
        .iter()
        .map(|pid| {
            let name = s
                .client
                .find_preset_summary(pid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| pid.clone());
            (pid.clone(), name)
        })
        .collect();
    sorted_ids.sort_by(|a, b| compare_names(&a.1, &b.1).then_with(|| a.0.cmp(&b.0)));

    for (pid_owned, name) in sorted_ids {
        let pid = &pid_owned;
        let slot = s
            .client
            .ext
            .mixer
            .slots
            .get(pid)
            .cloned()
            .unwrap_or(crate::model_ext::MixerSlotState {
                preset_id: pid.clone(),
                mix: 1.0,
                pan: 0.0,
                muted: false,
                solo: false,
                input_source: "all".to_string(),
            });
        let pid1 = pid.clone();
        let pid2 = pid.clone();
        let pid3 = pid.clone();
        let pid4 = pid.clone();
        let pid5 = pid.clone();
        let muted = slot.muted;
        let solo = slot.solo;
        let cur_in = slot.input_source.clone();

        strips = strips.child(
            col()
                .key(format!("mr/strip/{pid}"))
                .w(156.0)
                .padding(10.0)
                .gap(8.0)
                .items_center()
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(name)
                        .font(theme.ui_font(11.0, 700.0))
                        .color(theme.text())
                        .truncate()
                        .max_w(136.0),
                )
                .child(
                    row()
                        .gap(10.0)
                        .child(rotary_knob_editable(
                            s,
                            &format!("mr/mix/{pid}"),
                            theme,
                            30.0,
                            slot.mix.clamp(0.0, 1.0) as f32,
                            1.0,
                            tr_upper("common.mix"),
                            &format!("{:.0}%", slot.mix.clamp(0.0, 1.0) * 100.0),
                            format!("{:.0}", slot.mix.clamp(0.0, 1.0) * 100.0),
                            None,
                            move |s, norm| {
                                let v = (norm as f64).clamp(0.0, 1.0);
                                s.client.ext.mixer.slots.entry(pid1.clone()).or_default().mix = v;
                                s.proto.send("setPresetMix", json!({ "presetId": pid1, "value": v }));
                            },
                            {
                                let pid1b = pid.clone();
                                move |s, v| {
                                    let m = (v / 100.0).clamp(0.0, 1.0);
                                    s.client.ext.mixer.slots.entry(pid1b.clone()).or_default().mix = m;
                                    s.proto.send("setPresetMix", json!({ "presetId": pid1b, "value": m }));
                                }
                            },
                        ))
                        .child(rotary_knob_editable(
                            s,
                            &format!("mr/pan/{pid}"),
                            theme,
                            30.0,
                            ((slot.pan + 1.0) * 0.5).clamp(0.0, 1.0) as f32,
                            0.5,
                            tr_upper("common.pan"),
                            &crate::model::format_pan(slot.pan),
                            format!("{:.0}", slot.pan * 100.0),
                            None,
                            move |s, norm| {
                                let v = ((norm as f64) * 2.0 - 1.0).clamp(-1.0, 1.0);
                                s.client.ext.mixer.slots.entry(pid2.clone()).or_default().pan = v;
                                s.proto.send("setPresetPan", json!({ "presetId": pid2, "value": v }));
                            },
                            {
                                let pid2b = pid.clone();
                                move |s, v| {
                                    let p = (v / 100.0).clamp(-1.0, 1.0);
                                    s.client.ext.mixer.slots.entry(pid2b.clone()).or_default().pan = p;
                                    s.proto.send("setPresetPan", json!({ "presetId": pid2b, "value": p }));
                                }
                            },
                        )),
                )
                .child(
                    row()
                        .gap(4.0)
                        .child(skinned_button(
                            &format!("mr/m/{pid}"),
                            theme,
                            &s.assets,
                            if muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
                            None,
                            Some("M"),
                            Some(24.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                let next = !muted;
                                s.client.ext.mixer.slots.entry(pid3.clone()).or_default().muted = next;
                                s.proto.send("setPresetMute", json!({ "presetId": pid3, "mute": next }));
                            },
                        ))
                        .child(skinned_button(
                            &format!("mr/s/{pid}"),
                            theme,
                            &s.assets,
                            if solo { ButtonLook::Active } else { ButtonLook::Tool },
                            None,
                            Some("S"),
                            Some(24.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                let next = !solo;
                                s.client.ext.mixer.slots.entry(pid4.clone()).or_default().solo = next;
                                s.proto.send("setPresetSolo", json!({ "presetId": pid4, "solo": next }));
                            },
                        ))
                        .child({
                            let in_opts = [
                                ("all", tr("common.all")),
                                ("input1", tr("common.in1")),
                                ("input2", tr("common.in2")),
                            ];
                            let cur_lbl = in_opts
                                .iter()
                                .find(|(v, _)| *v == cur_in.as_str())
                                .map(|(_, l)| *l)
                                .unwrap_or(tr("common.all"));
                            dropdown(
                                &format!("mr/in/{pid}"),
                                s,
                                theme,
                                cur_lbl,
                                Some(64.0),
                                22.0,
                                in_opts
                                    .iter()
                                    .map(|(v, l)| DropdownItem::new(*l, *v == cur_in.as_str()))
                                    .collect(),
                                move |s, idx| {
                                    let next = in_opts.get(idx).map(|(v, _)| *v).unwrap_or("all");
                                    s.client.ext.mixer.slots.entry(pid5.clone()).or_default().input_source =
                                        next.to_string();
                                    s.proto
                                        .send("setPresetInputSource", json!({ "presetId": pid5, "inputSource": next }));
                                },
                            )
                        }),
                ),
        );
    }

    // Master strip (with exact 0.0 dB default reset + Save Multi-Rig action)
    strips = strips.child(
        col()
            .w(148.0)
            .padding(10.0)
            .gap(8.0)
            .items_center()
            .radius(8.0)
            .fill(theme.elevated())
            .border(1.0, theme.accent())
            .child(
                text(tr_upper("common.master"))
                    .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                    .color(theme.accent()),
            )
            .child(rotary_knob_editable(
                s,
                "mr/master",
                theme,
                34.0,
                ((s.client.ext.mixer.mix_gain_db + 24.0) / 36.0).clamp(0.0, 1.0) as f32,
                24.0 / 36.0,
                tr("common.out"),
                &format!("{:+.1}dB", s.client.ext.mixer.mix_gain_db),
                format!("{:.1}", s.client.ext.mixer.mix_gain_db),
                None,
                |s, norm| {
                    let db = (norm as f64) * 36.0 - 24.0;
                    s.client.ext.mixer.mix_gain_db = db;
                    s.proto.send("setMixGain", json!({ "gainDb": db }));
                },
                |s, v| {
                    let db = v.clamp(-24.0, 12.0);
                    s.client.ext.mixer.mix_gain_db = db;
                    s.proto.send("setMixGain", json!({ "gainDb": db }));
                },
            ))
            .child(skinned_button(
                "mr/save-mix",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-save"),
                Some(tr("common.saveMix")),
                None,
                22.0,
                9.5,
                false,
                |s| {
                    let cur_id = s.client.ext.mixer.active_composite_preset_id.clone();

                    if !cur_id.is_empty() {
                        if let Some((_, cname)) = s
                            .client
                            .ext
                            .mixer
                            .composite_presets
                            .iter()
                            .find(|(id, _)| id == &cur_id)
                        {
                            let name = cname.clone();
                            s.proto.save_composite_preset_with_id(&name, "", &cur_id);
                            return;
                        }
                    }

                    s.preset_chooser_open = true;
                    s.preset_chooser_tab = 1;
                },
            ))
            .child(if !s.client.ext.mixer.active_composite_preset_id.is_empty() {
                let del_id = s.client.ext.mixer.active_composite_preset_id.clone();
                let del_name = s
                    .client
                    .ext
                    .mixer
                    .composite_presets
                    .iter()
                    .find(|(id, _)| id == &del_id)
                    .map(|(_, name)| name.clone())
                    .unwrap_or_else(|| tr("common.preset").to_string());
                skinned_button(
                    "mr/del-mix",
                    theme,
                    &s.assets,
                    ButtonLook::Danger,
                    Some("ui-trash"),
                    None,
                    Some(22.0),
                    22.0,
                    10.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("effects.deleteMultiRigMix"),
                            tr_args("effects.deleteFromMultiRigMixes", &[("delName", &del_name)]),
                            tr("common.delete"),
                            crate::app_state::ConfirmAction::DeleteMultiRigPreset(del_id.clone()),
                        );
                    },
                )
            } else {
                el()
            }),
    );

    col()
        .key("mr/mixer-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .child(strips)
}

#[cfg(test)]
mod bypass_flick_tests {
    use super::is_bypass_flick;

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

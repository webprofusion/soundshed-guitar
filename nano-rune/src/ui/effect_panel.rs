use crate::app_state::AppState;
use crate::i18n::{tr, tr_upper};
use crate::layouts::{EffectLayout, node_blend_id, resolve_layout_for_node};
use crate::model::*;
use crate::theme::{Backdrop, Theme, apply_control_box, argb, backdrop_layers, set_alpha};
use crate::ui::custom_effects;
use crate::ui::effect_header::{back_to_chain, build_effect_header, is_boundary};
use crate::ui::eq_panel;
use crate::ui::layout_switch::stored_rules;
use crate::ui::layout_view;
use crate::ui::node_resources::build_resource_slots;
use crate::ui::param_groups::{build_parameter_groups, has_tabs};
use crate::ui::plots;
use crate::ui::scroll_bar::ScrollBar;
use crate::ui::splitter_controls::build_splitter_controls;
use crate::ui::stage_zoom::measure_content;
use crate::ui::widgets::dressed;
use rune::{Color, Cursor, El, GridTrack, Pixels, SurfaceFit, Tx, col, el, row, text};
use std::borrow::Cow;

pub use crate::ui::effect_presets::build_effect_presets_overlay;
pub use crate::ui::enum_picker::build_enum_menu_overlay;
pub use crate::ui::resource_picker::build_resource_picker_overlay;

/// Full Effect Editor stage (`.default-effect-shell` + optional Studio 1973 walnut cheeks + equipment artwork + resource slots + Main/Advanced tabs + plots + grouped skinned controls).
/// What the effect panel's controls open, the one opened last on top.
pub fn panel_overlays(s: &AppState, theme: &Theme) -> Vec<El> {
    // In a small window it is a page (`DialogPage`).
    let picker = s.is_wide() && s.resource_picker.is_some();
    [
        picker.then(|| build_resource_picker_overlay(s, theme)),
        s.effect_presets_menu_open
            .then(|| build_effect_presets_overlay(s, theme)),
        crate::ui::presets::build_menu_overlay(s, theme),
        s.context_menu
            .is_some()
            .then(|| crate::ui::chain::build_node_context_menu_overlay(s, theme)),
        s.midi_learn_menu
            .is_some()
            .then(|| crate::ui::tools_modals::build_midi_learn_menu_overlay(s, theme)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn build_effect_stage(s: &AppState, theme: &Theme, wide: bool) -> El {
    let stage_inner = build_effect_shell(s, theme, wide);

    let scroll = col()
        .key(format!("fx-stage/scroll/{}", s.selected_node_id))
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll_with_bar(theme)
        .items_center()
        .px(12.0)
        .py(8.0)
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            let bottom = r[1] + r[3];

            if (s.layout_fit.stage_bottom - bottom).abs() < 0.5 {
                tx.live_only();
            } else {
                s.layout_fit.stage_bottom = bottom;
            }
        })
        .child(measure_content(s, stage_inner, 16.0));

    // Custom Effect Panel Background image + theme-aware veil (`ui.visualizerBackground.image` & `.fade`)
    if !s.client.ext.visualizer_bg_image.is_empty() {
        let img_path = &s.client.ext.visualizer_bg_image;

        if let Some(px) = s
            .assets
            .ui_background_image(img_path, &s.client.ext.app_info.data_folder, &s.proto, 2560.0)
        {
            let fade = s.client.ext.visualizer_bg_fade.clamp(0.0, 0.90) as f32;
            let veil = if theme.id() == "light" {
                set_alpha(Color::WHITE, fade)
            } else {
                set_alpha(Color::BLACK, fade)
            };
            let bg_layer = el()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .pixels_fit(&px, SurfaceFit::Fill);
            let veil_layer = el().absolute(0.0, 0.0).w_full().h_full().fill(veil);
            return el()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .fill(theme.bg())
                .child(bg_layer)
                .child(veil_layer)
                .child(scroll);
        }
    }

    dressed(theme, &s.assets, theme.bg(), &theme.skin.backdrops.stage, 0.0, scroll)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
}

fn build_effect_shell(s: &AppState, theme: &Theme, wide: bool) -> El {
    let note = |key: &str| {
        col()
            .w(500.0)
            .py(48.0)
            .gap(16.0)
            .center()
            .children(back_to_chain(s, theme))
            .child(text(tr(key)).font(theme.ui_font(13.0, 500.0)).color(theme.text_muted()))
    };
    let Some(preset) = &s.client.active_preset else {
        return note("setlist.noPresetLoaded");
    };

    let node_id = &s.selected_node_id;

    let boundary = match node_id.as_str() {
        INPUT_NODE_ID => Some("input"),
        OUTPUT_NODE_ID => Some("output"),
        _ => None,
    };

    let node = match (preset.graph.find_node(node_id).cloned(), boundary) {
        (Some(node), _) => node,
        // A chain need not list its ends.
        (None, Some(node_type)) => GraphNode {
            id: node_id.clone(),
            node_type: node_type.to_string(),
            enabled: true,
            ..Default::default()
        },
        (None, None) => return note("effects.selectAnEffectInThe"),
    };

    let node = &node;
    let info = &match boundary {
        Some(node_type) => s.client.boundary_effect_info(node_type),
        None => s
            .client
            .node_effect_info(node)
            .map(Cow::into_owned)
            .unwrap_or_else(|| EffectTypeInfo {
                effect_type: node.node_type.clone(),
                name: s.client.node_display_name(node),
                category: "utility".to_string(),
                ..Default::default()
            }),
    };

    // Check once if a custom effect layout is active for this node (shared by header and body).
    let pref_rules = stored_rules(s);
    let active_layout = resolve_layout_for_node(&s.client, &pref_rules, node, &s.client.active_preset_id);

    let has_cheeks = theme.skin.cheek_width > 0.5;
    let cheeks_w = if has_cheeks { theme.skin.cheek_width * 2.0 } else { 0.0 };
    let shell_max_w = shell_max_width(s, active_layout.map(|e| &e.layout));
    let room = stage_width(s, wide) - cheeks_w;
    let art = active_layout
        .is_none()
        .then(|| equipment_picture(s, node, info))
        .flatten();
    let art_beside = wide && room >= 860.0;
    let header_thumb = (!art_beside).then(|| art.clone()).flatten();
    let header = build_effect_header(s, node, info, active_layout, header_thumb, theme);
    let narrow = s.viewport[0] < 480.0;
    let (pad_x, section_pad) = (if narrow { 10.0 } else { 14.0 }, section_padding(s, info));

    let body = if let Some(entry) = active_layout {
        let avail = (room.min(shell_max_w) - (pad_x + section_pad) * 2.0).max(160.0);
        build_body(s, node, info, Some((&entry.layout, avail)), theme).items_center()
    } else {
        let main = build_body(s, node, info, None, theme);

        match art.filter(|_| art_beside) {
            Some(px) => {
                let art_w = if room >= 1040.0 { 300.0 } else { 220.0 };
                // Tracks, not a grown child: that one would not count towards the panel's width. They
                // may be narrower than their content, so that a long name is cut.
                el().w_full()
                    .grid_columns(&[GridTrack::fixed(art_w), GridTrack::new(0.0, 1.0)])
                    .gap(16.0)
                    .child(equipment_column(&px, art_w, theme))
                    .child(main)
            }
            None => main.w_full(),
        }
    };

    let shell_radius = if has_cheeks {
        0.0
    } else if theme.skin.shell.radius > 0.0 {
        theme.skin.shell.radius
    } else {
        theme.corner(10.0)
    };

    let mut panel = col()
        .key(format!("effect-shell/{}", node.id))
        .min_w(0.0)
        .px(pad_x)
        .pt(8.0)
        .pb(10.0)
        .gap(if narrow { 8.0 } else { 10.0 });

    panel = apply_control_box(panel, &theme.skin.shell, Some(shell_radius));

    for layer in backdrop_layers(&theme.skin.backdrops.shell, shell_radius, |rel| s.assets.image(rel)) {
        panel = panel.child(layer);
    }

    panel = panel.child(header).child(body);

    // As wide as what is in it, but at least half the stage.
    let sides = GridTrack::fixed(theme.skin.cheek_width);
    let columns = [sides, GridTrack::new(0.0, 1.0), sides];
    let mut outer = el()
        .grid_columns(if has_cheeks { &columns } else { &columns[1..2] })
        .max_w((shell_max_w + cheeks_w).min(room + cheeks_w));

    outer = match fixed_shell_width(node, active_layout.map(|e| &e.layout)) {
        Some(w) => outer.w((w + cheeks_w).min(room + cheeks_w)),
        None if wide => outer.min_w((room + cheeks_w) * 0.5),
        // The compact panel is flush with the sides of its stage.
        None => outer.w_full(),
    };

    if !has_cheeks {
        return outer.child(panel);
    }

    // Walnut or metal at both sides, for a theme that has it.
    let cw = theme.skin.cheek_width;
    let cr = theme.skin.cheek_radius.max(8.0);
    let cheek = |backdrop: &Backdrop, corners: [f32; 4]| {
        el().w(cw)
            .min_w(cw)
            .fill(argb(backdrop.colour))
            .corners(corners)
            .clip_rounded(cr)
            .children(backdrop_layers(backdrop, 0.0, |rel| s.assets.image(rel)))
    };
    outer
        .child(cheek(&theme.skin.backdrops.cheek_left, [cr, 0.0, 0.0, cr]))
        .child(panel)
        .child(cheek(&theme.skin.backdrops.cheek_right, [0.0, cr, cr, 0.0]))
}

/// The width there is for the panel: the stage's, less its padding.
fn stage_width(s: &AppState, wide: bool) -> f32 {
    if wide || s.is_portrait_stack() {
        s.viewport[0] / s.panel_zoom() - 24.0
    } else {
        // The tabs stand beside the stage.
        s.viewport[0] - 84.0
    }
}

/// The width of a panel that is not as wide as its content: the cabinet's cards go side by side
/// (`ir-ab.css`), a layout that may grow past its own size needs the room to, and an EQ showing one
/// band's knobs keeps the curve as wide as four bands' would, its handles where they are.
fn fixed_shell_width(node: &GraphNode, layout: Option<&EffectLayout>) -> Option<f32> {
    match layout {
        Some(l) if grows(l) => Some(f32::INFINITY),
        Some(_) => None,
        None if node.effect_kind() == EffectKind::IrCab => Some(1120.0),
        None => eq_panel::node_band_count(node)
            .filter(|&count| count > 4)
            .map(|_| 1240.0),
    }
}

fn grows(layout: &EffectLayout) -> bool {
    layout.scaling.mode != "fixed" && layout.scaling.max_scale > 1.0
}

/// The picture of the gear beside the controls: the capture's own, or the effect type's.
fn equipment_picture(s: &AppState, node: &GraphNode, info: &EffectTypeInfo) -> Option<Pixels> {
    // The cabinet's cards each have their cab's picture, and a blend is several amps.
    if node.effect_kind() == EffectKind::IrCab || !node_blend_id(node).is_empty() || is_boundary(node) {
        return None;
    }

    node.resource_at(0)
        .and_then(|r| s.client.find_library_resource(&r.resource_type, &r.resource_id))
        .filter(|lib| !lib.image_url.is_empty())
        .and_then(|lib| s.assets.remote_image(&lib.image_url, 640.0))
        .or_else(|| {
            s.assets
                .presentation
                .equipment_image(&node.node_type, &info.category)
                .and_then(|rel| s.assets.image_sized(&rel, 640.0, 1.5))
        })
}

/// The gear's picture as tall as the controls beside it, filling the box from its top.
fn equipment_column(px: &Pixels, w: f32, theme: &Theme) -> El {
    let radius = if theme.skin.art.radius > 0.0 {
        theme.skin.art.radius
    } else {
        theme.corner(8.0)
    };
    let (iw, ih) = px.size();
    let own_h = w * ih as f32 / (iw as f32).max(1.0);
    let frame = el().w(w).min_w(w).min_h(200.0).max_h(620.0).clip_rounded(radius).child(
        el().absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .min_h(own_h)
            .pixels_fit(px, SurfaceFit::Fill),
    );
    apply_control_box(frame, &theme.skin.art, Some(radius))
}

fn section_padding(s: &AppState, info: &EffectTypeInfo) -> f32 {
    if !s.is_wide() {
        8.0
    } else if info.resource_type == "nam" {
        16.0
    } else {
        18.0
    }
}

/// The card around the tabs and the controls (`.default-effect-section`).
fn section_card(s: &AppState, info: &EffectTypeInfo, theme: &Theme) -> El {
    let skin = &theme.skin.section;
    let gap = if s.is_phone() { 8.0 } else { 14.0 };
    let card = col().min_w(0.0).padding(section_padding(s, info)).gap(gap);
    apply_control_box(card, skin, Some(theme.corner(skin.radius)))
}

/// Everything under the header, in the WebView's order (`panel.ts` shellMainContent): the slots,
/// what is special to the effect, and the card with its tabs and controls. A custom layout, with
/// the width it has, takes the place of the controls or is their backdrop.
fn build_body(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    layout: Option<(&EffectLayout, f32)>,
    theme: &Theme,
) -> El {
    let kind = node.effect_kind();
    let is_ir_cab = kind == EffectKind::IrCab;
    let own_controls = layout.is_some_and(|(l, _)| !l.use_default_controls);
    let slot_in_card = info.resource_type == "nam" && !own_controls;
    let slot_placed = layout.is_some_and(|(l, _)| layout_view::layout_places_resource(l));
    // The cabinet's side by side panel is its slots and their controls, which a layout that places
    // its own controls takes the place of.
    let ab_panel = is_ir_cab && !own_controls;
    let slot_elsewhere = ab_panel
        || slot_placed
        || kind == EffectKind::PluginHost
        || !node_blend_id(node).is_empty()
        // A model is chosen on the backdrop itself, with the rest of the standard controls.
        || (slot_in_card && layout.is_some());
    let slots = (!slot_elsewhere)
        .then(|| build_resource_slots(s, node, info, layout.is_some(), theme))
        .flatten();
    let special = custom_effects::build_custom_effect_section(s, node, info, theme);
    let panel = special.panel.filter(|_| !is_ir_cab || ab_panel);
    let mut main = col()
        .min_w(0.0)
        .gap(14.0)
        .children(custom_effects::full_rig_note(s, node, theme));
    let mut card = section_card(s, info, theme);
    // A phone on its side has no height for the tabs on a line of their own.
    let with_slot = slot_in_card && slots.is_some() && s.is_phone() && !s.is_narrow() && layout.is_none();
    let tabs_with_slot = with_slot && !special.replaces_params && has_tabs(info);

    if tabs_with_slot {
        card = card.child(
            row()
                .w_full()
                .gap(16.0)
                .center_y()
                .children(slots.map(|slots| slots.w(0.0).grow(1.0).min_w(0.0)))
                .child(main_advanced(s, theme)),
        );
    } else if slot_in_card {
        card = card.children(slots);
    } else {
        main = main.children(slots);
    }

    if special.in_card && !own_controls {
        card = card.children(panel);
    } else {
        main = main.children(panel);
    }

    if !is_ir_cab {
        // A layout places every band's controls itself, so there is no band to pick.
        let picked = eq_panel::picked_node_band(s, node).filter(|_| layout.is_none());
        main = main
            .children(plots::build_effect_visualisation(s, node, info, theme))
            .children(
                picked
                    .zip(eq_panel::node_band_count(node))
                    .map(|(band, count)| eq_panel::build_band_strip(theme, &node.id, count, band)),
            );
    }

    if is_splitter_type(&node.node_type) {
        main = main.child(build_splitter_controls(s, node, theme));
    }

    if let Some((layout, avail_w)) = layout {
        card = card.child(layout_view::build_custom_layout_view(
            s, node, info, layout, avail_w, theme,
        ));
    } else if special.replaces_params {
        return main;
    } else {
        if has_tabs(info) && !tabs_with_slot {
            card = card.child(build_main_advanced_tabs(s, theme));
        }

        card = card.child(build_parameter_groups(s, node, info, theme));
    }

    main.child(card.children(custom_effects::build_after_params(s, node, info, own_controls, theme)))
}

/// How wide the panel may be. A custom layout wider than the usual limit makes it as wide as the
/// layout, and one that may grow past its own size gets all the room there is.
fn shell_max_width(s: &AppState, layout: Option<&EffectLayout>) -> f32 {
    let widest = layout.map_or(1240.0, |l| {
        if grows(l) {
            f32::INFINITY
        } else {
            (l.width + 64.0).max(1240.0)
        }
    });
    (s.viewport[0] / s.panel_zoom() - 24.0).clamp(280.0, widest)
}

pub(crate) fn build_main_advanced_tabs(s: &AppState, theme: &Theme) -> El {
    let rule = theme.skin.tabs.rule;
    col()
        .w_full()
        .child(main_advanced(s, theme))
        .child(el().w_full().h(1.0).fill(argb(rule)))
}

/// Main and Advanced, without the line under them.
fn main_advanced(s: &AppState, theme: &Theme) -> El {
    let ts = &theme.skin.tabs;
    let tab = |label: &'static str, active: bool, adv: bool| {
        let ct = if active { &ts.active } else { &ts.text };
        col()
            .key(format!("eff-tab/{label}"))
            .pb(6.0)
            .px(4.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.effect_tab_advanced = adv)
            .child(text(label).font(theme.control_text_style(ct)).color(argb(ct.colour)))
            .child(el().w_full().h(ts.line_width.max(2.0)).mt(4.0).fill(if active {
                argb(ts.line)
            } else {
                Color::TRANSPARENT
            }))
    };

    row()
        .gap(16.0)
        .child(tab(tr_upper("common.main"), !s.effect_tab_advanced, false))
        .child(tab(tr_upper("common.advanced"), s.effect_tab_advanced, true))
}

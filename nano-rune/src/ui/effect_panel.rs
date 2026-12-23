use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layouts::{EffectLayout, available_layouts_for_node, resolve_layout_for_node};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb, backdrop_layers, node_class_accent, set_alpha};
use crate::ui::custom_effects;
use crate::ui::layout_switch::{layout_switch, stored_rules};
use crate::ui::layout_view;
use crate::ui::node_resources::build_resource_slots;
use crate::ui::param_groups::build_parameter_groups;
use crate::ui::plots;
use crate::ui::widgets::{
    ButtonLook, dressed, dropdown, icon_el, param_knob, skinned_button, toggle_switch, with_midi_learn,
};
use rune::{
    Color, Cursor, El, LineCap, ScrollSpec, SurfaceFit, Tx, canvas_live, col, el, row, spacer, text, text_input,
};
use serde_json::json;

/// Full Effect Editor stage (`.default-effect-shell` + optional Studio 1973 walnut cheeks + equipment artwork + resource slots + Main/Advanced tabs + plots + grouped skinned controls).
pub fn build_effect_stage(s: &AppState, theme: &Theme, wide: bool) -> El {
    let stage_inner = build_effect_shell(s, theme, wide);

    let scroll = col()
        .key(format!("fx-stage/scroll/{}", s.selected_node_id))
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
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
        .child(stage_inner);

    // Custom Effect Panel Background image + theme-aware veil (`ui.visualizerBackground.image` & `.fade`)
    if !s.client.ext.visualizer_bg_image.is_empty() {
        let img_path = &s.client.ext.visualizer_bg_image;

        if let Some(px) = s
            .assets
            .ui_background_image(img_path, &s.client.ext.app_info.data_folder, &s.proto, 1200.0)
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
    let Some(preset) = &s.client.active_preset else {
        return col().w(500.0).py(48.0).center().child(
            text(tr("setlist.noPresetLoaded"))
                .font(theme.ui_font(13.0, 500.0))
                .color(theme.text_muted()),
        );
    };

    let node_id = &s.selected_node_id;
    let is_input = node_id == INPUT_NODE_ID;
    let is_output = node_id == OUTPUT_NODE_ID;

    if is_input || is_output {
        return build_boundary_editor(s, theme, is_input);
    }

    let Some(node) = preset.graph.find_node(node_id) else {
        return col().w(500.0).py(48.0).center().child(
            text(tr("effects.selectAnEffectInThe"))
                .font(theme.ui_font(13.0, 500.0))
                .color(theme.text_muted()),
        );
    };

    let info_owned = s
        .client
        .find_effect_type(&node.node_type)
        .cloned()
        .unwrap_or_else(|| EffectTypeInfo {
            effect_type: node.node_type.clone(),
            name: s.client.node_display_name(node),
            category: "utility".to_string(),
            ..Default::default()
        });
    let info = &info_owned;

    let cat_label = if info.category.trim().is_empty() {
        s.assets.presentation.alias_category(&info.category)
    } else {
        info.category.clone()
    };
    let node_class = s.assets.presentation.node_class(&info.category);
    let accent = node_class_accent(node_class);

    // Check once if a custom effect layout is active for this node (shared by header and body).
    let pref_rules = stored_rules(s);
    let active_layout = resolve_layout_for_node(&s.client, &pref_rules, node, &s.client.active_preset_id);

    // Equipment artwork: full left sidebar on wide/tall viewports, compact thumbnail beside title on tighter viewports (A7-34).
    let stage_w = if wide {
        s.viewport[0] - 28.0
    } else if s.is_portrait_stack() {
        s.viewport[0] - 24.0
    } else {
        // The tabs stand beside the stage.
        s.viewport[0] - 84.0
    };
    let is_ir_cab = node.node_type.eq_ignore_ascii_case(GUID_IR_CAB);
    let is_blend_node = node.config.get("blendId").is_some_and(|b| !b.trim().is_empty());
    let sidebar_art_fits = wide && stage_w >= 860.0 && s.viewport[1] >= 700.0;
    let equip_px = if active_layout.is_none() && !is_ir_cab && !is_blend_node {
        let capture_px = node
            .resource_at(0)
            .and_then(|r| s.client.find_library_resource(&r.resource_type, &r.resource_id))
            .filter(|lib| !lib.image_url.is_empty())
            .and_then(|lib| s.assets.remote_image(&lib.image_url, 320.0));
        capture_px.or_else(|| {
            s.assets
                .presentation
                .equipment_image(&node.node_type, &info.category)
                .and_then(|rel| s.assets.image_sized(&rel, 280.0, 1.5))
        })
    } else {
        None
    };
    let header_thumb = (!sidebar_art_fits).then(|| equip_px.clone()).flatten();

    // Header bar (matching nq-ref-dark.png!)
    let header = build_effect_header(s, node, info, &cat_label, accent, active_layout, header_thumb, theme);

    let has_custom_res_ui = is_ir_cab
        || is_blend_node
        || node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PLUGIN_HOST)
        || node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_WASM_HOST);
    let has_main = info.parameters.iter().any(|p| !p.advanced);
    let has_advanced = info.parameters.iter().any(|p| p.advanced);

    let body = if let Some(entry) = active_layout {
        let padding = if s.viewport[0] < 480.0 { 20.0 } else { 28.0 };
        let shell_w = stage_w - theme.skin.cheek_width * 2.0;
        let avail = (shell_w.min(shell_max_width(s, Some(&entry.layout))) - padding).max(160.0);
        build_layout_body(s, node, info, &entry.layout, avail, theme)
    } else {
        let sidebar_art = if sidebar_art_fits { equip_px } else { None };
        let show_art = sidebar_art.is_some();

        // Right controls column
        let mut controls_col = col().grow(1.0).min_w(0.0).gap(12.0);

        if !has_custom_res_ui && let Some(res_section) = build_resource_slots(s, node, info, theme) {
            controls_col = controls_col.child(res_section);
        }

        let (custom_panel, replace_params) = custom_effects::build_custom_effect_section(s, node, info, false, theme);
        let viz_panel = plots::build_effect_visualisation(s, node, info, theme);
        let is_simple_cab = node.node_type.eq_ignore_ascii_case(GUID_SIMPLE_CAB);
        let is_gate_node = node
            .node_type
            .eq_ignore_ascii_case(crate::model_ext::GUID_DYNAMICS_GATE)
            || node
                .node_type
                .eq_ignore_ascii_case(crate::model_ext::GUID_MULTIBAND_GATE);

        if is_ir_cab {
            if let Some(cp) = custom_panel {
                controls_col = controls_col.child(cp);
            }

            if !replace_params && has_main && has_advanced {
                controls_col = controls_col.child(build_main_advanced_tabs(s, theme));
            }

            if !replace_params {
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, theme));
            }

            if let Some(post) = custom_effects::build_ir_cab_post_params(s, node, theme) {
                controls_col = controls_col.child(post);
            }
        } else if is_simple_cab {
            if let Some(viz) = viz_panel {
                controls_col = controls_col.child(viz);
            }

            if let Some(cp) = custom_panel {
                controls_col = controls_col.child(cp);
            }

            if !replace_params && has_main && has_advanced {
                controls_col = controls_col.child(build_main_advanced_tabs(s, theme));
            }

            if !replace_params {
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, theme));
            }
        } else if is_gate_node || node.effect_kind() == EffectKind::Spatial3d {
            if let Some(cp) = custom_panel {
                controls_col = controls_col.child(cp);
            }

            if !replace_params && has_main && has_advanced {
                controls_col = controls_col.child(build_main_advanced_tabs(s, theme));
            }

            if let Some(viz) = viz_panel {
                controls_col = controls_col.child(viz);
            }

            if !replace_params {
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, theme));
            }
        } else {
            if !replace_params && has_main && has_advanced {
                controls_col = controls_col.child(build_main_advanced_tabs(s, theme));
            }

            if let Some(viz) = viz_panel {
                controls_col = controls_col.child(viz);
            }

            if let Some(cp) = custom_panel {
                controls_col = controls_col.child(cp);
            }

            if is_splitter_type(&node.node_type) {
                controls_col = controls_col.child(build_splitter_controls(s, node, theme));
            }

            if !replace_params {
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, theme));
            }
        }

        if show_art {
            controls_col = controls_col
                .padding(12.0)
                .radius(theme.corner(8.0))
                .fill(set_alpha(theme.text(), 0.025))
                .border(1.0, set_alpha(theme.text(), 0.06));
        }

        if let Some(px) = sidebar_art {
            let art_w = if stage_w >= 1040.0 { 268.0 } else { 220.0 };
            let art_r = if theme.skin.art.radius > 0.0 {
                theme.skin.art.radius
            } else {
                theme.corner(8.0)
            };
            let mut art_frame = el()
                .w(art_w)
                .h(256.0)
                .clip_rounded(art_r)
                .child(el().w(art_w).h(256.0).pixels_fit(&px, SurfaceFit::Fill));
            art_frame = apply_control_box(art_frame, &theme.skin.art, Some(art_r));

            row()
                .w_full()
                .gap(16.0)
                .items_start()
                .child(art_frame)
                .child(controls_col)
        } else {
            controls_col.w_full()
        }
    };

    let has_cheeks = theme.skin.cheek_width > 0.5;
    let shell_radius = if has_cheeks {
        0.0
    } else if theme.skin.shell.radius > 0.0 {
        theme.skin.shell.radius
    } else {
        theme.corner(10.0)
    };

    let narrow_shell = s.viewport[0] < 480.0;
    let shell_max_w = shell_max_width(s, active_layout.map(|e| &e.layout));
    let mut panel = col()
        .key(format!("effect-shell/{}", node.id))
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .max_w(shell_max_w)
        .padding(if narrow_shell { 10.0 } else { 14.0 })
        .gap(if narrow_shell { 10.0 } else { 12.0 });

    panel = apply_control_box(panel, &theme.skin.shell, Some(shell_radius));

    for layer in backdrop_layers(&theme.skin.backdrops.shell, shell_radius, |rel| s.assets.image(rel)) {
        panel = panel.child(layer);
    }

    panel = panel
        .child(header)
        .child(el().w_full().h(1.0).fill(set_alpha(theme.text(), 0.08)));

    if s.effect_dsp_drawer_open {
        panel = panel.child(build_effect_dsp_drawer(s, node, theme));
    }

    panel = panel.child(body);

    // Wrap with walnut/metallic cheeks when the theme defines cheek_width (Studio 1973!)
    if has_cheeks {
        let cw = theme.skin.cheek_width;
        let cr = theme.skin.cheek_radius.max(8.0);
        let mut left_cheek = el()
            .w(cw)
            .fill(argb(theme.skin.backdrops.cheek_left.colour))
            .corners([cr, 0.0, 0.0, cr])
            .clip_rounded(cr);

        for l in backdrop_layers(&theme.skin.backdrops.cheek_left, 0.0, |rel| s.assets.image(rel)) {
            left_cheek = left_cheek.child(l);
        }

        let mut right_cheek = el()
            .w(cw)
            .fill(argb(theme.skin.backdrops.cheek_right.colour))
            .corners([0.0, cr, cr, 0.0])
            .clip_rounded(cr);

        for l in backdrop_layers(&theme.skin.backdrops.cheek_right, 0.0, |rel| s.assets.image(rel)) {
            right_cheek = right_cheek.child(l);
        }

        row()
            .w_full()
            .max_w(shell_max_w + cw * 2.0)
            .items_stretch()
            .child(left_cheek)
            .child(panel)
            .child(right_cheek)
    } else {
        row().w_full().max_w(shell_max_w).child(panel)
    }
}

/// How wide the panel may be. A custom layout wider than the usual limit makes it as wide as the
/// layout, and one that may grow past its own size gets all the room there is.
fn shell_max_width(s: &AppState, layout: Option<&EffectLayout>) -> f32 {
    let widest = layout.map_or(1240.0, |l| {
        if l.scaling.mode != "fixed" && l.scaling.max_scale > 1.0 {
            f32::INFINITY
        } else {
            (l.width + 28.0).max(1240.0)
        }
    });
    (s.viewport[0] - 48.0).clamp(640.0, widest)
}

/// An effect shown in a custom layout: what the layout cannot draw (the model slot, plots, learn
/// buttons, mixer and splitter rows) stays above it, in the WebView's order.
fn build_layout_body(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    layout: &EffectLayout,
    avail_w: f32,
    theme: &Theme,
) -> El {
    let is_ir_cab = node.node_type.eq_ignore_ascii_case(GUID_IR_CAB);
    let backdrop = layout.use_default_controls;
    let (custom_panel, _) = custom_effects::build_custom_effect_section(s, node, info, true, theme);
    let own_slots = matches!(
        node.effect_kind(),
        EffectKind::PluginHost | EffectKind::WasmHost | EffectKind::NamBlend
    );
    // A model is chosen on the backdrop itself, with the rest of the standard controls.
    let slot_on_backdrop = backdrop && info.resource_type == "nam";
    let mut body = col().w_full().gap(12.0);

    if !own_slots
        && !slot_on_backdrop
        && !(is_ir_cab && backdrop)
        && !layout_view::layout_places_resource(layout)
        && let Some(slots) = build_resource_slots(s, node, info, theme)
    {
        body = body.child(slots);
    }

    // The cabinet's side by side panel is its slots and their controls, which a layout that places
    // its own controls takes the place of.
    if !is_ir_cab || backdrop {
        body = body.children(custom_panel);
    }

    if !is_ir_cab {
        body = body.children(plots::build_effect_visualisation(s, node, info, theme));
    }

    if is_splitter_type(&node.node_type) {
        body = body.child(build_splitter_controls(s, node, theme));
    }

    body = body.child(layout_view::build_custom_layout_view(
        s, node, info, layout, avail_w, theme,
    ));

    if is_ir_cab {
        body = body.children(custom_effects::build_ir_cab_post_params(s, node, theme));
    }

    body
}

fn build_boundary_editor(s: &AppState, theme: &Theme, is_input: bool) -> El {
    let nid = if is_input { INPUT_NODE_ID } else { OUTPUT_NODE_ID };
    let title = if is_input {
        tr("common.input")
    } else {
        tr("common.output")
    };
    let subtitle = format!(
        "{} · {}",
        tr_upper("common.utility"),
        if is_input {
            tr_upper("common.input")
        } else {
            tr_upper("common.output")
        }
    );
    let trim = boundary_gain_param();
    let cur_val = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(nid))
        .map(|n| n.param(BOUNDARY_GAIN_PARAM, 0.0))
        .unwrap_or(0.0);

    let mut group = col().padding(14.0).gap(10.0).items_center().child(param_knob(
        s,
        nid,
        &trim,
        tr("common.gain2"),
        cur_val,
        theme,
    ));
    group = apply_control_box(group, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)));

    let rail = {
        let (clip, hot, ok) = (theme.error(), theme.warning(), theme.success());
        let id = nid.to_string();
        s.live_levels.shape("eff/peak-rail", &s.client.telemetry, move |t, sh| {
            let reading = t.nodes.get(&id).copied().unwrap_or_default();
            let w = 240.0 * ((reading.peak_db + 48.0) / 48.0).clamp(0.0, 1.0) as f32;
            let sh = sh.view_box(240.0, 4.0);

            if w <= 0.0 {
                return sh;
            }

            let col = if reading.clipped {
                clip
            } else if reading.peak_db > -6.0 {
                hot
            } else {
                ok
            };
            let x1 = (w - 2.0).max(2.0);
            sh.line([2.0, 2.0], [x1, 2.0], 4.0, LineCap::Round, col)
        })
    };

    let boundary_node = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(nid))
        .cloned()
        .unwrap_or_else(|| GraphNode {
            id: nid.to_string(),
            node_type: if is_input { "input" } else { "output" }.to_string(),
            enabled: true,
            ..Default::default()
        });
    let nid_watch = nid.to_string();
    let nid_rail = nid.to_string();
    let mut panel = col()
        .w(s.fit_w(640.0))
        .padding(16.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(el().size(9.0, 9.0).radius(4.5).fill(theme.error()).shadow(
                    0.0,
                    7.0,
                    set_alpha(theme.error(), 0.7),
                ))
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(title)
                                .font(theme.title_font(13.5))
                                .color(argb(theme.t().effect_shell_title_ink)),
                        )
                        .child(
                            text(subtitle)
                                .font(theme.ui_font(9.5, 600.0).tracking(0.8))
                                .color(theme.text_muted()),
                        ),
                )
                .child(
                    el().key("eff/peak-rail")
                        .grow(1.0)
                        .min_w(60.0)
                        .h(4.0)
                        .radius(2.0)
                        .fill(set_alpha(theme.text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.effect_dsp_drawer_open = !s.effect_dsp_drawer_open;

                            if s.effect_dsp_drawer_open {
                                s.proto.watch_loudness("preset", &nid_rail);
                            } else {
                                s.proto.stop_loudness_watch(0);
                            }
                        })
                        .child(canvas_live(&rail).w_full().h(4.0)),
                )
                .child(
                    row()
                        .center_y()
                        .gap(7.0)
                        .child(
                            skinned_button(
                                "eff/dsp-drawer",
                                theme,
                                &s.assets,
                                if s.effect_dsp_drawer_open {
                                    ButtonLook::Active
                                } else {
                                    ButtonLook::Tool
                                },
                                Some("ui-gauge"),
                                None,
                                Some(26.0),
                                26.0,
                                14.0,
                                false,
                                move |s| {
                                    s.effect_dsp_drawer_open = !s.effect_dsp_drawer_open;

                                    if s.effect_dsp_drawer_open {
                                        s.proto.watch_loudness("preset", &nid_watch);
                                    } else {
                                        s.proto.stop_loudness_watch(0);
                                    }
                                },
                            )
                            .help(tr("effects.toggleLiveDspStatusLoudness")),
                        )
                        .child(skinned_button(
                            "eff/presets",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(tr("effects.presets")),
                            None,
                            26.0,
                            11.5,
                            true,
                            |_| {},
                        ))
                        .child(el().opacity(0.6).child(toggle_switch(
                            &format!("eff/on/{nid}"),
                            theme,
                            true,
                            true,
                            |_| {},
                        ))),
                ),
        )
        .children(
            s.effect_dsp_drawer_open
                .then(|| build_effect_dsp_drawer(s, &boundary_node, theme)),
        )
        .child(group);
    panel = apply_control_box(
        panel,
        &theme.skin.shell,
        Some(theme.corner(theme.skin.shell.radius.max(10.0))),
    );
    panel
}

#[allow(clippy::too_many_arguments)]
fn build_effect_header(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    cat_alias: &str,
    accent: Color,
    active_layout: Option<&crate::layouts::LayoutLibraryEntry>,
    header_thumb: Option<rune::Pixels>,
    theme: &Theme,
) -> El {
    let disp_name = s.client.node_display_name(node);
    let arch_badge = s.client.node_arch_badge(node);
    let nam_slots: Vec<_> = node
        .resources
        .iter()
        .filter(|r| r.resource_type.eq_ignore_ascii_case("nam") && !r.resource_id.is_empty())
        .collect();
    let is_calibrated = !nam_slots.is_empty()
        && nam_slots.iter().all(|r| {
            s.client
                .find_library_resource(&r.resource_type, &r.resource_id)
                .is_some_and(|lr| lr.input_level_dbu.is_some() && lr.output_level_dbu.is_some())
        });
    let subtitle = format!("{} · {}", cat_alias.to_uppercase(), info.name.to_uppercase());

    // Live power LED (red glowing dot when enabled, dim when bypassed — matches WebView `.default-effect-led`)
    let led_col = if node.enabled {
        theme.error()
    } else {
        set_alpha(theme.text_muted(), 0.3)
    };
    let led_glow_col = if node.enabled {
        set_alpha(theme.error(), 0.72)
    } else {
        Color::TRANSPARENT
    };

    let nid_toggle = node.id.clone();
    let cur_enabled = node.enabled;

    let is_renaming = s.effect_rename_node_id.as_deref() == Some(node.id.as_str());
    let nid_ren_open = node.id.clone();
    let nid_ren_save = node.id.clone();
    let nid_ren_sub = node.id.clone();
    let nid_ren_blur = node.id.clone();
    let ren_input_key = format!("eff/ren-input/{}", node.id);
    let ren_input_key_l = ren_input_key.clone();
    let disp_for_edit = disp_name.clone();

    let title_row = if is_renaming {
        row()
            .center_y()
            .gap(6.0)
            .child(
                row()
                    .h(26.0)
                    .min_w(240.0)
                    .max_w(380.0)
                    .px(8.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.accent())
                    .child(
                        text_input(&s.effect_rename_edit, theme.ui_font(12.5, 600.0))
                            .key(ren_input_key)
                            .single_line()
                            .label(tr("common.effectName"))
                            .placeholder(&info.name, theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .select_all_on_focus(true)
                            .on_layout_tx(move |s: &mut AppState, _r, tx: &mut Tx| {
                                if s.pending_focus_key.as_deref() == Some(ren_input_key_l.as_str()) {
                                    s.pending_focus_key = None;
                                    tx.focus(ren_input_key_l.clone(), true);
                                } else {
                                    tx.live_only();
                                }
                            })
                            .on_edit(|s: &mut AppState| &mut s.effect_rename_edit)
                            .on_submit(move |s: &mut AppState, _tx| {
                                let t = s.effect_rename_edit.text.trim().to_string();
                                s.proto.rename_node(&mut s.client, &nid_ren_sub, &t);
                                s.client.active_preset_dirty = true;
                                s.effect_rename_node_id = None;
                            })
                            .on_focus_lost(move |s: &mut AppState, _tx| {
                                if s.effect_rename_node_id.as_deref() == Some(nid_ren_blur.as_str()) {
                                    let t = s.effect_rename_edit.text.trim().to_string();
                                    s.proto.rename_node(&mut s.client, &nid_ren_blur, &t);
                                    s.client.active_preset_dirty = true;
                                    s.effect_rename_node_id = None;
                                }
                            })
                            .on_key(|s: &mut AppState, ev, _tx| {
                                if ev.key == rune::Key::Escape {
                                    s.effect_rename_node_id = None;
                                    true
                                } else {
                                    false
                                }
                            }),
                    ),
            )
            .child(skinned_button(
                "eff/ren-ok",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-check"),
                None,
                Some(24.0),
                24.0,
                11.0,
                false,
                move |s| {
                    let t = s.effect_rename_edit.text.trim().to_string();
                    s.proto.rename_node(&mut s.client, &nid_ren_save, &t);
                    s.client.active_preset_dirty = true;
                    s.effect_rename_node_id = None;
                },
            ))
            .child(skinned_button(
                "eff/ren-cancel",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(24.0),
                24.0,
                11.0,
                false,
                |s| {
                    s.effect_rename_node_id = None;
                },
            ))
    } else {
        row()
            .w_full()
            .min_w(0.0)
            .center_y()
            .gap(6.0)
            .child(
                text(&disp_name)
                    .font(theme.title_font(13.5))
                    .color(argb(theme.t().effect_shell_title_ink))
                    .min_w(0.0)
                    .truncate(),
            )
            .child(
                el().key("eff/ren-btn")
                    .size(20.0, 20.0)
                    .min_w(20.0)
                    .center()
                    .radius(4.0)
                    .hover_fill(set_alpha(theme.text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .help(tr("effects.renameEffect"))
                    .on_press(move |s: &mut AppState| {
                        s.effect_rename_node_id = Some(nid_ren_open.clone());
                        s.effect_rename_edit = crate::text_field::TextEdit::new(&disp_for_edit);
                        s.pending_focus_key = Some(format!("eff/ren-input/{nid_ren_open}"));
                    })
                    .child(icon_el(&s.assets, "ui-pencil", 12.0, theme.text_muted())),
            )
    };

    let left = row()
        .center_y()
        .gap(8.0)
        .grow(1.0)
        .min_w(0.0)
        .child(
            el().size(9.0, 9.0)
                .min_w(9.0)
                .radius(4.5)
                .fill(led_col)
                .shadow(0.0, 7.0, led_glow_col),
        )
        .children(header_thumb.map(|px| {
            el().size(34.0, 34.0)
                .min_w(34.0)
                .radius(5.0)
                .clip_rounded(5.0)
                .border(1.0, theme.border())
                .child(el().size(34.0, 34.0).pixels_fit(&px, SurfaceFit::Fill))
        }))
        .child(
            col().grow(1.0).min_w(0.0).gap(2.0).child(title_row).child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .center_y()
                    .gap(6.0)
                    .child(
                        text(subtitle)
                            .font(theme.ui_font(9.5, 600.0).tracking(0.8))
                            .color(theme.text_muted())
                            .min_w(0.0)
                            .truncate(),
                    )
                    .child(if !arch_badge.is_empty() {
                        let badge_col = if arch_badge == "A2" { theme.success() } else { accent };
                        el().px(5.0)
                            .py(1.0)
                            .radius(3.0)
                            .fill(set_alpha(badge_col, 0.18))
                            .border(1.0, set_alpha(badge_col, 0.45))
                            .child(text(arch_badge).font(theme.ui_font(8.0, 700.0)).color(badge_col))
                    } else {
                        el()
                    })
                    .child(if is_calibrated {
                        el().px(5.0)
                            .py(1.0)
                            .radius(3.0)
                            .fill(set_alpha(theme.success(), 0.18))
                            .border(1.0, set_alpha(theme.success(), 0.45))
                            .child(
                                text(tr_upper("effects.calibrated"))
                                    .font(theme.ui_font(8.0, 700.0))
                                    .color(theme.success()),
                            )
                    } else {
                        el()
                    }),
            ),
        );

    // Center flexing live peak meter rail (WebView `.default-effect-shell-rail`)
    let node_reading = s.levels().nodes.get(&node.id).copied().unwrap_or_default();
    let rail_tip = tr_args(
        "effects.nodePeakDbfsHeadroomDb",
        &[
            ("peakDbfs", &format!("{:.1}", node_reading.peak_db)),
            ("headroomDb", &format!("{:.1}", (-node_reading.peak_db).max(0.0))),
        ],
    );
    let rail = {
        let (clip, hot, ok) = (theme.error(), theme.warning(), theme.success());
        let id = node.id.clone();
        s.live_levels.shape("eff/peak-rail", &s.client.telemetry, move |t, sh| {
            let reading = t.nodes.get(&id).copied().unwrap_or_default();
            let w = 240.0 * ((reading.peak_db + 48.0) / 48.0).clamp(0.0, 1.0) as f32;
            let sh = sh.view_box(240.0, 4.0);

            if w <= 0.0 {
                return sh;
            }

            let col = if reading.clipped {
                clip
            } else if reading.peak_db > -6.0 {
                hot
            } else {
                ok
            };
            let x1 = (w - 2.0).max(2.0);
            sh.line([2.0, 2.0], [x1, 2.0], 4.0, LineCap::Round, col)
        })
    };
    let nid_watch = node.id.clone();
    let peak_rail = el()
        .key("eff/peak-rail")
        .grow(1.0)
        .min_w(48.0)
        .h(4.0)
        .radius(2.0)
        .fill(set_alpha(theme.text(), 0.08))
        .cursor(Cursor::Pointer)
        .help(rail_tip)
        .on_press(move |s: &mut AppState| {
            s.effect_dsp_drawer_open = !s.effect_dsp_drawer_open;

            if s.effect_dsp_drawer_open {
                s.proto.watch_loudness("preset", &nid_watch);
            } else {
                s.proto.stop_loudness_watch(0);
            }
        })
        .child(canvas_live(&rail).w_full().h(4.0));

    let show_channels = s.client.ext.setting_bool(
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL,
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL_DEFAULT,
    );
    let nid_ch = node.id.clone();
    let cur_ch = node.channel_mode.clone();

    let available_layouts = available_layouts_for_node(&s.client.ext.layout_library, node);

    let narrow_hdr = s.viewport[0] < 540.0;
    let phone_hdr = s.viewport[0] < 440.0;
    let mut right = row().center_y().gap(if phone_hdr { 4.0 } else { 7.0 }).child(
        skinned_button(
            "eff/dsp-drawer",
            theme,
            &s.assets,
            if s.effect_dsp_drawer_open {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            Some("ui-gauge"),
            None,
            Some(26.0),
            26.0,
            14.0,
            false,
            {
                let nid_w = node.id.clone();
                move |s| {
                    s.effect_dsp_drawer_open = !s.effect_dsp_drawer_open;

                    if s.effect_dsp_drawer_open {
                        s.proto.watch_loudness("preset", &nid_w);
                    } else {
                        s.proto.stop_loudness_watch(0);
                    }
                }
            },
        )
        .help(tr("effects.toggleLiveDspStatusLoudness")),
    );

    if !available_layouts.is_empty() || s.client.ext.feature_enabled("effectLayouts") {
        right = right.child(layout_switch(s, node, active_layout, theme));
    }

    if !info.parameters.is_empty() {
        right = right.child(
            skinned_button(
                "eff/presets",
                theme,
                &s.assets,
                if s.effect_presets_menu_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                if phone_hdr { Some("ui-folder") } else { None },
                if phone_hdr { None } else { Some(tr("effects.presets")) },
                if phone_hdr { Some(26.0) } else { None },
                26.0,
                if phone_hdr { 13.0 } else { 11.5 },
                false,
                |s| {
                    let open = !s.effect_presets_menu_open;
                    s.close_all_popovers();
                    s.effect_presets_menu_open = open;

                    if open {
                        s.proto.send("getEffectPresets", serde_json::json!({}));
                    }
                },
            )
            // The popover opens under this button, as the WebView's.
            .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
                s.anchor_rects.insert("eff/presets".to_string(), r);
                tx.live_only();
            }),
        );
    }

    if show_channels {
        let ch_opts: [(&str, &str); 4] = [
            ("", tr("effects.follow")),
            ("mono", tr("effects.monoSum")),
            ("monoLeft", tr("effects.monoLeft")),
            ("monoRight", tr("effects.monoRight")),
        ];
        let ch_cur = ch_opts.iter().position(|(v, _)| *v == cur_ch.as_str()).unwrap_or(0);
        right = right.child(dropdown(
            "eff/ch-mode",
            s,
            theme,
            ch_opts[ch_cur].1,
            None,
            26.0,
            ch_opts
                .iter()
                .enumerate()
                .map(|(i, (_, l))| DropdownItem::new(*l, i == ch_cur))
                .collect(),
            move |s, idx| {
                if let Some((val, _)) = ch_opts.get(idx) {
                    s.proto.set_node_channel_mode(&mut s.client, &nid_ch, val);
                }
            },
        ));
    }

    right = right.child(with_midi_learn(
        toggle_switch(&format!("eff/on/{}", node.id), theme, cur_enabled, true, move |s| {
            s.proto.set_node_bypassed(&mut s.client, &nid_toggle, cur_enabled);
        }),
        format!("node.{}.bypassed|id:{}", node.node_type, node.id),
        tr_args("effects.bypass", &[("dispName", &disp_name)]),
    ));

    let mut hdr = row()
        .w_full()
        .center_y()
        .gap(if phone_hdr { 6.0 } else { 10.0 })
        .child(left);

    if !narrow_hdr {
        hdr = hdr.child(peak_rail);
    }

    hdr.child(right)
}

pub(crate) fn build_main_advanced_tabs(s: &AppState, theme: &Theme) -> El {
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

    col()
        .w_full()
        .child(
            row()
                .gap(16.0)
                .child(tab(tr_upper("common.main"), !s.effect_tab_advanced, false))
                .child(tab(tr_upper("common.advanced"), s.effect_tab_advanced, true)),
        )
        .child(el().w_full().h(1.0).fill(argb(ts.rule)))
}

fn build_splitter_controls(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let (branch_count, min_occupied) = s
        .client
        .active_preset
        .as_ref()
        .map(|p| {
            let out_edges: Vec<&GraphEdge> = p.graph.edges.iter().filter(|e| e.from == node.id).collect();
            let cnt = out_edges.len().max(2) as i32;
            let mut occ_count = 0i32;

            for e in &out_edges {
                let is_empty_direct = p.graph.find_node(&e.to).is_some_and(|n| is_mixer_type(&n.node_type));

                if !is_empty_direct {
                    occ_count += 1;
                }
            }

            (cnt, occ_count.max(2))
        })
        .unwrap_or((2, 2));

    let mut chips = row().gap(6.0).center_y();

    for cnt in 2..=4 {
        let nid = node.id.clone();
        chips = chips.child(skinned_button(
            &format!("split/br/{cnt}"),
            theme,
            &s.assets,
            if branch_count == cnt {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(&tr_args("effects.branches3", &[("cnt", &cnt)])),
            None,
            26.0,
            11.0,
            cnt < min_occupied,
            move |s| s.proto.set_split_branch_count(&nid, cnt),
        ));
    }

    let routing_hint = {
        let count = branch_count.clamp(1, 4);
        let rest = |what: &str| -> String {
            if count <= 2 {
                String::new()
            } else if count == 3 {
                tr_args("effects.branch3Gets", &[("what", &what)])
            } else {
                tr_args("effects.branches3And4Get", &[("what", &what)])
            }
        };

        match node.param("mode", 0.0).round() as i32 {
            1 => tr_args("effects.positionMovesTheSignalFrom", &[("count", &count)]),
            2 => tr("effects.onlyTheChosenBranchPlays").to_string(),
            3 => tr_args("effects.softPlayingToBranch1", &[("rest", &rest("everything"))]),
            4 => {
                if count == 2 {
                    tr("effects.notesBelowTheSplitNote").to_string()
                } else {
                    tr_args("effects.notesToBranches1To", &[("count", &count)])
                }
            }
            5 => tr_args("effects.leftToBranch1Right", &[("rest", &rest("both"))]),
            _ => String::new(),
        }
    };

    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(
                    text(tr_upper("effects.branches2"))
                        .font(theme.control_text_style(&theme.skin.group_title))
                        .color(argb(theme.skin.group_title.colour)),
                )
                .child(spacer())
                .child(chips),
        )
        .children((!routing_hint.is_empty()).then(|| {
            text(routing_hint)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_secondary())
                .w_full()
                .wrap()
        }))
        .child(
            text(tr("effects.newBranchesStartEmptyOnly"))
                .font(theme.ui_font(10.0, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        );
    card = apply_control_box(card, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)));
    card
}

pub use crate::ui::resource_picker::build_resource_picker_overlay;

/// Effect Presets dropdown modal.
pub fn build_effect_presets_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(node) = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&s.selected_node_id))
    else {
        return el();
    };
    let Some(info) = s.client.find_effect_type(&node.node_type) else {
        return el();
    };

    let mut list = col().w_full().gap(2.0);
    let mut factory_presets: Vec<&crate::model::EffectPresetInfo> = info
        .presets
        .iter()
        .filter(|ep| ep.source != "custom" && ep.source != "user")
        .collect();
    factory_presets.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name));
    let mut user_presets: Vec<&crate::model::EffectPresetInfo> = info
        .presets
        .iter()
        .filter(|ep| ep.source == "custom" || ep.source == "user")
        .collect();
    user_presets.sort_by(|a, b| crate::name_order::compare_names(&a.name, &b.name));

    let ordered_presets: Vec<&crate::model::EffectPresetInfo> = factory_presets
        .iter()
        .copied()
        .chain(user_presets.iter().copied())
        .collect();
    let total_rows = ordered_presets.len();

    for ep in ordered_presets {
        let nid = node.id.clone();
        let et_apply = node.node_type.clone();
        let epid_apply = ep.id.clone();
        let params = ep.parameters.clone();
        let order = ep.parameter_order.clone();
        let known: Vec<String> = info.parameters.iter().map(|p| p.key.clone()).collect();
        let is_user = ep.source == "custom" || ep.source == "user";
        // User and factory-pack presets are applied by the engine, which holds what they restore
        // (models, IRs, hosted plugin state), as the WebView's applyStoredEffectPreset.
        let engine_applies = is_user || ep.source == "factoryPack";
        let et_del = node.node_type.clone();
        let epid_del = ep.id.clone();
        let ep_name_del = ep.name.clone();
        let mut r = row()
            .key(format!("ep/{}", ep.id))
            .w_full()
            .h(30.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                if !epid_apply.is_empty() && (engine_applies || params.is_empty()) {
                    s.proto.apply_effect_preset(&nid, &et_apply, &epid_apply);
                } else {
                    // parameterOrder's keys first, then the rest; keys the effect no longer
                    // declares are skipped (applyEffectPresetParams in the WebView).
                    let ordered = order
                        .iter()
                        .cloned()
                        .chain(params.keys().filter(|k| !order.contains(k)).cloned());

                    for k in ordered {
                        if let Some(&v) = params.get(&k)
                            && v.is_finite()
                            && known.contains(&k)
                        {
                            s.proto.set_node_param(&mut s.client, &nid, &k, v);
                        }
                    }
                }

                s.request_response_if_needed();
                s.effect_presets_menu_open = false;
            })
            .child(
                text(ep.name.as_str())
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.modal_text())
                    .truncate()
                    .grow(1.0),
            )
            .child(
                text(if is_user {
                    tr("common.user")
                } else {
                    tr("common.factory")
                })
                .font(theme.ui_font(9.5, 600.0))
                .color(theme.modal_text_muted()),
            );

        if is_user {
            r = r.child(skinned_button(
                &format!("ep/del/{}", ep.id),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-trash"),
                None,
                Some(20.0),
                20.0,
                10.0,
                false,
                move |s| {
                    s.ask_confirm(
                        tr("effects.deleteEffectPreset2"),
                        tr_args("common.deleteThisCannotBeUndone", &[("riffTitle", &ep_name_del)]),
                        tr("common.delete"),
                        crate::app_state::ConfirmAction::DeleteEffectPreset(et_del.clone(), epid_del.clone()),
                    );
                },
            ));
        }

        list = list.child(r);
    }

    let et_save = node.node_type.clone();
    let nid_save = node.id.clone();
    let existing_user_names: Vec<String> = info
        .presets
        .iter()
        .filter(|ep| ep.source == "custom" || ep.source == "user")
        .map(|ep| ep.name.clone())
        .collect();
    let existing_user_names_sub = existing_user_names.clone();
    let save_row = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(26.0)
                .px(8.0)
                .center_y()
                .radius(5.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.effect_preset_save_name, theme.ui_font(11.0, 400.0))
                        .single_line()
                        .label(tr("effects.saveEffectPresetName"))
                        .placeholder(tr("presets.saveCurrentAs"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.effect_preset_save_name)
                        .on_submit({
                            let et_sub = node.node_type.clone();
                            let nid_sub = node.id.clone();
                            move |s: &mut AppState, _tx| {
                                let name = s.effect_preset_save_name.text.trim().to_string();

                                if name.is_empty() {
                                    s.client.set_toast(tr("presets.enterANameForThis"));
                                } else if existing_user_names_sub.iter().any(|n| n == &name) {
                                    s.ask_confirm(
                                        tr("effects.overwriteEffectPreset"),
                                        tr_args("effects.replaceExistingEffectPreset", &[("name", &name)]),
                                        tr("effects.overwrite"),
                                        crate::app_state::ConfirmAction::OverwriteEffectPreset(
                                            et_sub.clone(),
                                            name,
                                            nid_sub.clone(),
                                        ),
                                    );
                                } else {
                                    s.proto.save_effect_preset(&et_sub, &name, &nid_sub);
                                    s.client
                                        .set_toast(format!("{}: {name}", tr("presets.effectPresetSaved")));
                                    s.effect_preset_save_name = crate::text_field::TextEdit::new("");
                                }
                            }
                        }),
                ),
        )
        .child(skinned_button(
            "ep/save",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.save")),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                let name = s.effect_preset_save_name.text.trim().to_string();

                if name.is_empty() {
                    s.client.set_toast(tr("presets.enterANameForThis"));
                } else if existing_user_names.iter().any(|n| n == &name) {
                    s.ask_confirm(
                        tr("effects.overwriteEffectPreset"),
                        tr_args("effects.replaceExistingEffectPreset", &[("name", &name)]),
                        tr("effects.overwrite"),
                        crate::app_state::ConfirmAction::OverwriteEffectPreset(et_save.clone(), name, nid_save.clone()),
                    );
                } else {
                    s.proto.save_effect_preset(&et_save, &name, &nid_save);
                    s.client
                        .set_toast(format!("{}: {name}", tr("presets.effectPresetSaved")));
                    s.effect_preset_save_name = crate::text_field::TextEdit::new("");
                }
            },
        ));

    if info.presets.is_empty() {
        list = list.child(
            el().w_full().py(10.0).px(10.0).child(
                text(tr("presets.noPresets"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.modal_text_muted()),
            ),
        );
    }

    // Under the Presets button, or over it when there is more room there: the Save row is at the
    // bottom, and must not fall off a short window.
    let (x, below) = match s.anchor_rects.get("eff/presets") {
        Some(&[ax, ay, aw, ah]) => (
            (ax + aw - 310.0).clamp(8.0, (s.viewport[0] - 318.0).max(8.0)),
            Some((ay + ah + 6.0, ay - 6.0)),
        ),
        None => (((s.viewport[0] - 310.0) * 0.5).max(8.0), None),
    };

    let tallest = s.fit_h(380.0);

    let (y, room, above) = match below {
        Some((top, bottom)) => {
            let room_below = s.viewport[1] - 8.0 - top;
            let room_above = bottom - 8.0;

            if room_below >= tallest.min(240.0) || room_below >= room_above {
                (top.max(8.0), room_below, false)
            } else {
                (8.0, room_above, true)
            }
        }
        None => (160.0_f32.min((s.viewport[1] - tallest - 8.0).max(8.0)), tallest, false),
    };

    let list_est_h = if total_rows == 0 {
        40.0
    } else {
        (total_rows as f32) * 32.0 + 4.0
    };
    let card_h = (82.0 + list_est_h).min(tallest.min(room.max(120.0)));
    let card = col()
        .key("ep-menu/card")
        .w(s.fit_w(310.0))
        .h(card_h)
        .padding(10.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            text(tr_upper("common.effectPresets"))
                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                .color(theme.modal_text_muted()),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(save_row);

    // Over the button the card hangs from its bottom edge, whatever its height.
    let placed = if above {
        col()
            .absolute(x, y)
            .w(s.fit_w(310.0))
            .h(room.max(120.0))
            .justify_end()
            .child(card)
    } else {
        card.absolute(x, y)
    };
    el().key("ep-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.effect_presets_menu_open = false)
        .child(placed)
}

/// Searchable, grouped Enum picker dropdown modal (for `control == "picker"` parameters, e.g. Pickup Match 257 pickups).
pub fn build_enum_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(em) = s.enum_menu.clone() else {
        return el();
    };
    let Some(node) = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&em.node_id))
    else {
        return el();
    };
    let Some(param) = s
        .client
        .find_effect_type(&node.node_type)
        .and_then(|e| e.find_param(&em.param_key))
    else {
        return el();
    };
    let cur = node.param(&param.key, param.default_value);
    let step = if param.step > 0.0 { param.step } else { 1.0 };
    let is_rich = param.labels.len() > 12 || param.label_info.iter().any(|li| !li.group.is_empty());

    let mut groups: Vec<String> = Vec::new();

    for li in &param.label_info {
        if !li.group.is_empty() && !groups.contains(&li.group) {
            groups.push(li.group.clone());
        }
    }

    let q = s.enum_picker_search.text.trim().to_lowercase();
    let q_tokens: Vec<&str> = q.split_whitespace().collect();
    let active_grp = s.enum_picker_group.as_str();

    let mut list = col().w_full().gap(2.0);
    let mut last_subgroup = String::new();

    for (idx, lbl) in param.labels.iter().enumerate() {
        let info = param.label_info.get(idx);
        let grp = info.map(|li| li.group.as_str()).unwrap_or("");
        let sub = info.map(|li| li.subgroup.as_str()).unwrap_or("");
        let det = info.map(|li| li.detail.as_str()).unwrap_or("");

        if !active_grp.is_empty() && grp != active_grp {
            continue;
        }

        if !q_tokens.is_empty() {
            let hay = format!("{lbl} {grp} {sub} {det}").to_lowercase();

            if !q_tokens.iter().all(|tok| hay.contains(tok)) {
                continue;
            }
        }

        if !sub.is_empty() && sub != last_subgroup {
            last_subgroup = sub.to_string();
            list = list.child(
                el().w_full().pt(6.0).pb(2.0).px(8.0).child(
                    text(sub.to_uppercase())
                        .font(theme.ui_font(8.5, 700.0).tracking(0.8))
                        .color(theme.accent()),
                ),
            );
        }

        let val = param.min_value + (idx as f64) * step;
        let selected = (cur - val).abs() < step * 0.5;
        let nid = em.node_id.clone();
        let pk = em.param_key.clone();

        let sub_meta = [grp, sub, det]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");

        list = list.child(
            row()
                .key(format!("enum/{idx}"))
                .w_full()
                .px(10.0)
                .py(if sub_meta.is_empty() { 5.0 } else { 6.0 })
                .center_y()
                .radius(6.0)
                .fill(if selected {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.set_node_param(&mut s.client, &nid, &pk, val);
                    s.request_response_if_needed();
                    s.enum_menu = None;
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(lbl.as_str())
                                .font(theme.ui_font(12.0, if selected { 600.0 } else { 400.0 }))
                                .color(if selected { theme.accent() } else { theme.modal_text() })
                                .truncate(),
                        )
                        .child(if !sub_meta.is_empty() {
                            text(sub_meta)
                                .font(theme.ui_font(9.5, 400.0))
                                .color(theme.modal_text_muted())
                                .truncate()
                        } else {
                            el()
                        }),
                ),
        );
    }

    let mut card = col()
        .key("enum-menu/card")
        .w(s.fit_w(if is_rich { 420.0 } else { 280.0 }))
        .max_h(s.fit_h(if is_rich { 480.0 } else { 380.0 }))
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(param.name.as_str())
                        .font(theme.title_font(13.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "enum/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(22.0),
                    22.0,
                    11.0,
                    false,
                    |s| s.enum_menu = None,
                )),
        );

    if is_rich {
        card = card.child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(icon_el(&s.assets, "ui-search", 12.0, theme.modal_text_muted()))
                .child(
                    text_input(&s.enum_picker_search, theme.ui_font(11.5, 400.0))
                        .single_line()
                        .label(tr("effects.searchOptions"))
                        .placeholder(tr("effects.searchOptions2"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| &mut s.enum_picker_search),
                ),
        );

        if !groups.is_empty() {
            let mut grp_row = row().w_full().gap(4.0).flex_wrap();
            grp_row = grp_row.child(skinned_button(
                "enum/g/all",
                theme,
                &s.assets,
                if active_grp.is_empty() {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(tr("common.all")),
                None,
                22.0,
                9.5,
                false,
                |s| s.enum_picker_group.clear(),
            ));

            for g in groups {
                let g_c = g.clone();
                grp_row = grp_row.child(skinned_button(
                    &format!("enum/g/{g}"),
                    theme,
                    &s.assets,
                    if active_grp == g {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(&g),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| s.enum_picker_group = g_c.clone(),
                ));
            }

            card = card.child(grp_row);
        }
    }

    card = card.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list),
    );

    el().key("enum-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.enum_menu = None)
        .child(card)
}

/// Inline DSP Status Drawer below effect shell header (`dspStatusReadout.ts`), customizable via `ui.dspStatus.items`.
fn build_effect_dsp_drawer(s: &AppState, node: &GraphNode, theme: &Theme) -> El {
    let reading = s.levels().nodes.get(&node.id).copied().unwrap_or_default();
    let dp = s.dsp_perf();
    let l = &dp.node_loudness;
    let scoped_key = format!("{}::{}", s.client.active_preset_id, node.id);
    let proc_us = dp
        .node_times_us
        .get(&scoped_key)
        .or_else(|| dp.node_times_us.get(&node.id))
        .copied()
        .unwrap_or(0.0);
    let lat_samp = dp
        .node_latency_samples
        .get(&scoped_key)
        .or_else(|| dp.node_latency_samples.get(&node.id))
        .copied()
        .unwrap_or(0);
    let lat_ms = if dp.sample_rate > 0.0 {
        (lat_samp as f64 / dp.sample_rate) * 1000.0
    } else {
        0.0
    };

    let all_items = [
        ("peak", tr_upper("common.peakAvg"), tr("common.peakAvg")),
        ("rms", tr_upper("common.rmsAvg"), tr("common.rmsAvg")),
        ("headroom", tr_upper("common.headroomAvg"), tr("common.headroomAvg")),
        ("momentary", tr_upper("common.momentary"), tr("common.momentary")),
        ("shortTerm", tr_upper("common.shortTerm"), tr("common.shortTerm")),
        ("integrated", tr_upper("common.integrated"), tr("common.integrated")),
        (
            "processing",
            tr_upper("common.processingAvg"),
            tr("common.processingAvg"),
        ),
        ("latency", tr_upper("common.latency"), tr("common.latency")),
    ];
    let default_items = ["peak", "rms", "processing", "latency"];
    let active_items: Vec<String> = s
        .client
        .ext
        .app_settings
        .get(app_config::UI_DSP_STATUS_ITEMS)
        .and_then(|v| v.as_array())
        .map(|arr| {
            let mut out: Vec<String> = Vec::new();

            for x in arr.iter().filter_map(|v| v.as_str()) {
                // Migrate legacy Rune tile id "cpu" -> WebView shared id "processing".
                let norm = if x == "cpu" { "processing" } else { x };

                if all_items.iter().any(|(k, _, _)| *k == norm) && !out.iter().any(|e| e == norm) {
                    out.push(norm.to_string());
                }
            }

            out
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default_items.iter().map(|k| (*k).to_string()).collect());

    let value_for = |id: &str| -> String {
        match id {
            "peak" => {
                if reading.peak_db <= -119.5 {
                    "-∞ dB".to_string()
                } else {
                    format!("{:.1} dBFS", reading.peak_db)
                }
            }
            "rms" => {
                if reading.rms_db <= -119.5 {
                    "-∞ dB".to_string()
                } else {
                    format!("{:.1} dBFS", reading.rms_db)
                }
            }
            "headroom" => {
                if reading.peak_db <= -119.5 {
                    "∞ dB".to_string()
                } else {
                    format!("{:.1} dB", (-reading.peak_db).max(0.0))
                }
            }
            "momentary" => crate::model_ext::LoudnessReading::fmt_lufs(l.momentary),
            "shortTerm" => crate::model_ext::LoudnessReading::fmt_lufs(l.short_term),
            "integrated" => crate::model_ext::LoudnessReading::fmt_lufs(l.integrated),
            "processing" => format!("{proc_us:.1} µs"),
            "latency" => {
                if lat_samp <= 0 {
                    "—".to_string()
                } else if dp.sample_rate > 0.0 {
                    format!(
                        "{lat_samp} smp{}",
                        tr_args("common.ms", &[("sampleRate", &format!("{lat_ms:.2}"))])
                    )
                } else {
                    format!("{lat_samp} smp")
                }
            }
            _ => "—".to_string(),
        }
    };

    let mut tiles = row().w_full().gap(6.0).px(2.0).center_y();
    let can_remove = active_items.len() > 1;

    for id in &active_items {
        let lbl = all_items
            .iter()
            .find(|(k, _, _)| *k == id.as_str())
            .map(|(_, l, _)| *l)
            .unwrap_or(id.as_str());
        let val = value_for(id);
        let id_rm = id.clone();
        let cur_list = active_items.clone();
        let mut hdr = row().w_full().center_y().child(
            text(lbl)
                .font(theme.ui_font(8.0, 700.0).tracking(0.5))
                .color(theme.text_muted())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );

        if can_remove {
            hdr = hdr.child(
                el().key(format!("eff-dsp/rm/{id}"))
                    .size(12.0, 12.0)
                    .center()
                    .radius(3.0)
                    .hover_fill(set_alpha(theme.text(), 0.1))
                    .cursor(Cursor::Pointer)
                    .help(tr("common.hideMetric"))
                    .on_press(move |s: &mut AppState| {
                        let next: Vec<String> = cur_list.iter().filter(|x| *x != &id_rm).cloned().collect();

                        if !next.is_empty() {
                            s.proto
                                .set_app_setting(&mut s.client, app_config::UI_DSP_STATUS_ITEMS, json!(next));
                        }
                    })
                    .child(icon_el(&s.assets, "ui-close", 7.0, theme.text_muted())),
            );
        }

        tiles = tiles.child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .padding(6.0)
                .gap(2.0)
                .radius(5.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(hdr)
                .child(
                    text(val)
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.text())
                        .truncate(),
                ),
        );
    }

    let missing: Vec<(&str, &str)> = all_items
        .iter()
        .copied()
        .filter(|(k, _, _)| !active_items.iter().any(|a| a == k))
        .map(|(k, _, title_lbl)| (k, title_lbl))
        .collect();

    if !missing.is_empty() {
        let cur_list = active_items.clone();
        let mut add_items: Vec<DropdownItem> = Vec::new();
        let mut add_keys: Vec<Option<String>> = Vec::new();
        let groups: [(&str, &[&str]); 3] = [
            (tr_upper("effects.levels"), &["peak", "rms", "headroom"]),
            (tr_upper("common.loudness"), &["momentary", "shortTerm", "integrated"]),
            (tr_upper("effects.dsp"), &["processing", "latency"]),
        ];

        for (gname, gkeys) in groups {
            let entries: Vec<(&str, &str)> = missing.iter().copied().filter(|(k, _)| gkeys.contains(k)).collect();

            if !entries.is_empty() {
                add_items.push(DropdownItem::header(gname));
                add_keys.push(None);

                for (k, lbl) in entries {
                    add_items.push(DropdownItem::new(lbl, false));
                    add_keys.push(Some(k.to_string()));
                }
            }
        }

        tiles = tiles.child(crate::ui::widgets::icon_dropdown(
            "eff-dsp/add",
            s,
            theme,
            "ui-plus",
            28.0,
            28.0,
            11.0,
            add_items,
            move |s, idx| {
                if let Some(Some(k)) = add_keys.get(idx) {
                    let mut next = cur_list.clone();

                    if !next.contains(k) {
                        next.push(k.clone());
                    }

                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_DSP_STATUS_ITEMS, json!(next));
                }
            },
        ));
    }

    tiles = tiles.child(skinned_button(
        "eff-dsp/close",
        theme,
        &s.assets,
        ButtonLook::Tool,
        Some("ui-close"),
        None,
        Some(26.0),
        28.0,
        11.0,
        false,
        |s| {
            s.effect_dsp_drawer_open = false;
            s.proto.stop_loudness_watch(0);
        },
    ));

    tiles
}

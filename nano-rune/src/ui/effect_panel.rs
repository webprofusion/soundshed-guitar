use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layouts::{
    LayoutPreferenceRule, STANDARD_LAYOUT_ID, available_layouts_for_node, lookup_keys_for_node, parse_preference_rules,
    resolve_layout_for_node,
};
use crate::model::*;
use crate::theme::{Theme, apply_control_box, argb, backdrop_layers, node_class_accent, set_alpha};
use crate::ui::custom_effects;
use crate::ui::layout_view;
use crate::ui::plots;
use crate::ui::resource_rows::build_inline_resource_slot;
use crate::ui::widgets::{
    ButtonLook, dressed, dropdown, icon_el, param_knob, skinned_button, toggle_switch, wheel_target, with_midi_learn,
};
use rune::{
    Color, Cursor, Drag, El, LineCap, Phase, ScrollSpec, SurfaceFit, Tx, canvas_live, col, el, row, spacer, text,
    text_input,
};
use serde_json::json;
use std::collections::BTreeMap;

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
    let pref_rules = parse_preference_rules(s.client.ext.app_settings.get(app_config::UI_EFFECT_LAYOUT_PREFERENCES));
    let disp_name = s.client.node_display_name(node);
    let active_layout = resolve_layout_for_node(
        &s.client.ext.layout_library,
        &pref_rules,
        node,
        Some(info),
        &disp_name,
        &s.client.active_preset_id,
    );

    // Equipment artwork: full left sidebar on wide/tall viewports, compact thumbnail beside title on tighter viewports (A7-34).
    let stage_w = if wide {
        s.viewport[0] - 28.0
    } else {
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
        let avail = (stage_w - 36.0).clamp(260.0, 912.0);
        let default_el = if entry.layout.use_default_controls {
            let (scale, _) = crate::layouts::compute_layout_scale(
                entry.layout.width,
                entry.layout.height,
                avail.max(260.0),
                (s.viewport[1] - 240.0).max(260.0),
                &entry.layout.scaling,
            );
            let canvas_w = (entry.layout.width * scale).round().max(160.0);
            let (ox, _) = entry.layout.default_controls_offset;
            let (sx, _) = entry.layout.default_controls_scale;
            let area_w = entry
                .layout
                .default_controls_area
                .map(|(w, _)| w)
                .unwrap_or((entry.layout.width - ox).max(200.0));
            let scaled_w = (area_w * scale * sx.clamp(0.5, 1.5))
                .min(canvas_w - ox * scale)
                .max(160.0);
            let row_budget = (scaled_w - 8.0).max(160.0);

            if entry.layout.default_controls_main_only {
                Some(build_parameter_groups(s, node, info, false, Some(row_budget), theme).w_full())
            } else {
                // Rebuild parameter groups constrained to the custom layout's defaultControlsArea width.
                let mut layout_controls = col().w_full().gap(10.0);

                if !has_custom_res_ui && let Some(rs) = build_resource_slots(s, node, info, theme) {
                    layout_controls = layout_controls.child(rs);
                }

                if has_main && has_advanced {
                    layout_controls = layout_controls.child(build_main_advanced_tabs(s, theme));
                }

                layout_controls =
                    layout_controls.child(build_parameter_groups(s, node, info, false, Some(row_budget), theme));
                Some(layout_controls)
            }
        } else {
            None
        };
        layout_view::build_custom_layout_view(s, node, info, &entry.layout, avail, theme, default_el)
    } else {
        let sidebar_art = if sidebar_art_fits { equip_px } else { None };
        let show_art = sidebar_art.is_some();

        // Right controls column
        let mut controls_col = col().grow(1.0).min_w(0.0).gap(12.0);

        if !has_custom_res_ui && let Some(res_section) = build_resource_slots(s, node, info, theme) {
            controls_col = controls_col.child(res_section);
        }

        let (custom_panel, replace_params) = custom_effects::build_custom_effect_section(s, node, info, theme);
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
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, None, theme));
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
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, None, theme));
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
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, None, theme));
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
                controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, None, theme));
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
    let shell_max_w = (s.viewport[0] - 48.0).clamp(640.0, 1240.0);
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
        let lookup_key = lookup_keys_for_node(node).into_iter().next().unwrap_or_default();
        let has_custom = active_layout.is_some();
        let lk_std = lookup_key.clone();
        right = right
            .child(skinned_button(
                "eff/layout-std",
                theme,
                &s.assets,
                if !has_custom {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some("ui-sliders"),
                None,
                Some(26.0),
                26.0,
                13.0,
                false,
                move |s| {
                    set_layout_preference_rule(s, &lk_std, "effectType", STANDARD_LAYOUT_ID, "", "");
                },
            ))
            .child(skinned_button(
                "eff/layout-pick",
                theme,
                &s.assets,
                if s.layout_picker_open || has_custom {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                None,
                Some(
                    active_layout
                        .map(|e| e.layout.name.as_str())
                        .unwrap_or(tr("effects.layout")),
                ),
                None,
                26.0,
                11.0,
                false,
                {
                    let init_id = active_layout
                        .map(|e| e.layout_id.clone())
                        .unwrap_or_else(|| STANDARD_LAYOUT_ID.to_string());
                    let default_kw = disp_name
                        .split(|c: char| !c.is_alphanumeric())
                        .find(|w| w.len() >= 3)
                        .map(|w| w.to_lowercase())
                        .unwrap_or_default();
                    move |s| {
                        let open = !s.layout_picker_open;
                        s.close_all_popovers();

                        if open {
                            s.layout_picker_tab = 0;
                            s.layout_picker_selected_id = init_id.clone();

                            if s.layout_picker_keyword.text.trim().is_empty() && !default_kw.is_empty() {
                                s.layout_picker_keyword = crate::text_field::TextEdit::new(&default_kw);
                            }
                        }

                        s.layout_picker_open = open;
                    }
                },
            ));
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

fn build_resource_slots(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> Option<El> {
    // Collect slots to render: (label, resource_type, slot_index, optional exposedResourceId).
    let mut slots: Vec<(String, String, i32, Option<String>)> = Vec::new();

    if !info.exposed_resources.is_empty() {
        for (decl_idx, er) in info.exposed_resources.iter().enumerate() {
            slots.push((
                er.display_name.to_uppercase(),
                er.resource_type.clone(),
                decl_idx as i32,
                (!er.resource_id.is_empty()).then(|| er.resource_id.clone()),
            ));
        }
    } else if info.requires_resource || !info.resource_type.is_empty() {
        let rtype = if info.resource_type.is_empty() {
            "nam".to_string()
        } else {
            info.resource_type.clone()
        };

        let label = match rtype.as_str() {
            "nam" => tr_upper("common.model"),
            "ir" => tr_upper("common.ir"),
            _ => tr_upper("common.resource"),
        };

        slots.push((label.to_string(), rtype, 0, None));
    }

    if slots.is_empty() {
        return None;
    }

    let mut container = col().w_full().gap(8.0);

    for (label, rtype, idx, _exposed_res_id) in slots {
        let cur_ref = node.resource_at(idx.max(0) as usize);
        let cur_id = cur_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
        let cur_file_path = cur_ref.map(|r| r.file_path.clone()).unwrap_or_default();

        // Prev/next step through the slot's category (pedal, amp, full rig, cab, reverb), as the WebView does.
        let all_list = s.client.resources.get(&rtype).map(Vec::as_slice).unwrap_or_default();
        let hint = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| crate::model_ext::resource_slot_category_hint(&p.graph, node, &info.category, &rtype));
        let slot_category = crate::model_ext::resource_slot_category(all_list, hint, &cur_id);
        let list = crate::model_ext::resource_slot_nav_list(all_list, hint, &cur_id);
        let pos = list.iter().position(|r| r.id == cur_id).unwrap_or(0);
        let step = |by: usize| {
            if list.is_empty() {
                None
            } else {
                list.get((pos + by) % list.len()).map(|r| r.id.clone())
            }
        };
        let prev_id = step(list.len().saturating_sub(1));
        let next_id = step(1);
        let is_optional = false;

        let slot_row = col()
            .w_full()
            .gap(5.0)
            .child(
                text(label)
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(build_inline_resource_slot(
                s,
                theme,
                &node.id,
                &rtype,
                idx,
                slot_category,
                cur_id,
                cur_file_path,
                is_optional,
                prev_id,
                next_id,
            ));

        container = container.child(slot_row);
    }

    Some(container)
}

fn build_main_advanced_tabs(s: &AppState, theme: &Theme) -> El {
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

/// Groups parameters by `param.group` (preserving encounter order) into inset `ControlBox` group cards
/// matching `nq-ref-dark.png` (e.g., `LEVEL` box + `TONE` box side-by-side!).
fn build_parameter_groups(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    show_art: bool,
    max_row_w: Option<f32>,
    theme: &Theme,
) -> El {
    let is_ir_cab = node.node_type.eq_ignore_ascii_case(GUID_IR_CAB);
    let is_mixer = node.node_type.eq_ignore_ascii_case(GUID_MIXER);
    let is_pickup_match = node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PICKUP_MATCH);
    let is_pitch_shift = node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PITCH_SHIFT);
    let is_nam_blend = node
        .node_type
        .eq_ignore_ascii_case(crate::model_ext::GUID_AMP_NAM_BLEND);
    let is_splitter = is_splitter_type(&node.node_type);
    let split_branches = if is_splitter {
        s.client
            .active_preset
            .as_ref()
            .map(|p| p.graph.edges.iter().filter(|e| e.from == node.id).count().max(2))
            .unwrap_or(2)
    } else {
        2
    };
    let has_blend_def = is_nam_blend
        && node
            .config
            .get("blendId")
            .is_some_and(|bid| !bid.is_empty() && s.client.ext.blends.iter().any(|b| b.id == *bid));
    let has_main = info.parameters.iter().any(|p| !p.advanced);
    let ir_ab_excluded = |k: &str| {
        matches!(
            k,
            "slotAGain"
                | "slotAPan"
                | "micRadialA"
                | "micProximityA"
                | "slotAPolarity"
                | "slotBGain"
                | "slotBPan"
                | "micRadialB"
                | "micProximityB"
                | "slotBPolarity"
                | "irBlend"
                | "lrSplit"
                | "micEmulation"
                | "slotBOffset"
        )
    };
    let pickup_excluded = |k: &str| {
        matches!(
            k,
            "source"
                | "target"
                | "sourceDesignType"
                | "sourceResistance"
                | "sourceGauge"
                | "sourceMagnet"
                | "sourceCover"
                | "sourceWiring"
                | "sourceCapacitanceTrim"
                | "targetDesignType"
                | "targetResistance"
                | "targetGauge"
                | "targetMagnet"
                | "targetCover"
                | "targetWiring"
                | "targetCapacitanceTrim"
        )
    };
    let pitch_shift_excluded = |k: &str| matches!(k, "semitones" | "minSemitones" | "maxSemitones" | "stepMode");
    let visible_params: Vec<&EffectParamInfo> = info
        .parameters
        .iter()
        .filter(|p| !has_main || p.advanced == s.effect_tab_advanced)
        .filter(|p| !(is_ir_cab && ir_ab_excluded(&p.key)))
        .filter(|p| !(is_pickup_match && pickup_excluded(&p.key)))
        .filter(|p| !(is_pitch_shift && pitch_shift_excluded(&p.key)))
        .filter(|p| !(has_blend_def && p.key == "blend"))
        .filter(|p| {
            !(is_splitter
                && ((p.key == "splitNote2" && split_branches < 3) || (p.key == "splitNote3" && split_branches < 4)))
        })
        .filter(|p| {
            !(is_mixer
                && (p.key.starts_with("level_")
                    || p.key.starts_with("pan_")
                    || p.key.starts_with("delay_")
                    || p.key.starts_with("mute_")))
        })
        .filter(|p| is_param_visible(p, node, Some(info)))
        .collect();

    if visible_params.is_empty() {
        return el().py(16.0).child(
            text(if s.effect_tab_advanced {
                tr("effects.noAdvancedParametersForThis")
            } else {
                tr("effects.noEditableParameters")
            })
            .font(theme.ui_font(12.0, 500.0))
            .color(theme.text_muted()),
        );
    }

    // Preserve group order (matching WebView panel.ts: ungrouped params stay untitled, never made-up "Other")
    let mut group_order: Vec<String> = Vec::new();
    let mut groups: BTreeMap<String, Vec<&EffectParamInfo>> = BTreeMap::new();

    for p in visible_params {
        let gname = p.group.trim().to_string();

        if !groups.contains_key(&gname) {
            group_order.push(gname.clone());
        }

        groups.entry(gname).or_default().push(p);
    }

    let shell_inner_w = max_row_w.unwrap_or_else(|| {
        let base = if s.is_wide() {
            (s.viewport[0] - 80.0).clamp(240.0, 1200.0)
        } else if s.is_portrait_stack() {
            (s.viewport[0] - 32.0).clamp(240.0, 1200.0)
        } else {
            (s.viewport[0] - 112.0).clamp(240.0, 1200.0)
        };
        (base - if show_art { 290.0 } else { 0.0 }).max(180.0)
    });

    let mut group_cards: Vec<(f32, El)> = Vec::new();

    for gname in group_order {
        let Some(params) = groups.get(&gname) else { continue };
        let mut cell_els: Vec<(f32, El)> = Vec::with_capacity(params.len());

        for p in params {
            let val = node.param(&p.key, p.default_value);
            // Keep full parameter names (matching WebView panel.ts; avoids ambiguous "Gain / Freq / Q" in PEQ).
            let short_label = p.name.clone();
            let val_preview = format_param_value(p, val);

            let midi_target = crate::ui::widgets::node_param_midi_target(s, &node.id, &p.key);
            let midi_label = format!("{}: {}", info.name, short_label);
            let cell = if is_switch_param(p) {
                let on = val >= 0.5;
                let nid = node.id.clone();
                let pk = p.key.clone();
                let lbl_str = if theme.skin.label.upper {
                    short_label.to_uppercase()
                } else {
                    short_label
                };
                with_midi_learn(
                    col()
                        .items_center()
                        .justify_center()
                        .min_w(66.0)
                        .h(78.0)
                        .gap(8.0)
                        .child(
                            text(lbl_str)
                                .font(theme.control_text_style(&theme.skin.label))
                                .color(argb(theme.skin.label.colour)),
                        )
                        .child(toggle_switch(
                            &format!("sw/{}/{}", node.id, p.key),
                            theme,
                            on,
                            false,
                            move |s| {
                                s.proto
                                    .set_node_param(&mut s.client, &nid, &pk, if on { 0.0 } else { 1.0 });
                                s.request_response_if_needed();
                            },
                        ))
                        .child(
                            text(format_param_value(p, val))
                                .font(theme.control_text_style(&theme.skin.value))
                                .color(argb(theme.skin.value.colour)),
                        ),
                    midi_target,
                    midi_label,
                )
            } else if wants_picker(p) && !p.labels.is_empty() {
                let nid = node.id.clone();
                let pk = p.key.clone();
                let cur_text = format_param_value(p, val);
                let lbl_str = if theme.skin.label.upper {
                    short_label.to_uppercase()
                } else {
                    short_label
                };
                with_midi_learn(
                    col()
                        .min_w(168.0)
                        .gap(6.0)
                        .child(
                            text(lbl_str)
                                .font(theme.control_text_style(&theme.skin.label))
                                .color(argb(theme.skin.label.colour)),
                        )
                        .child(
                            row()
                                .key(format!("picker/{}/{}", node.id, p.key))
                                .w(180.0)
                                .h(30.0)
                                .px(10.0)
                                .center_y()
                                .radius(6.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .hover_border(theme.accent())
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| {
                                    s.close_all_popovers();
                                    s.enum_menu = Some(EnumMenuState {
                                        node_id: nid.clone(),
                                        param_key: pk.clone(),
                                    });
                                })
                                .child(
                                    text(cur_text)
                                        .font(theme.ui_font(11.5, 500.0))
                                        .color(theme.text())
                                        .truncate()
                                        .grow(1.0)
                                        .min_w(0.0),
                                )
                                .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted())),
                        ),
                    midi_target,
                    midi_label,
                )
            } else if p.unit.eq_ignore_ascii_case("blend") {
                // Horizontal A–B blend slider (matching WebView unit === "blend" slider rendering)
                let norm = norm_from_value(p, val).clamp(0.0, 1.0) as f32;
                let track_w = 148.0_f32;
                let pct_b = (norm * 100.0).round() as i32;
                let pct_a = 100 - pct_b;
                let lbl_str = if theme.skin.label.upper {
                    short_label.to_uppercase()
                } else {
                    short_label
                };
                let nid_d = node.id.clone();
                let nid_w = node.id.clone();
                let p_d = (*p).clone();
                let p_w = (*p).clone();
                let thumb_x = (norm * (track_w - 14.0)).clamp(0.0, track_w - 14.0);
                with_midi_learn(
                    col()
                        .min_w(184.0)
                        .h(78.0)
                        .justify_center()
                        .items_center()
                        .gap(6.0)
                        .child(
                            text(lbl_str)
                                .font(theme.control_text_style(&theme.skin.label))
                                .color(argb(theme.skin.label.colour)),
                        )
                        .child(
                            row()
                                .center_y()
                                .gap(6.0)
                                .child(text("A").font(theme.ui_font(9.5, 700.0)).color(theme.info_col()))
                                .child(
                                    el().key(format!("blend-sl/{}/{}", node.id, p.key))
                                        .w(track_w)
                                        .h(20.0)
                                        .cursor(Cursor::ResizeEw)
                                        .on_drag(move |s: &mut AppState, d: &mut Drag, tx: &mut Tx| match d.phase {
                                            Phase::Down => {
                                                if d.clicks >= 2 {
                                                    s.proto.set_node_param(
                                                        &mut s.client,
                                                        &nid_d,
                                                        &p_d.key,
                                                        p_d.default_value,
                                                    );
                                                    s.request_response_if_needed();
                                                    d.data = f32::NAN;
                                                } else {
                                                    let t = (d.x / track_w).clamp(0.0, 1.0);
                                                    d.data = t;
                                                    let v = value_from_norm(&p_d, t as f64);
                                                    s.proto.set_node_param(&mut s.client, &nid_d, &p_d.key, v);
                                                    s.request_response_if_needed();
                                                }
                                            }
                                            Phase::Move => {
                                                if d.data.is_nan() {
                                                    return;
                                                }

                                                let fine = tx.mods().shift || d.press_mods().shift;
                                                let denom = if fine { track_w * 4.0 } else { track_w };
                                                let t = (d.data + d.dx / denom).clamp(0.0, 1.0);
                                                let v = value_from_norm(&p_d, t as f64);
                                                s.proto.set_node_param(&mut s.client, &nid_d, &p_d.key, v);
                                                s.request_response_if_needed();
                                            }
                                            Phase::Up => {}
                                        })
                                        .on_wheel(move |s: &mut AppState, w: rune::WheelEvent, _tx: &mut Tx| {
                                            let wkey = format!("blend-w/{}/{}", nid_w, p_w.key);
                                            let live_norm = s
                                                .client
                                                .active_preset
                                                .as_ref()
                                                .and_then(|p| p.graph.find_node(&nid_w))
                                                .and_then(|n| n.params.get(&p_w.key).copied())
                                                .map(|v| norm_from_value(&p_w, v) as f32)
                                                .unwrap_or(norm);

                                            if let Some(next_t) = wheel_target(s, &wkey, live_norm, &w) {
                                                let v = value_from_norm(&p_w, next_t as f64);
                                                s.proto.set_node_param(&mut s.client, &nid_w, &p_w.key, v);
                                                s.request_response_if_needed();
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                        .child(
                                            el().absolute(0.0, 7.0)
                                                .w(track_w)
                                                .h(6.0)
                                                .radius(3.0)
                                                .fill(theme.input())
                                                .border(1.0, theme.border()),
                                        )
                                        .child(
                                            el().absolute(0.0, 7.0)
                                                .w((norm * track_w).max(3.0))
                                                .h(6.0)
                                                .radius(3.0)
                                                .fill(theme.accent()),
                                        )
                                        .child(
                                            el().absolute(thumb_x, 3.0)
                                                .w(14.0)
                                                .h(14.0)
                                                .radius(7.0)
                                                .fill(theme.elevated())
                                                .border(1.5, theme.accent()),
                                        ),
                                )
                                .child(text("B").font(theme.ui_font(9.5, 700.0)).color(theme.accent())),
                        )
                        .child(
                            text(if pct_b <= 0 {
                                "A".to_string()
                            } else if pct_b >= 100 {
                                "B".to_string()
                            } else {
                                format!("{pct_a}% / {pct_b}%")
                            })
                            .font(theme.control_text_style(&theme.skin.value))
                            .color(argb(theme.skin.value.colour)),
                        ),
                    midi_target,
                    midi_label,
                )
            } else {
                param_knob(s, &node.id, p, &short_label, val, theme)
            };

            let cell_w = if is_switch_param(p) {
                (p.name.len().max(val_preview.len()) as f32 * 6.5).clamp(76.0, 118.0)
            } else if wants_picker(p) && !p.labels.is_empty() {
                184.0
            } else if p.unit.eq_ignore_ascii_case("blend") {
                176.0
            } else {
                (p.name.len().max(val_preview.len()) as f32 * 6.5).clamp(78.0, 120.0)
            };
            cell_els.push((cell_w, cell));
        }

        let inner_row_budget = (shell_inner_w - 30.0).max(160.0);
        let mut cells_col = col().gap(10.0).items_center();
        let mut cur_cells = row().gap(12.0).items_center().justify_center();
        let mut cur_cells_w = 0.0_f32;
        let mut cur_cells_n = 0usize;
        let mut widest_row_w = 0.0_f32;

        for (cw, cell) in cell_els {
            if cur_cells_n > 0 && cur_cells_w + 12.0 + cw > inner_row_budget {
                widest_row_w = widest_row_w.max(cur_cells_w);
                cells_col = cells_col.child(cur_cells);
                cur_cells = row().gap(12.0).items_center().justify_center();
                cur_cells_w = 0.0;
                cur_cells_n = 0;
            }

            cur_cells = cur_cells.child(cell);
            cur_cells_w += if cur_cells_n > 0 { 12.0 } else { 0.0 } + cw;
            cur_cells_n += 1;
        }

        if cur_cells_n > 0 {
            widest_row_w = widest_row_w.max(cur_cells_w);
            cells_col = cells_col.child(cur_cells);
        }

        let est_w = widest_row_w + 30.0;

        let redundant_single_title =
            !gname.is_empty() && params.len() == 1 && params[0].name.trim().eq_ignore_ascii_case(gname.trim());
        let mut gbox = col().px(14.0).py(12.0).gap(10.0).items_center();

        if !gname.is_empty() && !redundant_single_title {
            let gtitle = if theme.skin.group_title.upper {
                gname.to_uppercase()
            } else {
                gname
            };
            gbox = gbox.child(
                text(gtitle)
                    .font(theme.control_text_style(&theme.skin.group_title))
                    .color(argb(theme.skin.group_title.colour)),
            );
        }

        gbox = gbox.child(cells_col);
        gbox = apply_control_box(gbox, &theme.skin.group, Some(theme.corner(theme.skin.group.radius)));
        group_cards.push((est_w, gbox));
    }

    // Pack group cards into explicit rows that stay within `shell_inner_w` (never overflowing horizontally).
    let mut rows_col = col().w_full().gap(12.0);
    let mut cur_row = row().w_full().gap(12.0).items_stretch();
    let mut cur_w = 0.0_f32;
    let mut cur_count = 0usize;

    for (est_w, card) in group_cards {
        if cur_count > 0 && cur_w + 12.0 + est_w > shell_inner_w {
            rows_col = rows_col.child(cur_row);
            cur_row = row().w_full().gap(12.0).items_stretch();
            cur_w = 0.0;
            cur_count = 0;
        }

        cur_row = cur_row.child(card);
        cur_w += if cur_count > 0 { 12.0 } else { 0.0 } + est_w;
        cur_count += 1;
    }

    if cur_count > 0 {
        rows_col = rows_col.child(cur_row);
    }

    rows_col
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

fn set_layout_preference_rule(
    s: &mut AppState,
    lookup_key: &str,
    scope: &str,
    layout_id: &str,
    preset_id: &str,
    keyword: &str,
) {
    if scope == "keyword" && keyword.trim().is_empty() {
        return;
    }

    let mut rules = parse_preference_rules(s.client.ext.app_settings.get(app_config::UI_EFFECT_LAYOUT_PREFERENCES));
    rules.retain(|r| {
        if !r.lookup_key.eq_ignore_ascii_case(lookup_key) || r.scope != scope {
            return true;
        }

        match scope {
            "preset" => r.preset_id != preset_id,
            "keyword" => !r.keyword.eq_ignore_ascii_case(keyword),
            _ => false,
        }
    });
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    rules.push(LayoutPreferenceRule {
        id: format!("rule-{now_ms}"),
        lookup_key: lookup_key.to_string(),
        scope: scope.to_string(),
        layout_id: layout_id.to_string(),
        keyword: keyword.to_string(),
        preset_id: preset_id.to_string(),
        preset_name: if scope == "preset" {
            s.client.preset_title()
        } else {
            String::new()
        },
        created_at: now_ms,
    });
    let arr: Vec<serde_json::Value> = rules.iter().map(|r| r.to_json()).collect();
    s.proto.set_app_setting(
        &mut s.client,
        app_config::UI_EFFECT_LAYOUT_PREFERENCES,
        serde_json::Value::Array(arr),
    );
}

/// Custom Effect Layout picker modal (Standard Controls + all available custom layouts + scope selector).
pub fn build_layout_picker_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(node) = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(&s.selected_node_id))
    else {
        return el();
    };
    let info = s.client.find_effect_type(&node.node_type);
    let disp_name = s.client.node_display_name(node);
    let available = available_layouts_for_node(&s.client.ext.layout_library, node);
    let rules = parse_preference_rules(s.client.ext.app_settings.get(app_config::UI_EFFECT_LAYOUT_PREFERENCES));
    let active = resolve_layout_for_node(
        &s.client.ext.layout_library,
        &rules,
        node,
        info,
        &disp_name,
        &s.client.active_preset_id,
    );
    let active_id = active.map(|e| e.layout_id.as_str()).unwrap_or(STANDARD_LAYOUT_ID);
    let chosen_id = if s.layout_picker_selected_id.is_empty() {
        active_id
    } else {
        s.layout_picker_selected_id.as_str()
    };
    let lookup_key = lookup_keys_for_node(node).into_iter().next().unwrap_or_default();
    let matching_rules: Vec<_> = rules
        .iter()
        .filter(|r| r.lookup_key.eq_ignore_ascii_case(&lookup_key))
        .collect();
    let layout_name_for = |id: &str| -> String {
        if id == STANDARD_LAYOUT_ID {
            tr("common.standardControls").to_string()
        } else {
            available
                .iter()
                .find(|e| e.layout_id == id)
                .map(|e| e.layout.name.clone())
                .unwrap_or_else(|| id.to_string())
        }
    };

    let scope_chip = |id: &'static str, lbl: &'static str| {
        let on = s.layout_picker_scope == id;
        let fallback_kw = disp_name
            .split(|c: char| !c.is_alphanumeric())
            .find(|w| w.len() >= 3)
            .map(|w| w.to_lowercase())
            .unwrap_or_default();
        skinned_button(
            &format!("lp/sc/{id}"),
            theme,
            &s.assets,
            if on { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(lbl),
            None,
            24.0,
            10.0,
            false,
            move |s| {
                s.layout_picker_scope = id.to_string();

                if id == "keyword" && s.layout_picker_keyword.text.trim().is_empty() && !fallback_kw.is_empty() {
                    s.layout_picker_keyword = crate::text_field::TextEdit::new(&fallback_kw);
                }
            },
        )
    };

    let mut list = col().w_full().gap(4.0);
    let is_std = chosen_id == STANDARD_LAYOUT_ID;
    list = list.child(
        row()
            .key("lp/opt/standard")
            .role("option")
            .focusable(true)
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(if is_std {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if is_std {
                    set_alpha(theme.accent(), 0.5)
                } else {
                    theme.modal_border()
                },
            )
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.layout_picker_selected_id = STANDARD_LAYOUT_ID.to_string();
            })
            .child(icon_el(
                &s.assets,
                "ui-sliders",
                14.0,
                if is_std {
                    theme.accent()
                } else {
                    theme.modal_text_secondary()
                },
            ))
            .child(
                col()
                    .grow(1.0)
                    .child(
                        text(tr("common.standardControls"))
                            .font(theme.ui_font(12.0, 600.0))
                            .color(if is_std { theme.accent() } else { theme.modal_text() }),
                    )
                    .child(
                        text(tr("effects.defaultAutoGeneratedParameterGroups"))
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                    ),
            )
            .child(if is_std {
                icon_el(&s.assets, "ui-check", 12.0, theme.accent())
            } else {
                el().size(12.0, 12.0)
            }),
    );

    for entry in &available {
        let selected = chosen_id == entry.layout_id;
        let lid = entry.layout_id.clone();
        let thumb = if !entry.layout.thumbnail_data_url.is_empty() {
            s.assets
                .image_data_url(&entry.layout_id, &entry.layout.thumbnail_data_url, 120.0)
        } else {
            None
        };
        list = list.child(
            row()
                .key(format!("lp/opt/{}", entry.layout_id))
                .role("option")
                .focusable(true)
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if selected {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if selected {
                        set_alpha(theme.accent(), 0.5)
                    } else {
                        theme.modal_border()
                    },
                )
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.layout_picker_selected_id = lid.clone();
                })
                .child(if let Some(px) = thumb {
                    el().size(44.0, 28.0)
                        .radius(4.0)
                        .clip_rounded(4.0)
                        .pixels_fit(&px, SurfaceFit::Fill)
                } else {
                    el().size(44.0, 28.0)
                        .radius(4.0)
                        .center()
                        .fill(theme.input())
                        .child(icon_el(&s.assets, "ui-theme", 13.0, theme.accent()))
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(entry.layout.name.as_str())
                                .font(theme.ui_font(12.0, 600.0))
                                .color(if selected { theme.accent() } else { theme.modal_text() })
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{}×{}{}",
                                entry.layout.width as i32,
                                entry.layout.height as i32,
                                if entry.is_factory { tr("common.factory3") } else { "" }
                            ))
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                        ),
                )
                .child(if selected {
                    icon_el(&s.assets, "ui-check", 12.0, theme.accent())
                } else {
                    el().size(12.0, 12.0)
                }),
        );
    }

    let rules_tab_lbl = tr_args("effects.activeRules", &[("count", &matching_rules.len())]);
    let mut card = col()
        .key("lp/card")
        .w(s.fit_w(420.0))
        .h(s.fit_h(480.0))
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(tr("common.effectLayout"))
                                .font(theme.title_font(14.0))
                                .color(theme.modal_text()),
                        )
                        .child(
                            text(&disp_name)
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.modal_text_muted())
                                .truncate(),
                        ),
                )
                .child(
                    skinned_button(
                        "lp/close",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(24.0),
                        24.0,
                        12.0,
                        false,
                        |s| s.layout_picker_open = false,
                    )
                    .help(tr("common.close")),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "lp/tab/layout",
                    theme,
                    &s.assets,
                    if s.layout_picker_tab == 0 {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr_upper("common.layout")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| s.layout_picker_tab = 0,
                ))
                .child(skinned_button(
                    "lp/tab/rules",
                    theme,
                    &s.assets,
                    if s.layout_picker_tab == 1 {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(&rules_tab_lbl),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| s.layout_picker_tab = 1,
                )),
        );

    if s.layout_picker_tab == 0 {
        if matching_rules.is_empty() {
            card = card.child(
                text(tr("layouts.noLayoutPreferenceSetShowing"))
                    .font(theme.ui_font(10.5, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap(),
            );
        }

        card = card.child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .flex_wrap()
                .child(
                    text(tr("effects.applyTo"))
                        .font(theme.ui_font(9.0, 700.0).tracking(0.7))
                        .color(theme.modal_text_muted()),
                )
                .child(scope_chip("effectType", tr("effects.allOfThisEffect")))
                .child(scope_chip("preset", tr("effects.thisPreset")))
                .child(scope_chip("keyword", tr("layouts.ampsFxMatchingAKeyword"))),
        );

        if s.layout_picker_scope == "keyword" {
            let sugg_tokens: Vec<String> = disp_name
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 3)
                .map(|w| w.to_lowercase())
                .take(5)
                .collect();
            let mut kw_col = col().w_full().gap(4.0).child(
                row()
                    .w_full()
                    .h(28.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.layout_picker_keyword, theme.ui_font(11.5, 400.0))
                            .single_line()
                            .label(tr("effects.matchKeyword"))
                            .placeholder(tr("effects.matchModelNodeNameKeyword"), theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.layout_picker_keyword),
                    ),
            );

            if !sugg_tokens.is_empty() {
                let mut srow = row().w_full().gap(4.0).flex_wrap();

                for tok in sugg_tokens {
                    let tc = tok.clone();
                    srow = srow.child(skinned_button(
                        &format!("lp/kw/{tok}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(&tok),
                        None,
                        20.0,
                        9.0,
                        false,
                        move |s| {
                            s.layout_picker_keyword = crate::text_field::TextEdit::new(&tc);
                        },
                    ));
                }

                kw_col = kw_col.child(srow);
            }

            card = card.child(kw_col);
        }

        card = card.child(
            col()
                .key("lp/scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        );

        let lk_apply = lookup_key.clone();
        let chosen_apply = chosen_id.to_string();
        let kw_empty = s.layout_picker_scope == "keyword" && s.layout_picker_keyword.text.trim().is_empty();
        card = card.child(
            row()
                .w_full()
                .pt(4.0)
                .gap(6.0)
                .center_y()
                .child(spacer())
                .child(skinned_button(
                    "lp/apply",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-check"),
                    Some(tr("common.apply")),
                    None,
                    26.0,
                    11.0,
                    kw_empty,
                    move |s| {
                        let sc = s.layout_picker_scope.clone();
                        let pid = s.client.active_preset_id.clone();
                        let kw = s.layout_picker_keyword.text.trim().to_string();
                        set_layout_preference_rule(s, &lk_apply, &sc, &chosen_apply, &pid, &kw);
                        s.layout_picker_open = false;
                    },
                )),
        );
    } else {
        let mut rcol = col().w_full().gap(4.0);

        if matching_rules.is_empty() {
            rcol = rcol.child(
                el().w_full().py(18.0).center().child(
                    text(tr("layouts.noSavedRulesForThis"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.modal_text_muted())
                        .wrap(),
                ),
            );
        } else {
            rcol = rcol.child(
                text(tr_args("effects.activeRules", &[("count", &matching_rules.len())]))
                    .font(theme.ui_font(8.5, 700.0).tracking(0.8))
                    .color(theme.modal_text_muted()),
            );

            for (ri, r) in matching_rules.iter().enumerate() {
                let rk = r.lookup_key.clone();
                let rsc = r.scope.clone();
                let rkw = r.keyword.clone();
                let rpid = r.preset_id.clone();
                let friendly_layout = layout_name_for(&r.layout_id);

                let desc = match r.scope.as_str() {
                    "preset" => tr_args("effects.preset", &[("layoutId", &friendly_layout)]),
                    "keyword" => tr_args(
                        "effects.keyword2",
                        &[("keyword", &r.keyword), ("layoutId", &friendly_layout)],
                    ),
                    _ => tr_args("effects.default", &[("layoutId", &friendly_layout)]),
                };

                rcol = rcol.child(
                    row()
                        .key(format!("lp/rule/{ri}"))
                        .w_full()
                        .px(8.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(5.0)
                        .fill(theme.modal_bg_raised())
                        .child(
                            text(desc)
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.modal_text_secondary())
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        )
                        .child(
                            skinned_button(
                                &format!("lp/rule-rm/{ri}"),
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                Some("ui-close"),
                                None,
                                Some(18.0),
                                18.0,
                                9.0,
                                false,
                                move |s| {
                                    let mut cur = parse_preference_rules(
                                        s.client.ext.app_settings.get(app_config::UI_EFFECT_LAYOUT_PREFERENCES),
                                    );
                                    cur.retain(|x| {
                                        !(x.lookup_key == rk
                                            && x.scope == rsc
                                            && x.keyword == rkw
                                            && x.preset_id == rpid)
                                    });
                                    let arr: Vec<serde_json::Value> = cur.iter().map(|x| x.to_json()).collect();
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::UI_EFFECT_LAYOUT_PREFERENCES,
                                        json!(arr),
                                    );
                                },
                            )
                            .help(tr("common.remove")),
                        ),
                );
            }
        }

        card = card.child(
            col()
                .key("lp/rules-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rcol),
        );
    }

    if s.client.ext.feature_enabled("effectLayouts") {
        let et_des = node.node_type.clone();
        let bid_des = node.config.get("blendId").cloned().unwrap_or_default();
        let nm_des = tr_args("effects.custom", &[("node", &s.client.node_display_name(node))]);
        card = card.child(
            row()
                .w_full()
                .pt(6.0)
                .gap(6.0)
                .child(skinned_button(
                    "lp/design",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-edit"),
                    Some(tr("effects.openLayoutDesigner")),
                    None,
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.layout_picker_open = false;
                        crate::ui::designers::open_layout_designer_for(s, &et_des, &bid_des, "", &nm_des);
                    },
                ))
                .child(skinned_button(
                    "lp/import",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-folder"),
                    Some(tr("common.import")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.import_effect_layout("import-layout");
                    },
                )),
        );
    }

    el().key("lp/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.layout_picker_open = false)
        .child(card)
}

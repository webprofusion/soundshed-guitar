#![allow(dead_code)]

use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::layouts::{
    LayoutPreferenceRule, STANDARD_LAYOUT_ID, available_layouts_for_node, lookup_keys_for_node, parse_preference_rules,
    resolve_layout_for_node,
};
use crate::model::*;
use crate::name_order::compare_names;
use crate::theme::{Theme, apply_control_box, argb, backdrop_layers, node_class_accent, set_alpha};
use crate::ui::custom_effects;
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::layout_view;
use crate::ui::plots;
use crate::ui::widgets::{
    ButtonLook, dressed, dropdown, icon_el, param_knob, segmented, skinned_button, toggle_switch, wheel_target,
    with_midi_learn,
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

    let cat_alias = s.assets.presentation.alias_category(&info.category);
    let node_class = s.assets.presentation.node_class(&info.category);
    let accent = node_class_accent(node_class);

    // Header bar (matching nq-ref-dark.png!)
    let header = build_effect_header(s, node, info, &cat_alias, accent, theme);

    // Check if a custom effect layout is active for this node!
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

    // Equipment artwork on left when stage is wide enough (prefer loaded capture imageUrl like WebView visualization.ts)
    let stage_w = if wide {
        s.viewport[0] - 28.0
    } else {
        s.viewport[0] - 84.0
    };
    let capture_px = node
        .resource_at(0)
        .and_then(|r| s.client.find_library_resource(&r.resource_type, &r.resource_id))
        .filter(|lib| !lib.image_url.is_empty())
        .and_then(|lib| s.assets.remote_image(&lib.image_url, 320.0));
    let equip_px = capture_px.or_else(|| {
        s.assets
            .presentation
            .equipment_image(&node.node_type, &info.category)
            .and_then(|rel| s.assets.image_sized(&rel, 280.0, 1.5))
    });
    let is_ir_cab = node.node_type.eq_ignore_ascii_case(GUID_IR_CAB);
    let show_art = active_layout.is_none() && !is_ir_cab && equip_px.is_some() && stage_w >= 760.0;

    // Right controls column
    let mut controls_col = col().grow(1.0).min_w(0.0).gap(12.0);

    // 1. Resource slot(s): Model (NAM), Reverb IR, or exposed composite slots
    //    (IR Cab, Hosted Plugin, and Custom WASM render their own dedicated resource selectors below)
    let has_custom_res_ui = is_ir_cab
        || node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_PLUGIN_HOST)
        || node.node_type.eq_ignore_ascii_case(crate::model_ext::GUID_WASM_HOST);

    if !has_custom_res_ui {
        if let Some(res_section) = build_resource_slots(s, node, info, theme) {
            controls_col = controls_col.child(res_section);
        }
    }

    // 2. WebView specialized custom effect panel (IR A/B + Alignment, Graphic EQ vertical rack,
    //    Gate Noise Floor Learn, Multiband crossover plot, Signal Analyzer, 3D Spatializer, Mixer inputs)
    let (custom_panel, replace_params) = custom_effects::build_custom_effect_section(s, node, info, theme);

    // 3. Main / Advanced underline tabs (if effect has BOTH main and advanced parameters and doesn't replace params)
    let has_main = info.parameters.iter().any(|p| !p.advanced);
    let has_advanced = info.parameters.iter().any(|p| p.advanced);

    if !replace_params && has_main && has_advanced {
        controls_col = controls_col.child(build_main_advanced_tabs(s, theme));
    }

    // 4. Dedicated DSP visualisation plot (EQ curve, Cab response, Pickup Match)
    if let Some(viz) = plots::build_effect_visualisation(s, node, info, theme) {
        controls_col = controls_col.child(viz);
    }

    if let Some(cp) = custom_panel {
        controls_col = controls_col.child(cp);
    }

    // 5. Splitter branches control
    if is_splitter_type(&node.node_type) {
        controls_col = controls_col.child(build_splitter_controls(s, node, theme));
    }

    // 6. Parameter groups (LEVEL, TONE, etc. inside inset ControlBox group cards!)
    if !replace_params {
        controls_col = controls_col.child(build_parameter_groups(s, node, info, show_art, theme));
    }

    let body = if let Some(entry) = active_layout {
        let avail = (stage_w - 56.0).clamp(360.0, 912.0);
        let default_el = if entry.layout.use_default_controls {
            if entry.layout.default_controls_main_only {
                Some(build_parameter_groups(s, node, info, false, theme).w_full())
            } else {
                Some(controls_col.w_full())
            }
        } else {
            None
        };
        layout_view::build_custom_layout_view(s, node, info, &entry.layout, avail, theme, default_el)
    } else if show_art {
        let px = equip_px.unwrap();
        let art_w = if stage_w >= 1040.0 { 268.0 } else { 220.0 };
        let mut art_frame = el()
            .w(art_w)
            .h(256.0)
            .clip_rounded(theme.skin.art.radius.max(8.0))
            .child(el().w(art_w).h(256.0).pixels_fit(&px, SurfaceFit::Fill));
        art_frame = apply_control_box(art_frame, &theme.skin.art, Some(theme.skin.art.radius.max(8.0)));

        row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(art_frame)
            .child(controls_col)
    } else {
        controls_col.w_full()
    };

    let has_cheeks = theme.skin.cheek_width > 0.5;
    let shell_radius = if has_cheeks {
        0.0
    } else {
        theme.skin.shell.radius.max(10.0)
    };

    let mut panel = col()
        .key(format!("effect-shell/{}", node.id))
        .grow(1.0)
        .min_w(448.0)
        .max_w(940.0)
        .padding(14.0)
        .gap(12.0);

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
            .max_w(940.0 + cw * 2.0)
            .items_stretch()
            .child(left_cheek)
            .child(panel)
            .child(right_cheek)
    } else {
        row().w_full().max_w(940.0).child(panel)
    }
}

fn build_boundary_editor(s: &AppState, theme: &Theme, is_input: bool) -> El {
    let nid = if is_input { INPUT_NODE_ID } else { OUTPUT_NODE_ID };
    let title = if is_input {
        tr("effects.inputStage")
    } else {
        tr("effects.outputStage")
    };
    let trim = boundary_gain_param();
    let cur_val = s
        .client
        .active_preset
        .as_ref()
        .and_then(|p| p.graph.find_node(nid))
        .map(|n| n.param(BOUNDARY_GAIN_PARAM, 0.0))
        .unwrap_or(0.0);

    let mut group = col()
        .padding(14.0)
        .gap(10.0)
        .items_center()
        .child(
            text(tr_upper("common.level"))
                .font(theme.control_text_style(&theme.skin.group_title))
                .color(argb(theme.skin.group_title.colour)),
        )
        .child(param_knob(s, nid, &trim, tr("common.gain2"), cur_val, theme));
    group = apply_control_box(group, &theme.skin.group, None);

    let mut panel = col()
        .w(480.0)
        .padding(16.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(el().size(8.0, 8.0).radius(4.0).fill(theme.success()))
                .child(
                    text(title)
                        .font(theme.title_font(15.0))
                        .color(argb(theme.t().effect_shell_title_ink)),
                ),
        )
        .child(group);
    panel = apply_control_box(panel, &theme.skin.shell, Some(theme.skin.shell.radius.max(10.0)));
    panel
}

fn build_effect_header(
    s: &AppState,
    node: &GraphNode,
    info: &EffectTypeInfo,
    cat_alias: &str,
    accent: Color,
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

    // Live signal LED (bright red/orange when active like nq-ref-dark.png, or green when audio flowing)
    let led_col = {
        let (off, clip, on, idle) = (
            set_alpha(theme.text_muted(), 0.3),
            theme.error(),
            theme.success(),
            set_alpha(theme.accent(), 0.7),
        );
        let (node_id, enabled) = (node.id.clone(), node.enabled);
        move |t: &TelemetryState| {
            let reading = t.nodes.get(&node_id).copied().unwrap_or_default();

            if !enabled {
                off
            } else if reading.clipped {
                clip
            } else if reading.peak_db > -60.0 {
                on
            } else {
                idle
            }
        }
    };
    let led_glow = {
        let led_col = led_col.clone();
        s.live_levels
            .color("eff/led-glow", &s.client.telemetry, move |t| set_alpha(led_col(t), 0.7))
    };
    let led_fill = s.live_levels.color("eff/led", &s.client.telemetry, led_col);

    let nid_toggle = node.id.clone();
    let nid_replace = node.id.clone();
    let cur_enabled = node.enabled;

    let is_renaming = s.effect_rename_node_id.as_deref() == Some(node.id.as_str());
    let nid_ren_open = node.id.clone();
    let nid_ren_save = node.id.clone();
    let nid_ren_sub = node.id.clone();
    let disp_for_edit = disp_name.clone();

    let title_row = if is_renaming {
        row()
            .center_y()
            .gap(6.0)
            .child(
                row()
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.accent())
                    .child(
                        text_input(&s.effect_rename_edit, theme.ui_font(12.5, 600.0))
                            .single_line()
                            .label(tr("common.effectName"))
                            .color(theme.text())
                            .w(210.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.effect_rename_edit)
                            .on_submit(move |s: &mut AppState, _tx| {
                                let t = s.effect_rename_edit.text.trim().to_string();
                                s.proto.rename_node(&mut s.client, &nid_ren_sub, &t);
                                s.client.active_preset_dirty = true;
                                s.effect_rename_node_id = None;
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
            .center_y()
            .gap(6.0)
            .child(
                text(&disp_name)
                    .font(theme.title_font(14.5))
                    .color(argb(theme.t().effect_shell_title_ink))
                    .truncate(),
            )
            .child(
                el().key("eff/ren-btn")
                    .size(20.0, 20.0)
                    .center()
                    .radius(4.0)
                    .hover_fill(set_alpha(theme.text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.effect_rename_node_id = Some(nid_ren_open.clone());
                        s.effect_rename_edit = crate::text_field::TextEdit::new(&disp_for_edit);
                    })
                    .child(icon_el(&s.assets, "ui-pencil", 12.0, theme.text_muted())),
            )
    };

    let left = row()
        .center_y()
        .gap(10.0)
        .grow(1.0)
        .min_w(0.0)
        .child(
            el().size(9.0, 9.0)
                .radius(4.5)
                .fill(led_fill.get())
                .live_fill(&led_fill)
                .shadow(0.0, 7.0, led_glow.get())
                .live_shadow(&led_glow),
        )
        .child(
            col().grow(1.0).min_w(0.0).gap(2.0).child(title_row).child(
                row()
                    .center_y()
                    .gap(6.0)
                    .child(
                        text(subtitle)
                            .font(theme.ui_font(9.5, 600.0).tracking(0.8))
                            .color(theme.text_muted())
                            .truncate(),
                    )
                    .child(if !arch_badge.is_empty() {
                        el().px(5.0)
                            .py(1.0)
                            .radius(3.0)
                            .fill(set_alpha(accent, 0.18))
                            .border(1.0, set_alpha(accent, 0.45))
                            .child(text(arch_badge).font(theme.ui_font(8.0, 700.0)).color(accent))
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

    // Center live peak meter rail (WebView `.default-effect-shell-rail`)
    let rail = {
        let (clip, hot, ok) = (theme.error(), theme.warning(), theme.success());
        let id = node.id.clone();
        s.live_levels.shape("eff/peak-rail", &s.client.telemetry, move |t, sh| {
            let reading = t.nodes.get(&id).copied().unwrap_or_default();
            let w = 88.0 * ((reading.peak_db + 48.0) / 48.0).clamp(0.0, 1.0) as f32;
            let sh = sh.view_box(88.0, 7.0);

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
            let x1 = (w - 3.5).max(3.5);
            sh.line([3.5, 3.5], [x1, 3.5], 7.0, LineCap::Round, col)
        })
    };
    let nid_watch = node.id.clone();
    let peak_rail = el()
        .key("eff/peak-rail")
        .w(88.0)
        .h(7.0)
        .radius(3.5)
        .fill(set_alpha(theme.text(), 0.08))
        .border(1.0, set_alpha(theme.text(), 0.1))
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.effect_dsp_drawer_open = !s.effect_dsp_drawer_open;

            if s.effect_dsp_drawer_open {
                s.proto.watch_loudness("preset", &nid_watch);
            } else {
                s.proto.stop_loudness_watch(0);
            }
        })
        .child(canvas_live(&rail).size(88.0, 7.0));

    let show_channels = s.client.ext.setting_bool(
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL,
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL_DEFAULT,
    );
    let nid_ch = node.id.clone();
    let cur_ch = node.channel_mode.clone();

    let available_layouts = available_layouts_for_node(&s.client.ext.layout_library, node);
    let pref_rules = parse_preference_rules(s.client.ext.app_settings.get(app_config::UI_EFFECT_LAYOUT_PREFERENCES));
    let active_layout = resolve_layout_for_node(
        &s.client.ext.layout_library,
        &pref_rules,
        node,
        Some(info),
        &disp_name,
        &s.client.active_preset_id,
    );

    let mut right = row()
        .center_y()
        .gap(7.0)
        .child(peak_rail)
        .child(skinned_button(
            "eff/replace",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-more"),
            None,
            Some(26.0),
            26.0,
            14.0,
            false,
            move |s| {
                s.close_all_popovers();
                s.effect_picker = Some(PickerTarget::ReplaceNode(nid_replace.clone()));
            },
        ))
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

    if show_channels {
        let ch_lbl = match cur_ch.as_str() {
            "mono" => tr("common.mono"),
            "monoLeft" => tr("effects.monoL"),
            "monoRight" => tr("effects.monoR"),
            _ => tr("effects.follow"),
        };

        right = right.child(skinned_button(
            "eff/ch-mode",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(ch_lbl),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                let next = match cur_ch.as_str() {
                    "mono" => "monoLeft",
                    "monoLeft" => "monoRight",
                    "monoRight" => "",
                    _ => "mono",
                };

                s.proto.set_node_channel_mode(&mut s.client, &nid_ch, next);
            },
        ));
    }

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
                |s| {
                    let open = !s.layout_picker_open;
                    s.close_all_popovers();
                    s.layout_picker_open = open;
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
                None,
                Some(tr("effects.presets")),
                None,
                26.0,
                11.5,
                false,
                |s| {
                    let open = !s.effect_presets_menu_open;
                    s.close_all_popovers();
                    s.effect_presets_menu_open = open;
                },
            )
            // The popover opens under this button, as the WebView's.
            .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
                s.anchor_rects.insert("eff/presets".to_string(), r);
                tx.live_only();
            }),
        );
    }

    right = right.child(with_midi_learn(
        toggle_switch(&format!("eff/on/{}", node.id), theme, cur_enabled, true, move |s| {
            s.proto.set_node_bypassed(&mut s.client, &nid_toggle, cur_enabled);
        }),
        format!("node.{}.bypassed|id:{}", node.node_type, node.id),
        tr_args("effects.bypass", &[("dispName", &disp_name)]),
    ));

    row().w_full().center_y().gap(10.0).child(left).child(right)
}

fn build_resource_slots(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, theme: &Theme) -> Option<El> {
    // Collect slots to render: (label, resource_type, slot_index, optional exposedResourceId).
    let mut slots: Vec<(String, String, i32, Option<String>)> = Vec::new();

    if node.node_type.eq_ignore_ascii_case(GUID_IR_CAB) {
        slots.push((tr("common.irA").to_string(), "ir".to_string(), 0, None));
        slots.push((tr("common.irB").to_string(), "ir".to_string(), 1, None));
    } else if !info.exposed_resources.is_empty() {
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
            "ir" => tr_upper("effects.impulseResponse"),
            _ => tr_upper("common.resource"),
        };

        slots.push((label.to_string(), rtype, 0, None));
    }

    if slots.is_empty() {
        return None;
    }

    let mut container = col().w_full().gap(8.0);

    for (label, rtype, idx, exposed_res_id) in slots {
        let cur_ref = node.resource_at(idx.max(0) as usize);
        let cur_id = cur_ref.map(|r| r.resource_id.clone()).unwrap_or_default();
        let display_name = cur_ref
            .and_then(|r| {
                s.client
                    .find_library_resource(&r.resource_type, &r.resource_id)
                    .map(|lr| lr.name.clone())
                    .or_else(|| {
                        if !r.file_path.is_empty() {
                            std::path::Path::new(&r.file_path)
                                .file_stem()
                                .and_then(|st| st.to_str())
                                .map(|st| st.to_string())
                        } else if !r.resource_id.is_empty() {
                            Some(r.resource_id.clone())
                        } else {
                            None
                        }
                    })
            })
            .unwrap_or_else(|| tr_args("common.select3", &[("label", &label.to_lowercase())]));

        // Prev/next step through the slot's category (pedal, amp, full rig, cab, reverb), as the WebView does.
        let all_list = s.client.resources.get(&rtype).map(Vec::as_slice).unwrap_or_default();
        let hint = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| crate::model_ext::resource_slot_category_hint(&p.graph, node, &info.category, &rtype));
        let slot_category = crate::model_ext::resource_slot_category(all_list, hint, &cur_id);
        let list = crate::model_ext::resource_slot_nav_list(all_list, hint, &cur_id);
        let has_list = !list.is_empty();
        let pos = list.iter().position(|r| r.id == cur_id).unwrap_or(0);
        let step = |by: usize| list.get((pos + by) % list.len().max(1)).map(|r| r.id.clone());
        let prev_id = step(list.len().saturating_sub(1));
        let next_id = step(1);

        let nid_prev = node.id.clone();
        let rt_prev = rtype.clone();

        let nid_next = node.id.clone();
        let rt_next = rtype.clone();

        let nid_open = node.id.clone();
        let rt_open = rtype.clone();
        let cid_open = cur_id.clone();
        let cat_open = slot_category;

        let nid_clear = node.id.clone();
        let rt_clear = rtype.clone();
        let nid_browse = node.id.clone();
        let rt_browse = rtype.clone();

        let slot_row = col()
            .w_full()
            .gap(5.0)
            .child(
                text(label)
                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(skinned_button(
                        &format!("res/prev/{}/{idx}", node.id),
                        theme,
                        &s.assets,
                        ButtonLook::Soft,
                        Some("ui-prev"),
                        None,
                        Some(28.0),
                        28.0,
                        14.0,
                        !has_list,
                        move |s| {
                            if let Some(new_id) = &prev_id {
                                s.proto
                                    .set_node_resource(&mut s.client, &nid_prev, &rt_prev, new_id, idx);
                                s.request_response_if_needed();
                            }
                        },
                    ))
                    .child(
                        row()
                            .key(format!("res/field/{}/{idx}", node.id))
                            .grow(1.0)
                            .min_w(0.0)
                            .h(28.0)
                            .px(10.0)
                            .gap(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(set_alpha(theme.accent(), 0.12))
                            .border(1.0, set_alpha(theme.accent(), 0.55))
                            .hover_border(theme.accent())
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                s.close_all_popovers();
                                s.resource_search = crate::text_field::TextEdit::new("");
                                s.resource_picker = Some(ResourcePickerState {
                                    node_id: nid_open.clone(),
                                    resource_type: rt_open.clone(),
                                    resource_index: idx,
                                    search: String::new(),
                                    category: cat_open.clone(),
                                    original_resource_id: cid_open.clone(),
                                });
                            })
                            .child(
                                text(display_name)
                                    .font(theme.ui_font(12.0, 500.0))
                                    .color(theme.text())
                                    .truncate()
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(icon_el(&s.assets, "ui-chevron-down", 11.0, theme.text_muted())),
                    )
                    .child(skinned_button(
                        &format!("res/next/{}/{idx}", node.id),
                        theme,
                        &s.assets,
                        ButtonLook::Soft,
                        Some("ui-next"),
                        None,
                        Some(28.0),
                        28.0,
                        14.0,
                        !has_list,
                        move |s| {
                            if let Some(new_id) = &next_id {
                                s.proto
                                    .set_node_resource(&mut s.client, &nid_next, &rt_next, new_id, idx);
                                s.request_response_if_needed();
                            }
                        },
                    ))
                    .child(skinned_button(
                        &format!("res/browse/{}/{idx}", node.id),
                        theme,
                        &s.assets,
                        ButtonLook::Soft,
                        Some("ui-folder"),
                        None,
                        Some(28.0),
                        28.0,
                        13.0,
                        false,
                        move |s| {
                            s.proto.browse_node_resource_with_exposed(
                                &nid_browse,
                                &rt_browse,
                                idx,
                                exposed_res_id.as_deref(),
                            );
                        },
                    ))
                    .child(skinned_button(
                        &format!("res/clear/{}/{idx}", node.id),
                        theme,
                        &s.assets,
                        ButtonLook::Soft,
                        Some("ui-close"),
                        None,
                        Some(28.0),
                        28.0,
                        12.0,
                        cur_id.is_empty(),
                        move |s| {
                            s.proto.set_node_resource(&mut s.client, &nid_clear, &rt_clear, "", idx);
                            s.request_response_if_needed();
                        },
                    )),
            );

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

    let mut card = row()
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .center_y()
        .child(
            text(tr_upper("effects.parallelBranches2"))
                .font(theme.control_text_style(&theme.skin.group_title))
                .color(argb(theme.skin.group_title.colour)),
        )
        .child(spacer())
        .child(chips);
    card = apply_control_box(card, &theme.skin.group, None);
    card
}

/// Groups parameters by `param.group` (preserving encounter order) into inset `ControlBox` group cards
/// matching `nq-ref-dark.png` (e.g., `LEVEL` box + `TONE` box side-by-side!).
fn build_parameter_groups(s: &AppState, node: &GraphNode, info: &EffectTypeInfo, show_art: bool, theme: &Theme) -> El {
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

    let shell_inner_w = (s.viewport[0] - if s.is_wide() { 112.0 } else { 152.0 }).clamp(420.0, 900.0)
        - if show_art { 290.0 } else { 0.0 };
    let max_cells_per_row = ((shell_inner_w - 36.0) / 76.0).floor().max(2.0) as usize;

    let mut group_cards: Vec<(f32, El)> = Vec::new();

    for gname in group_order {
        let Some(params) = groups.get(&gname) else { continue };
        let mut cell_els: Vec<El> = Vec::with_capacity(params.len());

        for p in params {
            let val = node.param(&p.key, p.default_value);
            let short_label = name_in_group(&p.name, &gname);

            let midi_target = format!("node.{}.{}|id:{}", node.node_type, p.key, node.id);
            let midi_label = format!("{} · {}", s.client.node_display_name(node), short_label);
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
                                            let wkey = format!("geq-w/{}/{}", nid_w, p_w.key);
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
                            text(format!("{pct_a}% / {pct_b}%"))
                                .font(theme.control_text_style(&theme.skin.value))
                                .color(argb(theme.skin.value.colour)),
                        ),
                    midi_target,
                    midi_label,
                )
            } else {
                param_knob(s, &node.id, p, &short_label, val, theme)
            };

            cell_els.push(cell);
        }

        let per_row = cell_els.len().min(max_cells_per_row).max(1);
        let est_w = (per_row as f32) * 76.0 + 36.0;

        let mut cells_col = col().gap(10.0).items_center();
        let mut iter = cell_els.into_iter();

        loop {
            let mut r = row().gap(12.0).items_center().justify_center();
            let mut n = 0;

            for _ in 0..max_cells_per_row {
                if let Some(c) = iter.next() {
                    r = r.child(c);
                    n += 1;
                }
            }

            if n == 0 {
                break;
            }

            cells_col = cells_col.child(r);
        }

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
        gbox = apply_control_box(gbox, &theme.skin.group, None);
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

/// Resource Picker modal (NAM Models / IR Cabinets / Reverb IRs) supporting both
/// Imported Library and Indexed Local Folders (`queryLocalIndex`, 20,000+ files).
pub fn build_resource_picker_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(rp) = s.resource_picker.clone() else {
        return el();
    };
    let query = s.resource_search.text.to_lowercase();
    let idx_total = s.client.ext.local_index.total_entries;

    let mut rows = col().w_full().gap(3.0);
    let shown_count: usize;

    let show_t3k_tab =
        s.client.ext.feature_enabled("tone3000") && (rp.resource_type == "nam" || rp.resource_type == "ir");
    let active_tab = if s.resource_picker_tab == 2 && !show_t3k_tab {
        0
    } else {
        s.resource_picker_tab
    };

    if active_tab == 2 {
        shown_count = s.client.ext.t3k_tones.len();

        if s.client.ext.t3k_loading {
            rows = rows.child(
                el().w_full().py(32.0).center().child(
                    text(tr("effects.searchingTone3000"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        } else if !s.client.ext.t3k_error.is_empty() {
            rows = rows.child(
                el().w_full().py(24.0).px(12.0).center().child(
                    text(s.client.ext.t3k_error.as_str())
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.warning())
                        .wrap(),
                ),
            );
        } else if s.client.ext.t3k_tones.is_empty() {
            rows = rows.child(
                el().w_full().py(32.0).center().child(
                    text(tr("effects.noTone3000TonesFoundTry"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        } else {
            for tone in &s.client.ext.t3k_tones {
                let is_exp = s.rp_t3k_expanded_tone_id.as_deref() == Some(tone.id.as_str());
                let tid_toggle = tone.id.clone();
                let need_models = tone.models.is_empty();
                let meta = [
                    if tone.creator.is_empty() {
                        String::new()
                    } else {
                        tr_args("common.by", &[("author", &tone.creator)])
                    },
                    tone.gear.clone(),
                    if tone.downloads > 0 {
                        tr_args("effects.dls", &[("downloads", &tone.downloads)])
                    } else {
                        String::new()
                    },
                ]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");

                let mut tone_box = col()
                    .key(format!("rp-t3k/tone/{}", tone.id))
                    .w_full()
                    .radius(7.0)
                    .fill(if is_exp { theme.modal_bg_raised() } else { theme.input() })
                    .border(
                        1.0,
                        if is_exp {
                            set_alpha(theme.accent(), 0.45)
                        } else {
                            theme.modal_border()
                        },
                    );

                let head = row()
                    .key(format!("rp-t3k/hdr/{}", tone.id))
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .gap(8.0)
                    .center_y()
                    .cursor(Cursor::Pointer)
                    .hover_fill(set_alpha(theme.modal_text(), 0.05))
                    .on_press(move |s: &mut AppState| {
                        if s.rp_t3k_expanded_tone_id.as_deref() == Some(tid_toggle.as_str()) {
                            s.rp_t3k_expanded_tone_id = None;
                        } else {
                            s.rp_t3k_expanded_tone_id = Some(tid_toggle.clone());

                            if need_models {
                                s.proto.fetch_tone3000_models(&tid_toggle);
                            }
                        }
                    })
                    .child(icon_el(
                        &s.assets,
                        if is_exp { "ui-chevron-down" } else { "ui-chevron-right" },
                        10.0,
                        theme.modal_text_muted(),
                    ))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(tone.title.as_str())
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.modal_text())
                                    .truncate(),
                            )
                            .child(
                                text(meta)
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.modal_text_muted())
                                    .truncate(),
                            ),
                    )
                    .child(if !tone.architecture.is_empty() {
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.accent(), 0.16))
                            .child(
                                text(tone.architecture.as_str())
                                    .font(theme.ui_font(9.0, 700.0))
                                    .color(theme.accent()),
                            )
                    } else {
                        el()
                    });

                tone_box = tone_box.child(head);

                if is_exp {
                    let mut mlist = col().w_full().px(10.0).pb(8.0).gap(4.0);

                    if tone.models.is_empty() {
                        mlist = mlist.child(
                            text(tr("common.loadingModels2"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.modal_text_muted()),
                        );
                    } else {
                        for m in &tone.models {
                            let rtype = rp.resource_type.clone();
                            let rtype_imp = rp.resource_type.clone();
                            let nid_prev = rp.node_id.clone();
                            let nid_imp = rp.node_id.clone();
                            let ridx = rp.resource_index;
                            let mid = m.id.clone();
                            let mid_imp = m.id.clone();
                            let mname = m.name.clone();
                            let mname_imp = m.name.clone();
                            let murl = m.download_url.clone();
                            let murl_imp = m.download_url.clone();
                            let creator = tone.creator.clone();
                            let gear = tone.gear.clone();
                            let tone_clone = tone.clone();
                            let model_clone = m.clone();
                            let arch_txt = if !m.architecture.is_empty() {
                                m.architecture.as_str()
                            } else {
                                tone.architecture.as_str()
                            };
                            mlist = mlist.child(
                                row()
                                    .key(format!("rp-t3k/m/{}", m.id))
                                    .w_full()
                                    .px(8.0)
                                    .py(5.0)
                                    .gap(6.0)
                                    .center_y()
                                    .radius(5.0)
                                    .fill(theme.surface())
                                    .border(1.0, theme.modal_border())
                                    .child(
                                        text(m.name.as_str())
                                            .font(theme.ui_font(11.0, 500.0))
                                            .color(theme.modal_text())
                                            .truncate()
                                            .grow(1.0)
                                            .min_w(0.0),
                                    )
                                    .child(if !arch_txt.is_empty() {
                                        el().px(5.0)
                                            .py(1.0)
                                            .radius(3.0)
                                            .fill(set_alpha(theme.accent(), 0.14))
                                            .child(text(arch_txt).font(theme.ui_font(8.5, 700.0)).color(theme.accent()))
                                    } else {
                                        el()
                                    })
                                    .child(skinned_button(
                                        &format!("rp-t3k/prev/{}", m.id),
                                        theme,
                                        &s.assets,
                                        ButtonLook::Edged,
                                        Some("ui-play"),
                                        Some(tr("common.preview")),
                                        None,
                                        22.0,
                                        9.5,
                                        murl.is_empty() || s.resource_picker_for_cab_match,
                                        move |s| {
                                            s.client.ext.t3k_preview_active = true;
                                            s.client.ext.t3k_preview_node_id = nid_prev.clone();
                                            s.client.ext.t3k_preview_name = mname.clone();
                                            s.proto.send(
                                                "previewRemoteResource",
                                                json!({
                                                    "resourceType": rtype,
                                                    "tempResourceId": format!("preview:tone3000:{mid}"),
                                                    "nodeId": nid_prev,
                                                    "resourceIndex": ridx,
                                                    "url": murl,
                                                    "name": mname,
                                                    "source": "tone3000",
                                                    "sourceId": mid,
                                                    "creator": creator,
                                                    "gear": gear,
                                                }),
                                            );
                                            s.client.set_toast(tr_args("effects.previewing", &[("mname", &mname)]));
                                        },
                                    ))
                                    .child(skinned_button(
                                        &format!("rp-t3k/load/{}", m.id),
                                        theme,
                                        &s.assets,
                                        ButtonLook::Primary,
                                        None,
                                        Some(tr("common.load")),
                                        None,
                                        22.0,
                                        9.5,
                                        murl_imp.is_empty(),
                                        move |s| {
                                            let req_id = format!("rp-t3k-load-{mid_imp}");
                                            s.client.ext.pending_resource_assign =
                                                Some(crate::model_ext::PendingResourceAssign {
                                                    request_id: req_id.clone(),
                                                    node_id: nid_imp.clone(),
                                                    resource_type: rtype_imp.clone(),
                                                    resource_index: ridx,
                                                    for_cab_match: s.resource_picker_for_cab_match,
                                                    preset_id: s.client.active_preset_id.clone(),
                                                });
                                            let rtype_str = if rtype_imp == "ir" { "ir" } else { "nam" };
                                            s.proto.send(
                                                "importRemoteResource",
                                                crate::model_ext::tone3000_import_request(
                                                    &tone_clone,
                                                    &model_clone,
                                                    rtype_str,
                                                    &req_id,
                                                ),
                                            );
                                            s.client.set_toast(tr_args(
                                                "effects.downloadingLoading",
                                                &[("mnameImp", &mname_imp)],
                                            ));
                                            s.resource_picker = None;
                                        },
                                    )),
                            );
                        }
                    }

                    tone_box = tone_box
                        .child(el().w_full().h(1.0).fill(theme.modal_border()))
                        .child(mlist);
                }

                rows = rows.child(tone_box);
            }
        }
    } else if active_tab == 1 {
        let idx = &s.client.ext.local_index;
        let lim = s.rp_index_limit.max(120);
        shown_count = idx.query_total;
        let current_slot_res_id = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&rp.node_id))
            .and_then(|n| n.resources.get(rp.resource_index as usize))
            .map(|r| r.resource_id.as_str())
            .unwrap_or(rp.original_resource_id.as_str());

        for f in idx.items.iter().take(lim) {
            let active = !f.library_id.is_empty() && f.library_id == current_slot_res_id;
            let nid = rp.node_id.clone();
            let nid_dbl = rp.node_id.clone();
            let rtype = rp.resource_type.clone();
            let rtype_dbl = rp.resource_type.clone();
            let ridx = rp.resource_index;
            let rid = f.library_id.clone();
            let rid_dbl = f.library_id.clone();
            let fpath = f.path.clone();
            let fpath_dbl = f.path.clone();
            let meta = [
                f.category.as_str(),
                f.creator.as_str(),
                f.gear.as_str(),
                f.architecture.as_str(),
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");

            rows = rows.child(
                row()
                    .key(format!("res-pick-idx/{}", f.path))
                    .role("button")
                    .focusable(true)
                    .w_full()
                    .px(10.0)
                    .py(7.0)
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
                    .on_press(move |s: &mut AppState| {
                        if s.resource_picker_for_cab_match {
                            s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();

                            if !rid.is_empty() {
                                s.proto.match_simple_cab_to_ir(&rid);
                            } else {
                                s.proto.send(
                                    "matchSimpleCabToIr",
                                    json!({ "requestId": "match-cab", "filePath": fpath }),
                                );
                            }

                            s.resource_picker_for_cab_match = false;
                            s.client.set_toast(tr("effects.matchingSimpleCabToIr").to_string());
                            s.resource_picker = None;
                        } else {
                            s.proto
                                .set_node_resource_with_path(&mut s.client, &nid, &rtype, &rid, &fpath, ridx);
                            s.request_response_if_needed();
                        }
                    })
                    .on_double_press(move |s: &mut AppState| {
                        if s.resource_picker_for_cab_match {
                            s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();

                            if !rid_dbl.is_empty() {
                                s.proto.match_simple_cab_to_ir(&rid_dbl);
                            } else {
                                s.proto.send(
                                    "matchSimpleCabToIr",
                                    json!({ "requestId": "match-cab", "filePath": fpath_dbl }),
                                );
                            }

                            s.client.set_toast(tr("effects.matchingSimpleCabToIr").to_string());
                        } else {
                            s.proto.set_node_resource_with_path(
                                &mut s.client,
                                &nid_dbl,
                                &rtype_dbl,
                                &rid_dbl,
                                &fpath_dbl,
                                ridx,
                            );
                            s.request_response_if_needed();
                        }

                        s.resource_picker = None;
                        s.resource_picker_for_cab_match = false;
                    })
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(f.display_name.as_str())
                                    .font(theme.ui_font(12.0, if active { 600.0 } else { 500.0 }))
                                    .color(if active { theme.accent() } else { theme.modal_text() })
                                    .truncate(),
                            )
                            .child(
                                text(if meta.is_empty() {
                                    f.path.as_str()
                                } else {
                                    meta.as_str()
                                })
                                .font(theme.ui_font(10.0, 400.0))
                                .color(theme.modal_text_muted())
                                .truncate(),
                            ),
                    )
                    .child(if !f.architecture_version.is_empty() {
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.accent(), 0.16))
                            .child(
                                text(f.architecture_version.as_str())
                                    .font(theme.ui_font(9.0, 700.0))
                                    .color(theme.accent()),
                            )
                    } else {
                        el()
                    }),
            );
        }

        if idx.query_total > idx.items.len().min(lim) && !idx.loading {
            let remaining = idx.query_total.saturating_sub(idx.items.len().min(lim));
            rows = rows.child(el().w_full().py(8.0).center().child(skinned_button(
                "rp-idx/load-more",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(&tr_args("effects.loadMoreMore", &[("remaining", &remaining)])),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.rp_index_limit = s.rp_index_limit.saturating_add(120);
                    s.resource_picker_index_sig.clear();
                },
            )));
        }

        if idx.loading {
            rows = rows.child(
                el().w_full().py(16.0).center().child(
                    text(tr("effects.searchingLocalIndex"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        } else if idx.items.is_empty() {
            rows = rows.child(
                el().w_full().py(24.0).center().child(
                    text(tr("effects.noIndexedFilesMatchAdd"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }
    } else {
        let all_list = s.client.resources.get(&rp.resource_type).cloned().unwrap_or_default();
        let mut filtered: Vec<&LibraryResource> = all_list
            .iter()
            .filter(|r| crate::model_ext::in_resource_category(r, &rp.category))
            .filter(|r| !s.rp_favorites_only || s.client.ext.resource_favorites.contains(&r.id))
            .filter(|r| s.rp_tag_filter.is_empty() || r.tags.iter().any(|t| t.eq_ignore_ascii_case(&s.rp_tag_filter)))
            .filter(|r| {
                if s.rp_arch_filter == "any" || s.rp_arch_filter.is_empty() {
                    true
                } else {
                    r.architecture_version.eq_ignore_ascii_case(&s.rp_arch_filter)
                        || r.architecture.to_lowercase().contains(&s.rp_arch_filter.to_lowercase())
                }
            })
            .filter(|r| {
                if query.is_empty() {
                    return true;
                }

                r.name.to_lowercase().contains(&query)
                    || r.creator.to_lowercase().contains(&query)
                    || r.category.to_lowercase().contains(&query)
                    || r.gear.to_lowercase().contains(&query)
                    || r.architecture.to_lowercase().contains(&query)
                    || r.tags.iter().any(|t| t.to_lowercase().contains(&query))
            })
            .collect();

        match s.rp_sort.as_str() {
            "newest" => filtered.sort_by(|a, b| {
                b.modified_ms
                    .cmp(&a.modified_ms)
                    .then_with(|| compare_names(&a.name, &b.name))
            }),
            "creator" => filtered
                .sort_by(|a, b| compare_names(&a.creator, &b.creator).then_with(|| compare_names(&a.name, &b.name))),
            _ => filtered.sort_by(|a, b| compare_names(&a.name, &b.name)),
        }

        shown_count = filtered.len();
        let current_slot_res_id = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&rp.node_id))
            .and_then(|n| n.resources.get(rp.resource_index as usize))
            .map(|r| r.resource_id.as_str())
            .unwrap_or(rp.original_resource_id.as_str());

        for r in &filtered {
            let active = r.id == current_slot_res_id;
            let is_fav = s.client.ext.resource_favorites.contains(&r.id);
            let is_editing = s.rp_editing_meta_id.as_deref() == Some(r.id.as_str());
            let nid = rp.node_id.clone();
            let nid_dbl = rp.node_id.clone();
            let rtype = rp.resource_type.clone();
            let rtype_dbl = rp.resource_type.clone();
            let rtype_save = rp.resource_type.clone();
            let ridx = rp.resource_index;
            let rid = r.id.clone();
            let rid_dbl = r.id.clone();
            let rid_fav = r.id.clone();
            let rid_edit = r.id.clone();
            let rid_save = r.id.clone();
            let rname_init = r.name.clone();
            let rtags_init = r.tags.join(", ");

            let meta_parts: Vec<&str> = [
                r.category.as_str(),
                r.creator.as_str(),
                r.architecture.as_str(),
                r.gear.as_str(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
            let meta = meta_parts.join(" · ");

            let star_btn = el()
                .key(format!("res-pick/star/{}", r.id))
                .role("button")
                .focusable(true)
                .size(22.0, 22.0)
                .center()
                .radius(5.0)
                .hover_fill(set_alpha(theme.modal_text(), 0.1))
                .cursor(Cursor::Pointer)
                .help(if is_fav {
                    tr("common.removeFavourite")
                } else {
                    tr("effects.addFavourite")
                })
                .on_press(move |s: &mut AppState| {
                    if is_fav {
                        s.client.ext.resource_favorites.remove(&rid_fav);
                    } else {
                        s.client.ext.resource_favorites.insert(rid_fav.clone());
                    }

                    s.proto.send(
                        "setResourceFavorite",
                        json!({ "resourceId": rid_fav, "favorite": !is_fav }),
                    );
                })
                .child(icon_el(
                    &s.assets,
                    if is_fav { "ui-star-filled" } else { "ui-star" },
                    12.0,
                    if is_fav {
                        theme.warning()
                    } else {
                        set_alpha(theme.modal_text_muted(), 0.6)
                    },
                ));

            let edit_btn = el()
                .key(format!("res-pick/edit/{}", r.id))
                .role("button")
                .focusable(true)
                .size(22.0, 22.0)
                .center()
                .radius(5.0)
                .hover_fill(set_alpha(theme.modal_text(), 0.1))
                .cursor(Cursor::Pointer)
                .help(tr("effects.editNameTags"))
                .on_press(move |s: &mut AppState| {
                    if s.rp_editing_meta_id.as_deref() == Some(rid_edit.as_str()) {
                        s.rp_editing_meta_id = None;
                    } else {
                        s.rp_editing_meta_id = Some(rid_edit.clone());
                        s.rp_edit_name = crate::text_field::TextEdit::new(&rname_init);
                        s.rp_edit_tags = crate::text_field::TextEdit::new(&rtags_init);
                    }
                })
                .child(icon_el(
                    &s.assets,
                    "ui-pencil",
                    11.0,
                    if is_editing {
                        theme.accent()
                    } else {
                        theme.modal_text_muted()
                    },
                ));

            let mut item_col = col().w_full().gap(4.0).child(
                row()
                    .key(format!("res-pick/{}", r.id))
                    .role("button")
                    .focusable(true)
                    .w_full()
                    .px(10.0)
                    .py(7.0)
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
                    .on_press(move |s: &mut AppState| {
                        if s.resource_picker_for_cab_match {
                            s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();
                            s.proto.match_simple_cab_to_ir(&rid);
                            s.resource_picker_for_cab_match = false;
                            s.client.set_toast(tr("effects.matchingSimpleCabToIr").to_string());
                            s.resource_picker = None;
                        } else {
                            // Single-click auditions live without closing; double-click or OK commits.
                            s.proto.set_node_resource(&mut s.client, &nid, &rtype, &rid, ridx);
                            s.request_response_if_needed();
                        }
                    })
                    .on_double_press(move |s: &mut AppState| {
                        if s.resource_picker_for_cab_match {
                            s.client.ext.simple_cab_match_preset_id = s.client.active_preset_id.clone();
                            s.proto.match_simple_cab_to_ir(&rid_dbl);
                            s.resource_picker_for_cab_match = false;
                            s.client.set_toast(tr("effects.matchingSimpleCabToIr").to_string());
                        } else {
                            s.proto
                                .set_node_resource(&mut s.client, &nid_dbl, &rtype_dbl, &rid_dbl, ridx);
                            s.request_response_if_needed();
                        }

                        s.resource_picker = None;
                    })
                    .child(star_btn)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(r.name.as_str())
                                    .font(theme.ui_font(12.0, if active { 600.0 } else { 500.0 }))
                                    .color(if active { theme.accent() } else { theme.modal_text() })
                                    .truncate(),
                            )
                            .child(if !meta.is_empty() {
                                text(meta)
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.modal_text_muted())
                                    .truncate()
                            } else {
                                el()
                            }),
                    )
                    .child(if !r.architecture_version.is_empty() {
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.accent(), 0.16))
                            .child(
                                text(r.architecture_version.as_str())
                                    .font(theme.ui_font(9.0, 700.0))
                                    .color(theme.accent()),
                            )
                    } else {
                        el()
                    })
                    .child(edit_btn),
            );

            if is_editing {
                item_col = item_col.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.modal_bg_raised())
                        .border(1.0, theme.modal_border())
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(0.0)
                                .h(24.0)
                                .px(6.0)
                                .center_y()
                                .radius(4.0)
                                .fill(theme.input())
                                .border(1.0, theme.modal_border())
                                .child(
                                    text_input(&s.rp_edit_name, theme.ui_font(10.5, 500.0))
                                        .single_line()
                                        .label(tr("common.resourceName"))
                                        .placeholder(tr("effects.name"), theme.modal_text_muted())
                                        .color(theme.modal_text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.rp_edit_name),
                                ),
                        )
                        .child(
                            row()
                                .grow(1.0)
                                .min_w(0.0)
                                .h(24.0)
                                .px(6.0)
                                .center_y()
                                .radius(4.0)
                                .fill(theme.input())
                                .border(1.0, theme.modal_border())
                                .child(
                                    text_input(&s.rp_edit_tags, theme.ui_font(10.5, 400.0))
                                        .single_line()
                                        .label(tr("effects.resourceTags"))
                                        .placeholder(tr("common.commaSeparatedTags"), theme.modal_text_muted())
                                        .color(theme.modal_text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.rp_edit_tags),
                                ),
                        )
                        .child(skinned_button(
                            "rp/meta-save",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            None,
                            Some(tr("common.save")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                let new_name = s.rp_edit_name.text.trim().to_string();
                                let new_tags: Vec<String> = s
                                    .rp_edit_tags
                                    .text
                                    .split(',')
                                    .map(|x| x.trim().to_string())
                                    .filter(|x| !x.is_empty())
                                    .collect();
                                s.proto
                                    .update_library_resource(&rtype_save, &rid_save, &new_name, &new_tags);
                                s.rp_editing_meta_id = None;
                            },
                        ))
                        .child(skinned_button(
                            "rp/meta-cancel",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(24.0),
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.rp_editing_meta_id = None;
                            },
                        )),
                );
            }

            rows = rows.child(item_col);
        }

        if filtered.is_empty() {
            rows = rows.child(
                el().w_full().py(32.0).center().child(
                    text(tr("effects.noMatchingResourcesInLibrary"))
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }
    }

    let rp_type_for_sub = rp.resource_type.clone();
    let rp_type_for_btn = rp.resource_type.clone();
    let search_box = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(32.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(icon_el(&s.assets, "ui-search", 13.0, theme.modal_text_muted()))
                .child(
                    text_input(&s.resource_search, theme.ui_font(12.0, 400.0))
                        .single_line()
                        .label(tr("effects.searchResources"))
                        .placeholder(
                            if active_tab == 2 {
                                tr("effects.searchTone3000Tones")
                            } else {
                                tr("common.searchModelsAndIrs")
                            },
                            theme.modal_text_muted(),
                        )
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .autofocus()
                        .on_edit(|s: &mut AppState| &mut s.resource_search)
                        .on_submit(move |s: &mut AppState, _tx| {
                            if s.resource_picker_tab == 2 {
                                s.client.ext.t3k_page = 1;
                                let mode = if s.rp_t3k_mode == 1 { "favorites" } else { "search" };
                                let q = s.resource_search.text.trim().to_string();
                                let cat = if s.rp_t3k_category.is_empty() {
                                    if rp_type_for_sub == "ir" {
                                        "ir".to_string()
                                    } else {
                                        "amp".to_string()
                                    }
                                } else {
                                    s.rp_t3k_category.clone()
                                };
                                let sort = s.rp_t3k_sort.clone();
                                s.rp_t3k_sig.clear();
                                s.proto.fetch_tone3000(&mut s.client, mode, &q, &sort, &cat);
                            }
                        }),
                ),
        )
        .child(if active_tab == 2 {
            skinned_button(
                "rp-t3k/search-go",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.search")),
                None,
                32.0,
                11.0,
                false,
                move |s| {
                    s.client.ext.t3k_page = 1;
                    let mode = if s.rp_t3k_mode == 1 { "favorites" } else { "search" };
                    let q = s.resource_search.text.trim().to_string();
                    let cat = if s.rp_t3k_category.is_empty() {
                        if rp_type_for_btn == "ir" {
                            "ir".to_string()
                        } else {
                            "amp".to_string()
                        }
                    } else {
                        s.rp_t3k_category.clone()
                    };
                    let sort = s.rp_t3k_sort.clone();
                    s.rp_t3k_sig.clear();
                    s.proto.fetch_tone3000(&mut s.client, mode, &q, &sort, &cat);
                },
            )
        } else {
            el()
        });

    let title = if s.resource_picker_for_cab_match {
        tr_args("effects.matchSimpleCabToIr", &[("shownCount", &shown_count)])
    } else if rp.resource_type == "ir" {
        tr_args("effects.selectImpulseResponse", &[("shownCount", &shown_count)])
    } else {
        tr_args("effects.selectModel", &[("shownCount", &shown_count)])
    };

    let rp_type_for_t3k_tab = rp.resource_type.clone();
    let mut tab_bar = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(skinned_button(
            "rp/tab-lib",
            theme,
            &s.assets,
            if active_tab == 0 {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(tr("common.library")),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.resource_picker_tab = 0;
            },
        ))
        .child(skinned_button(
            "rp/tab-idx",
            theme,
            &s.assets,
            if active_tab == 1 {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some("ui-folder"),
            Some(&tr_args("common.allFolders2", &[("totalEntries", &idx_total)])),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.resource_picker_tab = 1;
                s.resource_picker_index_sig.clear();
            },
        ));

    if show_t3k_tab {
        tab_bar = tab_bar.child(skinned_button(
            "rp/tab-t3k",
            theme,
            &s.assets,
            if active_tab == 2 {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some("ui-globe"),
            Some("Tone3000"),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                s.resource_picker_tab = 2;
                s.rp_t3k_category = if rp_type_for_t3k_tab == "ir" {
                    "ir".to_string()
                } else {
                    "amp".to_string()
                };
                s.client.ext.t3k_page = 1;
                s.rp_t3k_sig.clear();
            },
        ));
    }

    // Category & filter controls (Library / All Folders / TONE3000)
    let category_row = if active_tab == 0 && !s.resource_picker_for_cab_match {
        let all_res = s
            .client
            .resources
            .get(&rp.resource_type)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let mut cats: Vec<String> = Vec::new();
        let mut all_tags: Vec<String> = Vec::new();

        for r in all_res {
            let c = r.category.trim();

            if !c.is_empty() && !cats.iter().any(|x| x.eq_ignore_ascii_case(c)) {
                cats.push(c.to_string());
            }

            for t in &r.tags {
                let tt = t.trim();

                if !tt.is_empty() && !all_tags.iter().any(|x| x.eq_ignore_ascii_case(tt)) {
                    all_tags.push(tt.to_string());
                }
            }
        }

        cats.sort_by_key(|c| c.to_lowercase());
        all_tags.sort_by_key(|t| t.to_lowercase());

        // Compute ordered filtered IDs for Prev/Next stepping
        let cur_id_step = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&rp.node_id))
            .and_then(|n| n.resources.get(rp.resource_index as usize))
            .map(|r| r.resource_id.clone())
            .unwrap_or_default();
        let mut step_items: Vec<&LibraryResource> = all_res
            .iter()
            .filter(|r| crate::model_ext::in_resource_category(r, &rp.category))
            .filter(|r| !s.rp_favorites_only || s.client.ext.resource_favorites.contains(&r.id))
            .filter(|r| s.rp_tag_filter.is_empty() || r.tags.iter().any(|t| t.eq_ignore_ascii_case(&s.rp_tag_filter)))
            .filter(|r| {
                s.rp_arch_filter == "any"
                    || s.rp_arch_filter.is_empty()
                    || r.architecture_version.eq_ignore_ascii_case(&s.rp_arch_filter)
                    || r.architecture.to_lowercase().contains(&s.rp_arch_filter.to_lowercase())
            })
            .filter(|r| {
                query.is_empty()
                    || r.name.to_lowercase().contains(&query)
                    || r.creator.to_lowercase().contains(&query)
                    || r.category.to_lowercase().contains(&query)
                    || r.gear.to_lowercase().contains(&query)
                    || r.architecture.to_lowercase().contains(&query)
                    || r.tags.iter().any(|t| t.to_lowercase().contains(&query))
            })
            .collect();

        match s.rp_sort.as_str() {
            "newest" => step_items.sort_by(|a, b| {
                b.modified_ms
                    .cmp(&a.modified_ms)
                    .then_with(|| compare_names(&a.name, &b.name))
            }),
            "creator" => step_items
                .sort_by(|a, b| compare_names(&a.creator, &b.creator).then_with(|| compare_names(&a.name, &b.name))),
            _ => step_items.sort_by(|a, b| compare_names(&a.name, &b.name)),
        }

        let step_ids: Vec<String> = step_items.into_iter().map(|r| r.id.clone()).collect();

        let cur_pos = step_ids.iter().position(|id| *id == cur_id_step);
        let prev_id = if !step_ids.is_empty() {
            let i = cur_pos
                .map(|p| if p == 0 { step_ids.len() - 1 } else { p - 1 })
                .unwrap_or(0);
            Some(step_ids[i].clone())
        } else {
            None
        };
        let next_id = if !step_ids.is_empty() {
            let i = cur_pos.map(|p| (p + 1) % step_ids.len()).unwrap_or(0);
            Some(step_ids[i].clone())
        } else {
            None
        };
        let nid_p = rp.node_id.clone();
        let nid_n = rp.node_id.clone();
        let nid_f = rp.node_id.clone();
        let rt_p = rp.resource_type.clone();
        let rt_n = rp.resource_type.clone();
        let rt_f = rp.resource_type.clone();
        let ridx_p = rp.resource_index;

        let sorts = [
            ("name", tr("common.nameAZ")),
            ("newest", tr("common.newest")),
            ("creator", tr("common.creator")),
        ];
        let sort_lbl = sorts
            .iter()
            .find(|(v, _)| *v == s.rp_sort.as_str())
            .map(|(_, l)| *l)
            .unwrap_or(tr("common.nameAZ"));
        let archs = [("any", tr("effects.allArch")), ("A2", "A2"), ("A1", "A1")];
        let arch_lbl = archs
            .iter()
            .find(|(v, _)| *v == s.rp_arch_filter.as_str())
            .map(|(_, l)| *l)
            .unwrap_or(tr("effects.allArch"));

        let mut tag_items = vec![DropdownItem::new(tr("common.allTags2"), s.rp_tag_filter.is_empty())];

        for t in &all_tags {
            tag_items.push(DropdownItem::new(t.as_str(), s.rp_tag_filter.eq_ignore_ascii_case(t)));
        }

        let all_tags_cb = all_tags.clone();

        let filter_bar = fit_row(s, "rp/filter", || {
            let mut filter_bar = row()
                .gap(5.0)
                .center_y()
                .child(skinned_button(
                    "rp/fav-only",
                    theme,
                    &s.assets,
                    if s.rp_favorites_only {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some(if s.rp_favorites_only {
                        "ui-star-filled"
                    } else {
                        "ui-star"
                    }),
                    Some(tr("effects.favs")),
                    None,
                    24.0,
                    9.5,
                    false,
                    |s| s.rp_favorites_only = !s.rp_favorites_only,
                ))
                .child(dropdown(
                    "rp/sort",
                    s,
                    theme,
                    sort_lbl,
                    Some(94.0),
                    24.0,
                    sorts
                        .iter()
                        .map(|(v, l)| DropdownItem::new(*l, *v == s.rp_sort.as_str()))
                        .collect(),
                    move |s, idx| {
                        if let Some((v, _)) = sorts.get(idx) {
                            s.rp_sort = (*v).to_string();
                        }
                    },
                ));

            if !all_tags.is_empty() {
                let tag_lbl = if s.rp_tag_filter.is_empty() {
                    tr("common.allTags2")
                } else {
                    s.rp_tag_filter.as_str()
                };
                filter_bar = filter_bar.child(dropdown(
                    "rp/tags",
                    s,
                    theme,
                    tag_lbl,
                    Some(96.0),
                    24.0,
                    tag_items,
                    move |s, idx| {
                        if idx == 0 {
                            s.rp_tag_filter.clear();
                        } else if let Some(t) = all_tags_cb.get(idx - 1) {
                            s.rp_tag_filter = t.clone();
                        }
                    },
                ));
            }

            if rp.resource_type == "nam" {
                filter_bar = filter_bar.child(dropdown(
                    "rp/arch",
                    s,
                    theme,
                    arch_lbl,
                    Some(78.0),
                    24.0,
                    archs
                        .iter()
                        .map(|(v, l)| DropdownItem::new(*l, *v == s.rp_arch_filter.as_str()))
                        .collect(),
                    move |s, idx| {
                        if let Some((v, _)) = archs.get(idx) {
                            s.rp_arch_filter = (*v).to_string();
                        }
                    },
                ));
            }

            filter_bar = filter_bar
                .child(spacer())
                .child(
                    skinned_button(
                        "rp/prev",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-chevron-left"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        prev_id.is_none(),
                        move |s| {
                            if let Some(id) = &prev_id {
                                s.proto.set_node_resource(&mut s.client, &nid_p, &rt_p, id, ridx_p);
                                s.request_response_if_needed();
                            }
                        },
                    )
                    .help(tr("effects.previousMatchingResource")),
                )
                .child(
                    skinned_button(
                        "rp/next",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-chevron-right"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        next_id.is_none(),
                        move |s| {
                            if let Some(id) = &next_id {
                                s.proto.set_node_resource(&mut s.client, &nid_n, &rt_n, id, ridx_p);
                                s.request_response_if_needed();
                            }
                        },
                    )
                    .help(tr("effects.nextMatchingResource")),
                )
                .child(
                    skinned_button(
                        "rp/browse-file",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-folder"),
                        Some(tr("common.file")),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            s.proto.browse_node_resource(&nid_f, &rt_f, ridx_p);
                            s.resource_picker = None;
                        },
                    )
                    .help(tr("effects.browseLocalFile")),
                );
            filter_bar
        });

        let mut cat_chips = row().w_full().gap(5.0).flex_wrap();
        let chip = |key: String, label: String, value: String, r: El| {
            let on = rp.category.eq_ignore_ascii_case(&value)
                || (value != "all"
                    && crate::model_ext::category_matches_hint(&value, &rp.category)
                    && !cats.iter().any(|c| c.eq_ignore_ascii_case(&rp.category)));
            r.child(skinned_button(
                &key,
                theme,
                &s.assets,
                if on { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(&label),
                None,
                22.0,
                9.5,
                false,
                move |s| {
                    if let Some(p) = s.resource_picker.as_mut() {
                        p.category = value.clone();
                    }
                },
            ))
        };
        cat_chips = chip("rp/cat/all".into(), tr("common.all").into(), "all".into(), cat_chips);

        for c in &cats {
            cat_chips = chip(format!("rp/cat/{c}"), c.clone(), c.clone(), cat_chips);
        }

        let mut wrap_col = col().w_full().gap(6.0).child(filter_bar);

        if cats.len() > 1 {
            wrap_col = wrap_col.child(cat_chips);
        }

        wrap_col
    } else if active_tab == 1 {
        let mut frow = row().w_full().gap(5.0).center_y().flex_wrap();
        frow = frow.child(skinned_button(
            "rp-idx/folder/all",
            theme,
            &s.assets,
            if s.rp_folder_filter.is_empty() {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(tr("effects.allRoots")),
            None,
            22.0,
            9.5,
            false,
            |s| {
                s.rp_folder_filter.clear();
                s.rp_index_limit = 120;
                s.resource_picker_index_sig.clear();
            },
        ));

        for fp in &s.client.ext.watch_folders {
            let fp = fp.clone();
            let active_f = s.rp_folder_filter == fp;
            let lbl = std::path::Path::new(&fp)
                .file_name()
                .map(|x| x.to_string_lossy().into_owned())
                .filter(|x| !x.is_empty())
                .unwrap_or_else(|| fp.clone());
            frow = frow.child(skinned_button(
                &format!("rp-idx/folder/{fp}"),
                theme,
                &s.assets,
                if active_f {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some("ui-folder"),
                Some(&lbl),
                None,
                22.0,
                9.5,
                false,
                move |s| {
                    s.rp_folder_filter = fp.clone();
                    s.rp_index_limit = 120;
                    s.resource_picker_index_sig.clear();
                },
            ));
        }

        frow = frow.child(spacer()).child(skinned_button(
            "rp-idx/fav-only",
            theme,
            &s.assets,
            if s.rp_favorites_only {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some(if s.rp_favorites_only {
                "ui-star-filled"
            } else {
                "ui-star"
            }),
            Some(tr("effects.favs")),
            None,
            22.0,
            9.5,
            false,
            |s| {
                s.rp_favorites_only = !s.rp_favorites_only;
                s.resource_picker_index_sig.clear();
            },
        ));
        frow
    } else if active_tab == 2 {
        let cat_val = if s.rp_t3k_category.is_empty() {
            if rp.resource_type == "ir" { "ir" } else { "amp" }
        } else {
            s.rp_t3k_category.as_str()
        };

        let cat_label = match cat_val {
            "amp" => tr("common.amp"),
            "preamp" => tr("common.preamps"),
            "full-rig" => tr("common.fullRig"),
            "pedal" => tr("common.pedal"),
            "ir" => tr("effects.irCab"),
            "outboard" => tr("common.outboard"),
            _ => tr("common.allGear"),
        };

        let sort_label = match s.rp_t3k_sort.as_str() {
            "trending" => tr("common.trending"),
            "newest" => tr("common.newest"),
            "best-match" => tr("common.bestMatch"),
            _ => tr("common.mostPopular"),
        };

        let arch_label = match s.client.ext.t3k_arch.as_str() {
            "1" => "A1",
            "2" => "A2",
            "custom" => tr("common.custom"),
            _ => tr("effects.allArch"),
        };

        let cats = [
            ("all", tr("common.allGear")),
            ("amp", tr("common.amp")),
            ("preamp", tr("common.preamps")),
            ("full-rig", tr("common.fullRig")),
            ("pedal", tr("common.pedal")),
            ("ir", tr("effects.irCab")),
            ("outboard", tr("common.outboard")),
        ];
        let sorts = [
            ("popular", tr("common.mostPopular")),
            ("trending", tr("common.trending")),
            ("newest", tr("common.newest")),
            ("best-match", tr("common.bestMatch")),
        ];
        let archs = [
            ("", tr("effects.allArch")),
            ("2", "A2"),
            ("1", "A1"),
            ("custom", tr("common.custom")),
        ];
        let rp_type_ref = rp.resource_type.clone();
        fit_row(s, "rp/t3k-filter", || {
            row()
                .gap(6.0)
                .center_y()
                .child(segmented(
                    "rp-t3k/mode",
                    theme,
                    &[tr("common.search").to_string(), tr("common.favourites").to_string()],
                    Some(if s.rp_t3k_mode == 1 { 1 } else { 0 }),
                    26.0,
                    |s, idx| {
                        s.rp_t3k_mode = idx;
                        s.client.ext.t3k_page = 1;
                        s.rp_t3k_sig.clear();
                    },
                ))
                .child(dropdown(
                    "rp-t3k/cat",
                    s,
                    theme,
                    cat_label,
                    Some(104.0),
                    26.0,
                    cats.iter().map(|(v, l)| DropdownItem::new(*l, *v == cat_val)).collect(),
                    move |s, idx| {
                        if let Some((v, _)) = cats.get(idx) {
                            s.rp_t3k_category = (*v).to_string();
                            s.client.ext.t3k_page = 1;
                            s.rp_t3k_sig.clear();
                        }
                    },
                ))
                .child(dropdown(
                    "rp-t3k/sort",
                    s,
                    theme,
                    sort_label,
                    Some(118.0),
                    26.0,
                    sorts
                        .iter()
                        .map(|(v, l)| DropdownItem::new(*l, *v == s.rp_t3k_sort.as_str()))
                        .collect(),
                    move |s, idx| {
                        if let Some((v, _)) = sorts.get(idx) {
                            s.rp_t3k_sort = (*v).to_string();
                            s.client.ext.t3k_page = 1;
                            s.rp_t3k_sig.clear();
                        }
                    },
                ))
                .child(dropdown(
                    "rp-t3k/arch",
                    s,
                    theme,
                    arch_label,
                    Some(84.0),
                    26.0,
                    archs
                        .iter()
                        .map(|(v, l)| DropdownItem::new(*l, *v == s.client.ext.t3k_arch.as_str()))
                        .collect(),
                    move |s, idx| {
                        if let Some((v, _)) = archs.get(idx) {
                            s.client.ext.t3k_arch = (*v).to_string();
                            s.client.ext.t3k_page = 1;
                            s.rp_t3k_sig.clear();
                        }
                    },
                ))
                .child(spacer())
                .child(
                    skinned_button(
                        "rp-t3k/refresh",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-refresh"),
                        None,
                        Some(26.0),
                        26.0,
                        12.0,
                        false,
                        move |s| {
                            s.client.ext.t3k_query_cache.clear();
                            let mode = if s.rp_t3k_mode == 1 { "favorites" } else { "search" };
                            let q = s.resource_search.text.trim().to_string();
                            let cat = if s.rp_t3k_category.is_empty() {
                                if rp_type_ref == "ir" {
                                    "ir".to_string()
                                } else {
                                    "amp".to_string()
                                }
                            } else {
                                s.rp_t3k_category.clone()
                            };
                            let sort = s.rp_t3k_sort.clone();
                            s.rp_t3k_sig.clear();
                            s.proto.fetch_tone3000(&mut s.client, mode, &q, &sort, &cat);
                        },
                    )
                    .help(tr("effects.refreshTone3000Results")),
                )
        })
    } else {
        el()
    };

    let t3k_footer = if active_tab == 2 {
        let cur_p = s.client.ext.t3k_page.max(1);
        let tot_p = s.client.ext.t3k_total_pages.max(1);
        fit_row(s, "rp/t3k-foot", || {
            row()
                .pt(4.0)
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("effects.poweredByTone3000"))
                        .font(theme.ui_font(9.5, 500.0))
                        .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "rp-t3k/prev-pg",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-chevron-left"),
                    Some(tr("common.prev")),
                    None,
                    24.0,
                    10.0,
                    cur_p <= 1,
                    |s| {
                        if s.client.ext.t3k_page > 1 {
                            s.client.ext.t3k_page -= 1;
                            s.rp_t3k_sig.clear();
                        }
                    },
                ))
                .child(
                    text(tr_args("common.page3", &[("page", &cur_p), ("total", &tot_p)]))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(skinned_button(
                    "rp-t3k/next-pg",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    narrow_icon("ui-chevron-right"),
                    Some(tr("common.next")),
                    None,
                    24.0,
                    10.0,
                    cur_p >= tot_p,
                    |s| {
                        if s.client.ext.t3k_page < s.client.ext.t3k_total_pages {
                            s.client.ext.t3k_page += 1;
                            s.rp_t3k_sig.clear();
                        }
                    },
                ))
        })
    } else {
        el()
    };

    let card_w = if active_tab == 2 {
        680.0_f32.min((s.viewport[0] - 48.0).max(480.0))
    } else {
        560.0
    };

    let revert_picker = |s: &mut AppState| {
        if let Some(p) = s.resource_picker.take() {
            if !s.resource_picker_for_cab_match {
                let cur = s
                    .client
                    .active_preset
                    .as_ref()
                    .and_then(|pr| pr.graph.find_node(&p.node_id))
                    .and_then(|n| n.resources.get(p.resource_index as usize))
                    .map(|r| r.resource_id.clone())
                    .unwrap_or_default();

                if cur != p.original_resource_id {
                    s.proto.set_node_resource(
                        &mut s.client,
                        &p.node_id,
                        &p.resource_type,
                        &p.original_resource_id,
                        p.resource_index,
                    );
                    s.request_response_if_needed();
                }
            }
        }

        s.resource_picker_for_cab_match = false;
    };

    let action_footer = if !s.resource_picker_for_cab_match && active_tab != 2 {
        row()
            .w_full()
            .pt(6.0)
            .gap(8.0)
            .center_y()
            .child(
                text(tr("effects.clickARowToAudition"))
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.modal_text_muted()),
            )
            .child(spacer())
            .child(skinned_button(
                "res-picker/cancel",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.cancel")),
                None,
                26.0,
                10.5,
                false,
                move |s| {
                    revert_picker(s);
                },
            ))
            .child(skinned_button(
                "res-picker/ok",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-check"),
                Some(tr("common.ok")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.resource_picker = None;
                    s.resource_picker_for_cab_match = false;
                },
            ))
    } else {
        el()
    };

    let card = col()
        .key("res-picker/card")
        .w(s.fit_w(card_w))
        .h(s.fit_h((s.viewport[1] - 110.0).clamp(360.0, 580.0)))
        .padding(16.0)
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
                .child(text(title).font(theme.title_font(14.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button(
                    "res-picker/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    13.0,
                    false,
                    move |s| revert_picker(s),
                )),
        )
        .child(tab_bar)
        .child(search_box)
        .child(category_row)
        .child(
            col()
                .key(format!("res-pick/scroll/{active_tab}"))
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows),
        )
        .child(t3k_footer)
        .child(action_footer);

    el().key("res-picker/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(move |s: &mut AppState| revert_picker(s))
        .child(card)
}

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

    for ep in &info.presets {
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
                        if let Some(&v) = params.get(&k) {
                            if v.is_finite() && known.contains(&k) {
                                s.proto.set_node_param(&mut s.client, &nid, &k, v);
                            }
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

                                if !name.is_empty() {
                                    if existing_user_names_sub.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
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
                                        s.effect_preset_save_name = crate::text_field::TextEdit::new("");
                                    }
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
            s.effect_preset_save_name.text.trim().is_empty(),
            move |s| {
                let name = s.effect_preset_save_name.text.trim().to_string();

                if !name.is_empty() {
                    if existing_user_names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                        s.ask_confirm(
                            tr("effects.overwriteEffectPreset"),
                            tr_args("effects.replaceExistingEffectPreset", &[("name", &name)]),
                            tr("effects.overwrite"),
                            crate::app_state::ConfirmAction::OverwriteEffectPreset(
                                et_save.clone(),
                                name,
                                nid_save.clone(),
                            ),
                        );
                    } else {
                        s.proto.save_effect_preset(&et_save, &name, &nid_save);
                        s.effect_preset_save_name = crate::text_field::TextEdit::new("");
                    }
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

    let card = col()
        .key("ep-menu/card")
        .w(s.fit_w(310.0))
        .max_h(tallest.min(room.max(120.0)))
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
        ("peak", tr_upper("common.peak")),
        ("rms", tr("common.rms")),
        ("headroom", tr_upper("common.headroom")),
        ("momentary", tr_upper("common.momentary")),
        ("shortTerm", tr_upper("common.shortTerm")),
        ("integrated", tr_upper("common.integrated")),
        ("cpu", tr("effects.cpu")),
        ("latency", tr_upper("common.latency")),
    ];
    let active_items: Vec<String> = s
        .client
        .ext
        .app_settings
        .get(app_config::UI_DSP_STATUS_ITEMS)
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .filter(|id| all_items.iter().any(|(k, _)| k == id))
                .collect::<Vec<_>>()
        })
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| all_items.iter().map(|(k, _)| (*k).to_string()).collect());

    let value_for = |id: &str| -> String {
        match id {
            "peak" => format!("{:.1} dBFS", reading.peak_db),
            "rms" => format!("{:.1} dBFS", reading.rms_db),
            "headroom" => format!("{:.1} dB", (-reading.peak_db).max(0.0)),
            "momentary" => crate::model_ext::LoudnessReading::fmt_lufs(l.momentary),
            "shortTerm" => crate::model_ext::LoudnessReading::fmt_lufs(l.short_term),
            "integrated" => crate::model_ext::LoudnessReading::fmt_lufs(l.integrated),
            "cpu" => format!("{proc_us:.0} µs"),
            "latency" => format!("{lat_ms:.2} ms"),
            _ => "—".to_string(),
        }
    };

    let mut tiles = row().w_full().gap(6.0).px(2.0).center_y();
    let can_remove = active_items.len() > 1;

    for id in &active_items {
        let lbl = all_items
            .iter()
            .find(|(k, _)| *k == id.as_str())
            .map(|(_, l)| *l)
            .unwrap_or(id.as_str());
        let val = value_for(id);
        let id_rm = id.clone();
        let cur_list = active_items.clone();
        let mut hdr = row().w_full().center_y().child(
            text(lbl)
                .font(theme.ui_font(8.0, 700.0).tracking(0.5))
                .color(theme.text_muted()),
        );

        if can_remove {
            hdr = hdr.child(spacer()).child(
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
                .child(text(val).font(theme.ui_font(10.5, 700.0)).color(theme.text())),
        );
    }

    let missing: Vec<(&str, &str)> = all_items
        .iter()
        .copied()
        .filter(|(k, _)| !active_items.iter().any(|a| a == k))
        .collect();

    if !missing.is_empty() {
        let cur_list = active_items.clone();
        let missing_keys: Vec<String> = missing.iter().map(|(k, _)| (*k).to_string()).collect();
        tiles = tiles.child(dropdown(
            "eff-dsp/add",
            s,
            theme,
            "+",
            Some(36.0),
            28.0,
            missing.iter().map(|(_, l)| DropdownItem::new(*l, false)).collect(),
            move |s, idx| {
                if let Some(k) = missing_keys.get(idx) {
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
    let lookup_key = lookup_keys_for_node(node).into_iter().next().unwrap_or_default();

    let scope_chip = |id: &'static str, lbl: &'static str| {
        let on = s.layout_picker_scope == id;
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
            move |s| s.layout_picker_scope = id.to_string(),
        )
    };

    let mut list = col().w_full().gap(4.0);
    let lk_std = lookup_key.clone();
    let is_std = active_id == STANDARD_LAYOUT_ID;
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
                let sc = s.layout_picker_scope.clone();
                let pid = s.client.active_preset_id.clone();
                let kw = s.layout_picker_keyword.text.trim().to_string();
                set_layout_preference_rule(s, &lk_std, &sc, STANDARD_LAYOUT_ID, &pid, &kw);
                s.layout_picker_open = false;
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
        let selected = active_id == entry.layout_id;
        let lid = entry.layout_id.clone();
        let lk = lookup_key.clone();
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
                    let sc = s.layout_picker_scope.clone();
                    let pid = s.client.active_preset_id.clone();
                    let kw = s.layout_picker_keyword.text.trim().to_string();
                    set_layout_preference_rule(s, &lk, &sc, &lid, &pid, &kw);
                    s.layout_picker_open = false;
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

    let mut card = col()
        .key("lp/card")
        .w(s.fit_w(400.0))
        .max_h(s.fit_h(440.0))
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
                .child(
                    text(tr("common.effectLayout"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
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
                )),
        )
        .child(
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
                .child(scope_chip("keyword", tr("effects.keyword"))),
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
    let matching_rules: Vec<_> = rules
        .iter()
        .filter(|r| r.lookup_key.eq_ignore_ascii_case(&lookup_key))
        .collect();

    if !matching_rules.is_empty() {
        let mut rcol = col().w_full().gap(3.0).pt(4.0).child(
            text(tr_args("effects.activeRules", &[("count", &matching_rules.len())]))
                .font(theme.ui_font(8.5, 700.0).tracking(0.8))
                .color(theme.modal_text_muted()),
        );

        for (ri, r) in matching_rules.iter().enumerate() {
            let rk = r.lookup_key.clone();
            let rsc = r.scope.clone();
            let rkw = r.keyword.clone();
            let rpid = r.preset_id.clone();

            let desc = match r.scope.as_str() {
                "preset" => tr_args("effects.preset", &[("layoutId", &r.layout_id)]),
                "keyword" => tr_args(
                    "effects.keyword2",
                    &[("keyword", &r.keyword), ("layoutId", &r.layout_id)],
                ),
                _ => tr_args("effects.default", &[("layoutId", &r.layout_id)]),
            };

            rcol = rcol.child(
                row()
                    .key(format!("lp/rule/{ri}"))
                    .w_full()
                    .px(8.0)
                    .py(3.0)
                    .gap(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.modal_bg_raised())
                    .child(
                        text(desc)
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.modal_text_secondary())
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(skinned_button(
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
                                !(x.lookup_key == rk && x.scope == rsc && x.keyword == rkw && x.preset_id == rpid)
                            });
                            let arr: Vec<serde_json::Value> = cur.iter().map(|x| x.to_json()).collect();
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::UI_EFFECT_LAYOUT_PREFERENCES,
                                json!(arr),
                            );
                        },
                    )),
            );
        }

        card = card.child(rcol);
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

#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model::{DensityMode, Page};
use crate::theme::{THEMES, Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, dressed, icon_el, skinned_button};
use crate::ui::{chain, control_bar, designers, effect_panel, footer, jam, setlist, settings, tones, tools_modals};
use rune::{Color, Cursor, Cx, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text};
use serde_json::json;

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let theme = s.theme();
    cx.zoom(s.client.zoom);
    cx.web_focus();
    cx.press_on_return();
    cx.focus_into_popovers();
    cx.tab_into_view();
    cx.focus_ring(2.0, 2.0, theme.accent());
    cx.press_cursor(Cursor::Pointer);
    let wide = s.is_wide();
    let split = s.is_split();

    let stage_content = build_page_content(s, &theme, wide, split);

    let frame = if wide {
        let hairline = || el().w_full().h(1.0).fill(set_alpha(theme.text(), 0.08));
        let mut c = col()
            .w_full()
            .h_full()
            .child(build_wide_tab_bar(s, &theme))
            .child(hairline())
            .child(control_bar::build_wide_control_bar(s, &theme))
            .child(hairline())
            .child(stage_content);
        if s.looper_strip_open {
            c = c.child(hairline()).child(tools_modals::build_looper_strip(s, &theme));
        }
        c.child(hairline()).child(footer::build_wide_footer(s, &theme))
    } else {
        let hairline = || el().w_full().h(1.0).fill(set_alpha(theme.text(), 0.08));
        let vline = || el().w(1.0).h_full().fill(set_alpha(theme.text(), 0.08));
        let mut right_col = col()
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .child(control_bar::build_compact_top_bar(s, &theme))
            .child(hairline())
            .child(stage_content);
        if s.looper_strip_open {
            right_col = right_col.child(hairline()).child(tools_modals::build_looper_strip(s, &theme));
        }
        right_col = right_col.child(hairline()).child(footer::build_compact_footer(s, &theme));
        row()
            .w_full()
            .h_full()
            .child(build_compact_rail(s, &theme, split))
            .child(vline())
            .child(right_col)
    };

    let mut root = el()
        .key("root")
        .w_full()
        .h_full()
        .fill(theme.bg())
        .on_layout(|s: &mut AppState, r| {
            let w = r[2] - r[0];
            let h = r[3] - r[1];
            if (s.viewport[0] - w).abs() > 1.0 || (s.viewport[1] - h).abs() > 1.0 {
                s.viewport = [w, h];
            }
        })
        .child(frame);

    // Popovers, flyouts, modals & context menus
    if s.preset_chooser_open {
        root = root.child(footer::build_preset_chooser_overlay(s, &theme));
    }
    if s.new_preset_menu_open {
        root = root.child(control_bar::build_new_preset_menu_overlay(s, &theme));
    }
    if s.preset_extra_menu_open {
        root = root.child(control_bar::build_preset_extra_menu_overlay(s, &theme));
    }
    if s.save_preset_modal_open {
        root = root.child(control_bar::build_save_preset_modal_overlay(s, &theme));
    }
    if s.preset_details_id.is_some() {
        root = root.child(control_bar::build_preset_details_modal_overlay(s, &theme));
    }
    if s.input_mode_flyout_open {
        root = root.child(control_bar::build_input_mode_flyout_overlay(s, &theme));
    } else if s.client.ext.other_input_hint.suggested_mode.is_some() {
        root = root.child(control_bar::build_other_input_hint_overlay(s, &theme));
    }
    if s.input_levelling_flyout_open {
        root = root.child(control_bar::build_input_levelling_flyout_overlay(s, &theme));
    }
    if s.input_levelling_modal_open {
        root = root.child(control_bar::build_input_levelling_modal_overlay(s, &theme));
    }
    if s.gate_settings_flyout_open {
        root = root.child(control_bar::build_gate_settings_flyout_overlay(s, &theme));
    }
    if s.output_status_flyout_open {
        root = root.child(control_bar::build_output_status_flyout_overlay(s, &theme));
    }
    if s.bpm_popover_open {
        root = root.child(footer::build_bpm_popover_overlay(s, &theme));
    }
    if s.demo_clip_menu_open {
        root = root.child(footer::build_demo_clip_menu_overlay(s, &theme));
    }
    if s.theme_flyout_open {
        root = root.child(footer::build_theme_flyout_overlay(s, &theme));
    }
    if s.controls_sheet_open {
        root = root.child(control_bar::build_controls_sheet_overlay(s, &theme));
    }
    if s.options_sheet_open {
        root = root.child(footer::build_options_sheet_overlay(s, &theme));
    }
    if s.global_eq_open {
        root = root.child(control_bar::build_global_eq_overlay(s, &theme));
    }
    if s.tuner_modal_open {
        root = root.child(tools_modals::build_tuner_modal_overlay(s, &theme));
    }
    if s.metronome_modal_open {
        root = root.child(tools_modals::build_metronome_modal_overlay(s, &theme));
    }
    if s.midi_modal_open {
        root = root.child(tools_modals::build_midi_modal_overlay(s, &theme));
    }
    if s.jam_riff_capture_open {
        root = root.child(jam::build_riff_capture_modal_overlay(s, &theme));
    }
    if s.effect_picker.is_some() {
        root = root.child(chain::build_effect_picker_overlay(s, &theme));
    }
    if s.resource_picker.is_some() {
        root = root.child(effect_panel::build_resource_picker_overlay(s, &theme));
    }
    if s.effect_presets_menu_open {
        root = root.child(effect_panel::build_effect_presets_overlay(s, &theme));
    }
    if s.enum_menu.is_some() {
        root = root.child(effect_panel::build_enum_menu_overlay(s, &theme));
    }
    if s.context_menu.is_some() {
        root = root.child(chain::build_node_context_menu_overlay(s, &theme));
    }
    if s.midi_learn_menu.is_some() {
        root = root.child(tools_modals::build_midi_learn_menu_overlay(s, &theme));
    }
    if s.layout_picker_open {
        root = root.child(effect_panel::build_layout_picker_overlay(s, &theme));
    }
    if s.pending_preset_action.is_some() {
        root = root.child(control_bar::build_unsaved_changes_modal_overlay(s, &theme));
    }
    if s.update_modal_open {
        root = root.child(control_bar::build_update_modal_overlay(s, &theme));
    }
    if s.ts_auth_modal_open {
        root = root.child(tones::build_ts_auth_modal_overlay(s, &theme));
    }
    if s.ts_publish_modal_open {
        root = root.child(tones::build_ts_publish_modal_overlay(s, &theme));
    }
    if s.client.ext.community_pack_detail.is_some() {
        root = root.child(tones::build_ts_pack_detail_modal_overlay(s, &theme));
    }
    if s.practice_eq_modal_open {
        root = root.child(jam::build_practice_eq_modal_overlay(s, &theme));
    }
    if s.blend_editor_open {
        root = root.child(designers::build_blend_editor_modal_overlay(s, &theme));
    }
    if s.composite_editor_open {
        root = root.child(designers::build_composite_editor_modal_overlay(s, &theme));
    }
    if s.layout_designer_open {
        root = root.child(designers::build_layout_designer_modal_overlay(s, &theme));
    }
    if s.wasm_designer_open {
        root = root.child(designers::build_wasm_designer_modal_overlay(s, &theme));
    }

    // Toast notification banner
    if let Some(msg) = &s.client.toast {
        root = root.child(
            row()
                .key("toast")
                .absolute(16.0, (s.viewport[1] - 72.0).max(48.0))
                .px(14.0)
                .py(8.0)
                .gap(10.0)
                .center_y()
                .radius(8.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.accent())
                .shadow(4.0, 14.0, argb(0x66000000))
                .child(text(msg.as_str()).font(theme.ui_font(12.0, 500.0)).color(theme.modal_text()))
                .child(
                    el().size(18.0, 18.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| s.client.toast = None)
                        .child(icon_el(&s.assets, "ui-close", 12.0, theme.modal_text_muted())),
                ),
        );
    }

    let _ = cx;
    root
}

fn build_wide_tab_bar(s: &AppState, theme: &Theme) -> El {
    let play_active = matches!(s.page, Page::Chain | Page::Effect | Page::Setlist);

    let tab = |label: &'static str, active: bool, target: Page| {
        let ink = if active { theme.accent() } else { theme.text_secondary() };
        let mut item = col()
            .key(format!("tab/{label}"))
            .role("tab")
            .focusable(true)
            .h(36.0)
            .px(14.0)
            .center()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.close_all_popovers();
                s.page = target;
            })
            .child(
                text(label)
                    .font(theme.ui_font(11.0, 700.0).tracking(1.1))
                    .color(ink),
            );
        if active {
            item = item.child(
                el().absolute(10.0, 34.0)
                    .w_full()
                    .h(2.0)
                    .fill(theme.accent()),
            );
        }
        item
    };

    let settings_btn = skinned_button(
        "wide/settings",
        theme,
        &s.assets,
        if s.page == Page::Settings { ButtonLook::Active } else { ButtonLook::Edged },
        Some("ui-gear"),
        None,
        Some(26.0),
        26.0,
        15.0,
        false,
        |s| {
            s.close_all_popovers();
            if s.page == Page::Settings {
                s.page = s.page_before_settings;
            } else {
                s.page_before_settings = s.page;
                s.page = Page::Settings;
            }
        },
    );

    let mut nav_tabs = row()
        .gap(4.0)
        .child(tab("PLAY", play_active, Page::Chain))
        .child(tab("TONES", s.page == Page::Tones, Page::Tones));
    if s.client.ext.is_jam_experience_enabled() {
        nav_tabs = nav_tabs.child(tab("JAM", s.page == Page::Jam, Page::Jam));
    }

    let mut right_actions = row().w(180.0).justify_end().center_y().gap(6.0);
    if !s.client.ext.app_info.update_available_version.is_empty() {
        let ver = s.client.ext.app_info.update_available_version.clone();
        right_actions = right_actions.child(skinned_button(
            "wide/update-pill",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(&format!("v{ver}")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                s.close_all_popovers();
                s.update_modal_open = true;
            },
        ));
    }
    right_actions = right_actions.child(settings_btn);

    let inner = row()
        .w_full()
        .h(40.0)
        .px(14.0)
        .center_y()
        .child(
            row()
                .center_y()
                .gap(7.0)
                .w(180.0)
                .child(
                    el().size(7.0, 7.0)
                        .radius(3.5)
                        .fill(if s.proto.bridge.is_some() { theme.success() } else { theme.warning() }),
                )
                .child(
                    text("Soundshed Guitar")
                        .font(theme.title_font(12.5))
                        .color(theme.text()),
                ),
        )
        .child(spacer())
        .child(nav_tabs)
        .child(spacer())
        .child(right_actions);

    dressed(
        theme,
        &s.assets,
        theme.bg(),
        &theme.skin.backdrops.header,
        0.0,
        inner,
    )
    .w_full()
    .h(40.0)
}

/// 60 px compact left rail (identical to Nano Q `ShellFrame.cpp` and `nq-ref-dark.png`).
fn build_compact_rail(s: &AppState, theme: &Theme, split: bool) -> El {
    let play_active = matches!(s.page, Page::Chain | Page::Effect);

    let rail_item = |key: &str, icon_name: &str, label_str: &str, active: bool, target: Page| {
        let ink = if active { theme.accent() } else { theme.text_secondary() };
        let mut btn = col()
            .key(key)
            .role("tab")
            .focusable(true)
            .w(48.0)
            .h(48.0)
            .center()
            .gap(4.0)
            .radius(8.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.close_all_popovers();
                s.page = target;
            })
            .child(icon_el(&s.assets, icon_name, 18.0, ink))
            .child(
                text(label_str)
                    .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                    .color(ink),
            );
        if active {
            btn = btn
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.38));
        } else {
            btn = btn.hover_fill(set_alpha(theme.text(), 0.06));
        }
        btn
    };

    let tool_btn = |key: &str, icon_name: &str, active: bool, on_click: fn(&mut AppState)| {
        let ink = if active { theme.accent() } else { theme.text_secondary() };
        el().key(key)
            .role("button")
            .focusable(true)
            .size(38.0, 38.0)
            .center()
            .radius(8.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { theme.accent() } else { set_alpha(theme.border(), 0.7) })
            .hover_fill(set_alpha(theme.text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(on_click)
            .child(icon_el(&s.assets, icon_name, 17.0, ink))
    };

    let mut top_items = col().items_center().gap(6.0);
    if split {
        top_items = top_items.child(rail_item("rail/play", "ui-chain", "PLAY", play_active, Page::Chain));
    } else {
        top_items = top_items
            .child(rail_item("rail/chain", "ui-chain", "CHAIN", s.page == Page::Chain, Page::Chain))
            .child(rail_item("rail/effect", "ui-effect", "EFFECT", s.page == Page::Effect, Page::Effect));
    }
    top_items = top_items
        .child(rail_item("rail/setlist", "ui-pads", "SETLIST", s.page == Page::Setlist, Page::Setlist))
        .child(rail_item("rail/tones", "ui-tones", "TONES", s.page == Page::Tones, Page::Tones));
    if s.client.ext.is_jam_experience_enabled() {
        top_items = top_items.child(rail_item("rail/jam", "ui-jam", "JAM", s.page == Page::Jam, Page::Jam));
    }

    let mut bottom_items = col()
        .items_center()
        .gap(6.0)
        .child(tool_btn("rail/tuner", "ui-tuner", s.tuner_modal_open, |s| {
            let open = !s.tuner_modal_open;
            s.close_all_popovers();
            s.tuner_modal_open = open;
            s.proto.tuner_action(if open { "start" } else { "stop" }, json!({}));
        }));
    if s.client.ext.feature_enabled("looper") && s.client.ext.looper.available {
        bottom_items = bottom_items.child(tool_btn("rail/looper", "ui-loop", s.looper_strip_open, |s| {
            s.looper_strip_open = !s.looper_strip_open;
            if s.looper_strip_open {
                s.proto.set_looper(json!({ "enabled": true }));
                s.proto.send("getLooperState", json!({}));
            }
        }));
    }
    bottom_items = bottom_items.child(tool_btn("rail/settings", "ui-gear", s.page == Page::Settings, |s| {
            s.close_all_popovers();
            if s.page == Page::Settings {
                s.page = s.page_before_settings;
            } else {
                s.page_before_settings = s.page;
                s.page = Page::Settings;
            }
        }));

    let inner = col()
        .w(60.0)
        .h_full()
        .py(8.0)
        .items_center()
        .child(top_items)
        .child(spacer())
        .child(bottom_items);

    dressed(
        theme,
        &s.assets,
        theme.bar(),
        &theme.skin.backdrops.header,
        0.0,
        inner,
    )
    .w(60.0)
    .h_full()
}

fn build_page_content(s: &AppState, theme: &Theme, wide: bool, split: bool) -> El {
    let body = match s.page {
        Page::Chain | Page::Effect => {
            if split {
                build_play_split_stage(s, theme, wide)
            } else if s.page == Page::Chain {
                chain::build_chain_stage(s, theme, true)
            } else {
                effect_panel::build_effect_stage(s, theme, wide)
            }
        }
        Page::Tones => tones::build_tones_page(s, theme),
        Page::Jam => jam::build_jam_page(s, theme),
        Page::Setlist => setlist::build_setlist_page(s, theme),
        Page::Settings => settings::build_settings_page(s, theme),
    };

    dressed(
        theme,
        &s.assets,
        theme.bg(),
        &theme.skin.backdrops.main,
        0.0,
        body.w_full().h_full(),
    )
    .grow(1.0)
    .min_h(0.0)
    .w_full()
}

fn build_play_split_stage(s: &AppState, theme: &Theme, wide: bool) -> El {
    let chain_part = chain::build_chain_stage(s, theme, false);

    // Draggable split handle between signal chain and effect editor (double-click toggles icon tiles)
    let split_handle = el()
        .key("play/split-handle")
        .w_full()
        .h(10.0)
        .center()
        .fill(theme.bg())
        .cursor(Cursor::ResizeNs)
        .on_drag(|s: &mut AppState, drag, _tx| {
            use rune::Phase;
            match drag.phase {
                Phase::Down => {
                    if drag.clicks >= 2 {
                        s.chain_icons_mode = !s.chain_icons_mode;
                    }
                    drag.data = s.chain_area_height;
                }
                Phase::Move => {
                    let wanted = (drag.data + drag.dy).clamp(64.0, 420.0);
                    s.chain_icons_mode = wanted < 104.0;
                    if !s.chain_icons_mode {
                        s.chain_area_height = wanted;
                    }
                }
                Phase::Up => {}
            }
        })
        .child(
            el().w(44.0)
                .h(4.0)
                .radius(2.0)
                .fill(set_alpha(theme.text(), 0.28))
                .hover_fill(theme.accent()),
        );

    let editor_part = effect_panel::build_effect_stage(s, theme, wide);

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(chain_part)
        .child(split_handle)
        .child(editor_part)
}

fn build_placeholder_panel(
    s: &AppState,
    theme: &Theme,
    icon_name: &str,
    title: &str,
    subtitle: &str,
) -> El {
    let card = col()
        .w(440.0)
        .padding(28.0)
        .gap(14.0)
        .items_center()
        .radius(14.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .shadow(8.0, 24.0, argb(0x44000000))
        .child(
            el().size(52.0, 52.0)
                .radius(26.0)
                .center()
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.45))
                .child(icon_el(&s.assets, icon_name, 24.0, theme.accent())),
        )
        .child(text(title).font(theme.title_font(17.0)).color(theme.text()))
        .child(
            text(subtitle)
                .font(theme.ui_font(12.5, 400.0))
                .color(theme.text_secondary())
                .wrap(),
        )
        .child(skinned_button(
            "placeholder/back",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-chain"),
            Some("Back to Play"),
            None,
            32.0,
            14.0,
            false,
            |s| s.page = Page::Chain,
        ));

    col().w_full().h_full().center().child(card)
}

fn build_settings_panel(s: &AppState, theme: &Theme) -> El {
    let mut theme_grid = row().wrap().gap(10.0);
    for tinfo in THEMES {
        let active = s.client.theme == tinfo.id;
        let tid = tinfo.id;
        let thumb_rel = format!("images/themes/thumbnails/{tid}.jpg");
        let mut tile = col()
            .key(format!("settings/theme/{tid}"))
            .w(136.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(if active { 2.0 } else { 1.0 }, if active { theme.accent() } else { theme.border() })
            .clip_rounded(8.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.proto.set_theme(&mut s.client, tid);
            });
        let mut preview = el().w(136.0).h(64.0).fill(argb(tinfo.tokens.bg_primary));
        if let Some(px) = s.assets.image(&thumb_rel) {
            preview = preview.pixels_fit(&px, SurfaceFit::Fill);
        }
        tile = tile.child(preview).child(
            row()
                .w_full()
                .px(8.0)
                .py(6.0)
                .center_y()
                .child(text(tinfo.label).font(theme.ui_font(11.5, 600.0)).color(theme.text()))
                .child(spacer())
                .child(if active {
                    icon_el(&s.assets, "ui-check", 12.0, theme.accent())
                } else {
                    el().size(12.0, 12.0)
                }),
        );
        theme_grid = theme_grid.child(tile);
    }

    let density_row = row()
        .gap(8.0)
        .child(skinned_button(
            "settings/density-auto",
            theme,
            &s.assets,
            if s.client.density == DensityMode::Auto { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("Auto"),
            Some(88.0),
            30.0,
            12.0,
            false,
            |s| s.client.density = DensityMode::Auto,
        ))
        .child(skinned_button(
            "settings/density-full",
            theme,
            &s.assets,
            if s.client.density == DensityMode::Full { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("Full"),
            Some(88.0),
            30.0,
            12.0,
            false,
            |s| s.client.density = DensityMode::Full,
        ))
        .child(skinned_button(
            "settings/density-compact",
            theme,
            &s.assets,
            if s.client.density == DensityMode::Compact { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("Compact"),
            Some(88.0),
            30.0,
            12.0,
            false,
            |s| s.client.density = DensityMode::Compact,
        ));

    let status_text = if s.proto.bridge.is_some() {
        format!(
            "Connected to live C++ PluginController ({} presets, {} effects in catalog)",
            s.client.preset_list.len(),
            s.client.catalog.len()
        )
    } else {
        "Running in offline fallback demo mode (soundshed_rune_bridge.dll not loaded)".to_string()
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(24.0)
        .gap(16.0)
        .items_center()
        .child(
            col()
                .w(640.0)
                .max_w(720.0)
                .gap(16.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(text("Settings").font(theme.title_font(18.0)).color(theme.text()))
                        .child(spacer())
                        .child(skinned_button(
                            "settings/done",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some("Back to Play"),
                            None,
                            28.0,
                            12.0,
                            false,
                            |s| s.page = Page::Chain,
                        )),
                )
                .child(
                    col()
                        .w_full()
                        .padding(16.0)
                        .gap(12.0)
                        .radius(12.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text("APPEARANCE & THEME").font(theme.ui_font(10.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                        .child(theme_grid),
                )
                .child(
                    col()
                        .w_full()
                        .padding(16.0)
                        .gap(10.0)
                        .radius(12.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text("LAYOUT DENSITY").font(theme.ui_font(10.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                        .child(density_row),
                )
                .child(
                    col()
                        .w_full()
                        .padding(16.0)
                        .gap(6.0)
                        .radius(12.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(text("ENGINE BRIDGE").font(theme.ui_font(10.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                        .child(text(status_text).font(theme.ui_font(12.0, 500.0)).color(theme.text_secondary())),
                ),
        )
}

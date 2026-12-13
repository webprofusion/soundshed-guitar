#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model::Page;
use crate::theme::{Theme, apply_control_box, argb, backdrop_layers, set_alpha, visible};
use crate::ui::widgets::{
    ButtonLook, dressed, icon_el, level_meter, rotary_knob, skinned_button, toggle_switch,
};
use rune::{Color, Cursor, El, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Compact 40 px top bar (identical to `nq-ref-dark.png`: `<`, preset pill + heart + Factory badge, `>`, New, Edit, Save, Random, Share, More, CONTROLS).
pub fn build_compact_top_bar(s: &AppState, theme: &Theme) -> El {
    let preset_pill = build_preset_pill(s, theme, 30.0);
    let can_modify = s.client.active_preset.is_some();

    let bar = row()
        .w_full()
        .h(42.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(skinned_button(
            "top/prev",
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-prev"),
            None,
            Some(28.0),
            28.0,
            16.0,
            false,
            |s| s.proto.step_preset(&s.client, -1),
        ))
        .child(preset_pill.grow(1.0).min_w(120.0))
        .child(skinned_button(
            "top/next",
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-next"),
            None,
            Some(28.0),
            28.0,
            16.0,
            false,
            |s| s.proto.step_preset(&s.client, 1),
        ))
        .child(skinned_button(
            "top/new",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-new"),
            None,
            Some(28.0),
            28.0,
            13.0,
            false,
            |s| s.proto.new_preset(),
        ))
        .child(skinned_button(
            "top/save",
            theme,
            &s.assets,
            if s.client.active_preset_dirty { ButtonLook::Unsaved } else { ButtonLook::Tool },
            Some("ui-save"),
            None,
            Some(28.0),
            28.0,
            13.0,
            !can_modify,
            |s| s.proto.save_preset(&s.client),
        ))
        .child(skinned_button(
            "top/random",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-random"),
            None,
            Some(28.0),
            28.0,
            13.0,
            false,
            |s| s.proto.load_random_preset(&s.client),
        ))
        .child(skinned_button(
            "top/controls",
            theme,
            &s.assets,
            if s.controls_sheet_open { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("CONTROLS"),
            None,
            28.0,
            12.0,
            false,
            |s| {
                let open = !s.controls_sheet_open;
                s.close_all_popovers();
                s.controls_sheet_open = open;
            },
        ));

    dressed(
        theme,
        &s.assets,
        theme.tertiary(),
        &theme.skin.backdrops.control_bar,
        0.0,
        bar,
    )
    .w_full()
    .h(42.0)
}

/// Wide collapsible Control Bar (`WideFrame.cpp`: input meter + IN / GATE / TRANSPOSE | preset toolbar + selector | EQ / DOUBLER / OUT + output meter & mute).
pub fn build_wide_control_bar(s: &AppState, theme: &Theme) -> El {
    let fold_btn = row()
        .key("ctrl/fold")
        .h(18.0)
        .px(6.0)
        .gap(4.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| s.controls_collapsed = !s.controls_collapsed)
        .child(icon_el(
            &s.assets,
            if s.controls_collapsed { "ui-chevron-right" } else { "ui-chevron-down" },
            10.0,
            theme.text_muted(),
        ))
        .child(
            text("CONTROLS")
                .font(theme.ui_font(9.0, 700.0).tracking(0.9))
                .color(theme.text_muted()),
        );

    if s.controls_collapsed {
        let collapsed = row().w_full().h(24.0).px(8.0).center_y().child(fold_btn);
        return dressed(
            theme,
            &s.assets,
            theme.tertiary(),
            &theme.skin.backdrops.control_bar,
            0.0,
            collapsed,
        )
        .w_full()
        .h(24.0);
    }

    let gc = &s.client.global_chain;
    let labelled = s.viewport[0] > 1280.0;

    // Left global group: Input meter + Levelling chevron + IN + Input Mode + GATE (+ chevron) + TRANSPOSE
    let in_meter = col()
        .items_center()
        .gap(2.0)
        .child(level_meter(
            "ctrl/in-meter",
            theme,
            &s.assets,
            s.client.telemetry.input.peak_db,
            s.client.telemetry.input.clipped,
            66.0,
        ))
        .child(
            row()
                .key("ctrl/in-cal-btn")
                .center_y()
                .gap(2.0)
                .px(4.0)
                .py(1.0)
                .radius(4.0)
                .hover_fill(set_alpha(theme.text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    let open = !s.input_levelling_flyout_open;
                    s.close_all_popovers();
                    s.input_levelling_flyout_open = open;
                })
                .child(
                    text("IN")
                        .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                        .color(if !s.client.ext.input_levelling.active_id.is_empty() {
                            theme.accent()
                        } else {
                            theme.text_muted()
                        }),
                )
                .child(icon_el(&s.assets, "ui-chevron-down", 8.0, theme.text_muted())),
        );

    let mode_short = match s.client.ext.input_mode.mode.as_str() {
        "mono2" => "In 2",
        "monoSum" => "1+2",
        "stereo" => "Stereo",
        "dualMono" => "Dual",
        _ => "In 1",
    };
    let in_knob = col()
        .items_center()
        .gap(2.0)
        .child(rotary_knob(
            "ctrl/in-gain",
            theme,
            &s.assets,
            32.0,
            ((gc.input_gain_db + 24.0) / 48.0).clamp(0.0, 1.0) as f32,
            0.5,
            "IN",
            &format!("{:.1}dB", gc.input_gain_db),
            None,
            |s, norm| {
                let db = ((norm as f64) * 48.0 - 24.0).clamp(-24.0, 24.0);
                s.client.global_chain.input_gain_db = db;
                s.proto.set_global_chain_param("input.gain", json!(db));
            },
        ))
        .child(
            row()
                .key("ctrl/in-mode")
                .h(16.0)
                .px(5.0)
                .gap(2.0)
                .center_y()
                .radius(4.0)
                .fill(set_alpha(theme.input(), 0.7))
                .border(1.0, theme.border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    let open = !s.input_mode_flyout_open;
                    s.close_all_popovers();
                    s.input_mode_flyout_open = open;
                })
                .child(text(mode_short).font(theme.ui_font(8.5, 600.0)).color(theme.text_secondary()))
                .child(icon_el(&s.assets, "ui-chevron-down", 7.0, theme.text_muted())),
        );

    let gate_cell = col()
        .items_center()
        .gap(2.0)
        .child(rotary_knob(
            "ctrl/gate-thresh",
            theme,
            &s.assets,
            32.0,
            ((gc.gate_threshold_db + 90.0) / 80.0).clamp(0.0, 1.0) as f32,
            0.375,
            "GATE",
            &format!("{:.0}dB", gc.gate_threshold_db),
            None,
            |s, norm| {
                let db = ((norm as f64) * 80.0 - 90.0).clamp(-90.0, -10.0);
                s.client.global_chain.gate_threshold_db = db;
                s.proto.set_global_chain_param("gate.threshold", json!(db));
            },
        ))
        .child(
            row()
                .center_y()
                .gap(3.0)
                .child(toggle_switch("ctrl/gate-on", theme, gc.gate_enabled, false, |s| {
                    s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                    let on = s.client.global_chain.gate_enabled;
                    s.proto.set_global_chain_param("gate.enabled", json!(on));
                }))
                .child(
                    el().key("ctrl/gate-more")
                        .size(16.0, 16.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(set_alpha(theme.text(), 0.1))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            let open = !s.gate_settings_flyout_open;
                            s.close_all_popovers();
                            s.gate_settings_flyout_open = open;
                        })
                        .child(icon_el(&s.assets, "ui-chevron-down", 8.0, theme.text_muted())),
                ),
        );

    let transpose_cell = rotary_knob(
        "ctrl/transpose",
        theme,
        &s.assets,
        32.0,
        ((gc.transpose_semitones + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
        0.5,
        "PITCH",
        &format!("{:+.0}st", gc.transpose_semitones),
        None,
        |s, norm| {
            let st = ((norm as f64) * 24.0 - 12.0).round().clamp(-12.0, 12.0);
            s.client.global_chain.transpose_semitones = st;
            s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
            s.proto.set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
        },
    );

    let left_group = row()
        .center_y()
        .gap(8.0)
        .child(in_meter)
        .child(in_knob)
        .child(gate_cell)
        .child(transpose_cell);

    // Centre: Preset Toolbar over Preset Selector
    let can_back = s.client.preset_trail_pos > 0;
    let can_fwd = s.client.preset_trail_pos + 1 < s.client.preset_trail.len();
    let vdiv = || el().w(1.0).h(18.0).fill(set_alpha(theme.text(), 0.14));

    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory");

    let toolbar = row()
        .center_y()
        .gap(4.0)
        .child(skinned_button(
            "tb/new",
            theme,
            &s.assets,
            if s.new_preset_menu_open { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-new"),
            if labelled { Some("NEW") } else { None },
            if labelled { None } else { Some(26.0) },
            25.0,
            11.5,
            false,
            |s| {
                let open = !s.new_preset_menu_open;
                s.close_all_popovers();
                s.new_preset_menu_open = open;
            },
        ))
        .child(skinned_button(
            "tb/edit",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-pencil"),
            None,
            Some(25.0),
            25.0,
            11.5,
            s.client.active_preset.is_none(),
            |s| open_save_modal(s, false),
        ))
        .child(skinned_button(
            "tb/save",
            theme,
            &s.assets,
            if s.client.active_preset_dirty { ButtonLook::Unsaved } else { ButtonLook::Tool },
            Some("ui-save"),
            Some("SAVE"),
            None,
            25.0,
            11.0,
            s.client.active_preset.is_none() || is_factory,
            |s| s.proto.save_preset(&s.client),
        ))
        .child(skinned_button(
            "tb/save-as",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("SAVE AS"),
            None,
            25.0,
            10.5,
            s.client.active_preset.is_none(),
            |s| open_save_modal(s, true),
        ))
        .child(vdiv())
        .child(skinned_button(
            "tb/random",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-random"),
            None,
            Some(25.0),
            25.0,
            12.0,
            false,
            |s| s.proto.load_random_preset(&s.client),
        ))
        .child(skinned_button(
            "tb/back",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-undo"),
            None,
            Some(25.0),
            25.0,
            12.0,
            !can_back,
            |s| {
                if s.client.preset_trail_pos > 0 {
                    s.client.preset_trail_pos -= 1;
                    let id = s.client.preset_trail[s.client.preset_trail_pos].clone();
                    s.proto.load_preset(&id);
                }
            },
        ))
        .child(skinned_button(
            "tb/fwd",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-redo"),
            None,
            Some(25.0),
            25.0,
            12.0,
            !can_fwd,
            |s| {
                if s.client.preset_trail_pos + 1 < s.client.preset_trail.len() {
                    s.client.preset_trail_pos += 1;
                    let id = s.client.preset_trail[s.client.preset_trail_pos].clone();
                    s.proto.load_preset(&id);
                }
            },
        ))
        .child(vdiv())
        .child(skinned_button(
            "tb/publish",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-share"),
            Some("PUBLISH"),
            None,
            25.0,
            10.5,
            false,
            |s| {
                s.close_all_popovers();
                s.page = Page::Tones;
                s.tones_tab = 0;
            },
        ))
        .child(skinned_button(
            "tb/more",
            theme,
            &s.assets,
            if s.preset_extra_menu_open { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-more"),
            None,
            Some(25.0),
            25.0,
            12.0,
            false,
            |s| {
                let open = !s.preset_extra_menu_open;
                s.close_all_popovers();
                s.preset_extra_menu_open = open;
            },
        ));

    let selector_row = row()
        .w_full()
        .center_y()
        .gap(6.0)
        .child(skinned_button(
            "sel/prev",
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-prev"),
            None,
            Some(28.0),
            28.0,
            16.0,
            false,
            |s| s.proto.step_preset(&s.client, -1),
        ))
        .child(build_preset_pill(s, theme, 36.0).grow(1.0).min_w(180.0))
        .child(skinned_button(
            "sel/next",
            theme,
            &s.assets,
            ButtonLook::Soft,
            Some("ui-next"),
            None,
            Some(28.0),
            28.0,
            16.0,
            false,
            |s| s.proto.step_preset(&s.client, 1),
        ));

    let centre = col()
        .grow(1.0)
        .min_w(320.0)
        .max_w(620.0)
        .items_center()
        .gap(8.0)
        .child(toolbar)
        .child(selector_row);

    // Right global group: EQ + DOUBLER + OUT + Output meter & mute
    let eq_cell = col()
        .items_center()
        .gap(5.0)
        .child(
            text("EQ")
                .font(theme.control_text_style(&theme.skin.label))
                .color(argb(theme.skin.label.colour)),
        )
        .child(skinned_button(
            "ctrl/eq-edit",
            theme,
            &s.assets,
            if s.global_eq_open { ButtonLook::Active } else { ButtonLook::Edged },
            Some("ui-eq-bars"),
            None,
            Some(32.0),
            32.0,
            15.0,
            false,
            |s| {
                let open = !s.global_eq_open;
                s.close_all_popovers();
                s.global_eq_open = open;
            },
        ))
        .child(toggle_switch("ctrl/eq-on", theme, gc.eq_enabled, false, |s| {
            s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
            let on = s.client.global_chain.eq_enabled;
            s.proto.set_global_chain_param("eq.enabled", json!(on));
        }));

    let doubler_cell = col()
        .items_center()
        .gap(3.0)
        .child(rotary_knob(
            "ctrl/doubler-delay",
            theme,
            &s.assets,
            32.0,
            ((gc.doubler_delay_ms - 5.0) / 45.0).clamp(0.0, 1.0) as f32,
            0.22,
            "DOUBLER",
            &format!("{:.0}ms", gc.doubler_delay_ms),
            None,
            |s, norm| {
                let ms = (5.0 + (norm as f64) * 45.0).clamp(5.0, 50.0);
                s.client.global_chain.doubler_delay_ms = ms;
                s.proto.set_global_chain_param("doubler.delay", json!(ms));
            },
        ))
        .child(toggle_switch("ctrl/doubler-on", theme, gc.doubler_enabled, false, |s| {
            s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
            let on = s.client.global_chain.doubler_enabled;
            s.proto.set_global_chain_param("doubler.enabled", json!(on));
        }));

    let out_knob = rotary_knob(
        "ctrl/out-gain",
        theme,
        &s.assets,
        32.0,
        ((gc.output_gain_db + 24.0) / 48.0).clamp(0.0, 1.0) as f32,
        0.5,
        "OUT",
        &format!("{:.1}dB", gc.output_gain_db),
        None,
        |s, norm| {
            let db = ((norm as f64) * 48.0 - 24.0).clamp(-24.0, 24.0);
            s.client.global_chain.output_gain_db = db;
            s.proto.set_global_chain_param("output.gain", json!(db));
        },
    );

    let out_meter = col()
        .items_center()
        .gap(2.0)
        .child(level_meter(
            "ctrl/out-meter",
            theme,
            &s.assets,
            s.client.telemetry.output.peak_db,
            s.client.telemetry.output.clipped,
            66.0,
        ))
        .child(
            row()
                .center_y()
                .gap(2.0)
                .child(skinned_button(
                    "ctrl/mute",
                    theme,
                    &s.assets,
                    if s.client.output_muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
                    Some(if s.client.output_muted { "ui-out-muted" } else { "ui-out-speaker" }),
                    None,
                    Some(22.0),
                    18.0,
                    12.0,
                    false,
                    |s| {
                        let m = !s.client.output_muted;
                        s.proto.set_output_muted(&mut s.client, m);
                    },
                ))
                .child(
                    el().key("ctrl/out-status")
                        .size(16.0, 18.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(set_alpha(theme.text(), 0.1))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            let open = !s.output_status_flyout_open;
                            s.close_all_popovers();
                            s.output_status_flyout_open = open;
                            if open {
                                s.proto.watch_loudness("output", "");
                            }
                        })
                        .child(icon_el(&s.assets, "ui-chevron-down", 8.0, theme.text_muted())),
                ),
        );

    let right_group = row()
        .center_y()
        .gap(8.0)
        .child(eq_cell)
        .child(doubler_cell)
        .child(out_knob)
        .child(out_meter);

    let bar_body = col()
        .w_full()
        .h(120.0)
        .px(14.0)
        .pt(3.0)
        .pb(6.0)
        .child(row().w_full().child(fold_btn))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(left_group)
                .child(centre)
                .child(right_group),
        );

    dressed(
        theme,
        &s.assets,
        theme.tertiary(),
        &theme.skin.backdrops.control_bar,
        0.0,
        bar_body,
    )
    .w_full()
    .h(120.0)
}

/// Skinned preset selector pill (using `presetDisplay` DisplaySkin — e.g., LCD screen in Studio 2003, warm amber glow in Studio 1973, sleek dark pill in Dark).
pub fn build_preset_pill(s: &AppState, theme: &Theme, h: f32) -> El {
    let title = s.client.preset_title();
    let pid = s.client.active_preset_id.clone();
    let fav = s.client.favorite_preset_ids.contains(&pid);
    let source = s
        .client
        .find_preset_summary(&pid)
        .map(|p| p.source.as_str())
        .unwrap_or("factory");
    let badge_text = match source {
        "factory" => "Factory",
        "user" => "User",
        _ => "",
    };

    let disp = &theme.skin.preset_display;
    let text_col = if disp.face.drawn && visible(disp.text.colour) {
        argb(disp.text.colour)
    } else {
        theme.text()
    };

    let mut pill = row()
        .key("preset/pill")
        .h(h)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.preset_chooser_open;
            s.close_all_popovers();
            s.preset_chooser_open = open;
        });

    if disp.face.drawn {
        let r = disp.face.box_.radius.min(h * 0.5);
        pill = apply_control_box(pill, &disp.face.box_, Some(r));
        for layer in backdrop_layers(&theme.skin.backdrops.preset_display, r, |rel| s.assets.image(rel)) {
            pill = pill.child(layer);
        }
    } else {
        pill = pill
            .radius(8.0)
            .fill(theme.input())
            .border(
                1.0,
                if s.client.active_preset_dirty {
                    theme.preset_unsaved_border()
                } else {
                    theme.border()
                },
            )
            .hover_border(theme.accent());
    }

    let pid_for_fav = pid.clone();
    let heart = el()
        .key("preset/fav")
        .size(22.0, 22.0)
        .center()
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.proto.set_preset_favorite(&mut s.client, &pid_for_fav, !fav);
        })
        .child(icon_el(
            &s.assets,
            if fav { "ui-heart-filled" } else { "ui-heart" },
            14.0,
            if fav { theme.preset_favorite() } else { set_alpha(text_col, 0.55) },
        ));

    let name_el = text(if s.client.active_preset_dirty {
        format!("{title} *")
    } else {
        title
    })
    .font(theme.ui_font(12.5, 600.0))
    .color(text_col)
    .truncate()
    .grow(1.0)
    .min_w(0.0);

    pill = pill.child(heart).child(name_el);

    if !badge_text.is_empty() {
        pill = pill.child(
            el().px(7.0)
                .py(2.0)
                .radius(4.0)
                .fill(set_alpha(theme.text(), 0.08))
                .border(1.0, set_alpha(theme.text(), 0.12))
                .child(
                    text(badge_text)
                        .font(theme.ui_font(9.5, 600.0))
                        .color(set_alpha(text_col, 0.78)),
                ),
        );
    }

    pill
}

/// Compact Controls popover sheet (opened by the `CONTROLS` button in compact mode).
pub fn build_controls_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let card = col()
        .key("controls-sheet/card")
        .w(540.0)
        .padding(18.0)
        .gap(14.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("Global Controls").font(theme.title_font(14.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button(
                    "controls-sheet/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    14.0,
                    false,
                    |s| s.controls_sheet_open = false,
                )),
        )
        .child(
            row()
                .w_full()
                .justify_around()
                .center_y()
                .gap(12.0)
                .child(rotary_knob(
                    "sheet/in",
                    theme,
                    &s.assets,
                    36.0,
                    ((gc.input_gain_db + 24.0) / 48.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    "IN",
                    &format!("{:.1}dB", gc.input_gain_db),
                    None,
                    |s, norm| {
                        let db = (norm as f64) * 48.0 - 24.0;
                        s.client.global_chain.input_gain_db = db;
                        s.proto.set_global_chain_param("input.gain", json!(db));
                    },
                ))
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(rotary_knob(
                            "sheet/gate",
                            theme,
                            &s.assets,
                            36.0,
                            ((gc.gate_threshold_db + 90.0) / 80.0).clamp(0.0, 1.0) as f32,
                            0.375,
                            "GATE",
                            &format!("{:.0}dB", gc.gate_threshold_db),
                            None,
                            |s, norm| {
                                let db = (norm as f64) * 80.0 - 90.0;
                                s.client.global_chain.gate_threshold_db = db;
                                s.proto.set_global_chain_param("gate.threshold", json!(db));
                            },
                        ))
                        .child(toggle_switch("sheet/gate-on", theme, gc.gate_enabled, false, |s| {
                            s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                            let on = s.client.global_chain.gate_enabled;
                            s.proto.set_global_chain_param("gate.enabled", json!(on));
                        })),
                )
                .child(rotary_knob(
                    "sheet/transpose",
                    theme,
                    &s.assets,
                    36.0,
                    ((gc.transpose_semitones + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    "PITCH",
                    &format!("{:+.0}st", gc.transpose_semitones),
                    None,
                    |s, norm| {
                        let st = ((norm as f64) * 24.0 - 12.0).round();
                        s.client.global_chain.transpose_semitones = st;
                        s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
            s.proto.set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
                    },
                ))
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(rotary_knob(
                            "sheet/doubler",
                            theme,
                            &s.assets,
                            36.0,
                            ((gc.doubler_delay_ms - 5.0) / 45.0).clamp(0.0, 1.0) as f32,
                            0.22,
                            "DOUBLER",
                            &format!("{:.0}ms", gc.doubler_delay_ms),
                            None,
                            |s, norm| {
                                let ms = 5.0 + (norm as f64) * 45.0;
                                s.client.global_chain.doubler_delay_ms = ms;
                                s.proto.set_global_chain_param("doubler.delay", json!(ms));
                            },
                        ))
                        .child(toggle_switch("sheet/doubler-on", theme, gc.doubler_enabled, false, |s| {
                            s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
                            let on = s.client.global_chain.doubler_enabled;
                            s.proto.set_global_chain_param("doubler.enabled", json!(on));
                        })),
                )
                .child(rotary_knob(
                    "sheet/out",
                    theme,
                    &s.assets,
                    36.0,
                    ((gc.output_gain_db + 24.0) / 48.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    "OUT",
                    &format!("{:.1}dB", gc.output_gain_db),
                    None,
                    |s, norm| {
                        let db = (norm as f64) * 48.0 - 24.0;
                        s.client.global_chain.output_gain_db = db;
                        s.proto.set_global_chain_param("output.gain", json!(db));
                    },
                )),
        );

    el().key("controls-sheet/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.controls_sheet_open = false)
        .child(card)
}

/// Global 4-band EQ modal dialog (full Freq / Gain / Q / Reset controls wired to `setGlobalChainParam`).
pub fn build_global_eq_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let specs: [(&str, &str, &str, &str, f64, f64, f64); 4] = [
        ("Low", "eq.lowGain", "eq.lowFreq", "eq.lowQ", 40.0, 500.0, 100.0),
        ("Low-Mid", "eq.lowMidGain", "eq.lowMidFreq", "eq.lowMidQ", 150.0, 2000.0, 400.0),
        ("High-Mid", "eq.highMidGain", "eq.highMidFreq", "eq.highMidQ", 600.0, 6000.0, 2000.0),
        ("High", "eq.highGain", "eq.highFreq", "eq.highQ", 2000.0, 14000.0, 6000.0),
    ];
    let mut bands_row = row().w_full().justify_around().gap(10.0);
    for (idx, band) in gc.eq_bands.iter().enumerate() {
        let (lbl, gk, fk, qk, fmin, fmax, fdef) = specs[idx];
        let f_norm = ((band.freq_hz.max(fmin) / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let f_def_norm = ((fdef / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let q_norm = ((band.q - 0.3) / 7.7).clamp(0.0, 1.0) as f32;
        let freq_txt = if band.freq_hz >= 1000.0 {
            format!("{:.1}kHz", band.freq_hz / 1000.0)
        } else {
            format!("{:.0}Hz", band.freq_hz)
        };
        bands_row = bands_row.child(
            col()
                .items_center()
                .gap(8.0)
                .padding(10.0)
                .radius(8.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(text(lbl).font(theme.ui_font(10.5, 700.0)).color(theme.text_secondary()))
                .child(rotary_knob(
                    &format!("geq/gain/{idx}"),
                    theme,
                    &s.assets,
                    36.0,
                    ((band.gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    "GAIN",
                    &format!("{:+.1}dB", band.gain_db),
                    None,
                    move |s, norm| {
                        let g = (norm as f64) * 24.0 - 12.0;
                        s.client.global_chain.eq_bands[idx].gain_db = g;
                        s.proto.set_global_chain_param(gk, json!(g));
                    },
                ))
                .child(rotary_knob(
                    &format!("geq/freq/{idx}"),
                    theme,
                    &s.assets,
                    30.0,
                    f_norm,
                    f_def_norm,
                    "FREQ",
                    &freq_txt,
                    None,
                    move |s, norm| {
                        let hz = fmin * (fmax / fmin).powf(norm as f64);
                        s.client.global_chain.eq_bands[idx].freq_hz = hz;
                        s.proto.set_global_chain_param(fk, json!(hz));
                    },
                ))
                .child(rotary_knob(
                    &format!("geq/q/{idx}"),
                    theme,
                    &s.assets,
                    28.0,
                    q_norm,
                    0.1,
                    "Q",
                    &format!("{:.2}", band.q),
                    None,
                    move |s, norm| {
                        let q = 0.3 + (norm as f64) * 7.7;
                        s.client.global_chain.eq_bands[idx].q = q;
                        s.proto.set_global_chain_param(qk, json!(q));
                    },
                )),
        );
    }

    let card = col()
        .key("geq/card")
        .w(560.0)
        .padding(18.0)
        .gap(14.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(text("Global 4-Band EQ").font(theme.title_font(14.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("geq/reset", theme, &s.assets, ButtonLook::Edged, None, Some("Reset Flat"), None, 24.0, 10.5, false, |s| {
                    let keys = ["eq.lowGain", "eq.lowMidGain", "eq.highMidGain", "eq.highGain"];
                    for (i, k) in keys.iter().enumerate() {
                        s.client.global_chain.eq_bands[i].gain_db = 0.0;
                        s.proto.set_global_chain_param(k, json!(0.0));
                    }
                }))
                .child(toggle_switch("geq/on", theme, gc.eq_enabled, true, |s| {
                    s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
                    let on = s.client.global_chain.eq_enabled;
                    s.proto.set_global_chain_param("eq.enabled", json!(on));
                }))
                .child(skinned_button(
                    "geq/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    14.0,
                    false,
                    |s| s.global_eq_open = false,
                )),
        )
        .child(bands_row);

    el().key("geq/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.global_eq_open = false)
        .child(card)
}

fn find_folder_for_preset(folders: &[crate::model_ext::PresetFolder], pid: &str) -> String {
    for f in folders {
        if f.preset_ids.iter().any(|p| p == pid) {
            return f.id.clone();
        }
        let child = find_folder_for_preset(&f.children, pid);
        if !child.is_empty() {
            return child;
        }
    }
    String::new()
}

pub fn open_save_modal(s: &mut AppState, save_as: bool) {
    s.close_all_popovers();
    s.save_preset_as_mode = save_as;
    if let Some(p) = &s.client.active_preset {
        let name = if save_as {
            format!("{} (Copy)", p.name)
        } else {
            p.name.clone()
        };
        let existing_tags = if !p.tags.is_empty() {
            p.tags.join(", ")
        } else {
            s.client
                .find_preset_summary(&p.id)
                .map(|sum| sum.tags.join(", "))
                .unwrap_or_default()
        };
        s.save_preset_name = rune::TextEdit::new(&name);
        s.save_preset_category = rune::TextEdit::new(&p.category);
        s.save_preset_desc = rune::TextEdit::new(&p.description);
        s.save_preset_tags = rune::TextEdit::new(&existing_tags);
        s.save_preset_folder_id = find_folder_for_preset(&s.client.ext.preset_folders, &p.id);
    }
    s.save_preset_modal_open = true;
}

/// `New ▾` dropdown menu (`Empty Preset`, `Basic Signal Chain`).
pub fn build_new_preset_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let item = |key: &str, title: &str, sub: &str, cfg: &'static str| {
        col()
            .key(key)
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(2.0)
            .radius(6.0)
            .hover_fill(set_alpha(theme.modal_text(), 0.08))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.proto.new_preset_with(cfg);
                s.new_preset_menu_open = false;
            })
            .child(text(title).font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()))
            .child(text(sub).font(theme.ui_font(10.0, 400.0)).color(theme.modal_text_muted()))
    };
    let card = col()
        .key("new-preset-menu/card")
        .w(230.0)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item("np/empty", "Empty Preset", "Clean input → output chain", "empty"))
        .child(item("np/basic", "Basic Signal Chain", "Starter amp & cabinet rig", "basic"));

    let x = ((s.viewport[0] - 230.0) * 0.5 - 120.0).max(16.0);
    el().key("new-preset-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.new_preset_menu_open = false)
        .child(card.absolute(x, 86.0))
}

/// `⋯` Extra Preset Actions dropdown (`Save As`, `Export preset`, `Import preset`, `Delete preset`).
pub fn build_preset_extra_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let is_factory = s
        .client
        .find_preset_summary(&s.client.active_preset_id)
        .is_some_and(|p| p.source == "factory");

    let item = |key: &str, icon: &str, label: &str, danger: bool, disabled: bool, on_click: Box<dyn Fn(&mut AppState)>| {
        let ink = if disabled {
            theme.modal_text_muted()
        } else if danger {
            theme.error()
        } else {
            theme.modal_text()
        };
        let mut r = row()
            .key(key)
            .w_full()
            .h(30.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(5.0)
            .child(icon_el(&s.assets, icon, 13.0, ink))
            .child(text(label).font(theme.ui_font(11.5, 500.0)).color(ink));
        if !disabled {
            r = r
                .hover_fill(set_alpha(theme.modal_text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    on_click(s);
                    s.preset_extra_menu_open = false;
                });
        }
        r
    };

    let card = col()
        .key("preset-extra/card")
        .w(210.0)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(item("px/save-as", "ui-save", "Save As…", false, s.client.active_preset.is_none(), Box::new(|s| open_save_modal(s, true))))
        .child(item("px/details", "ui-chain", "Preset Details…", false, s.client.active_preset.is_none(), Box::new(|s| {
            s.preset_details_id = Some(s.client.active_preset_id.clone());
        })))
        .child(item("px/mixer", "ui-plus", "Add to Multi-Rig Mixer", false, s.client.active_preset_id.is_empty(), Box::new(|s| {
            let pid = s.client.active_preset_id.clone();
            s.proto.add_active_preset_to_mixer(&pid);
        })))
        .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
        .child(item("px/export", "ui-share", "Export Preset…", false, s.client.active_preset_id.is_empty(), Box::new(|s| {
            let pid = s.client.active_preset_id.clone();
            let title = s.client.preset_title();
            s.proto.export_preset_archive(&[pid], &title);
        })))
        .child(item("px/import", "ui-new", "Import Preset…", false, false, Box::new(|s| {
            s.proto.import_preset_archive();
        })))
        .child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()))
        .child(item("px/delete", "ui-trash", "Delete Preset", true, is_factory || s.client.active_preset_id.is_empty(), Box::new(|s| {
            let pid = s.client.active_preset_id.clone();
            s.proto.delete_preset(&pid);
        })));

    let x = ((s.viewport[0] - 210.0) * 0.5 + 160.0).min(s.viewport[0] - 224.0).max(16.0);
    el().key("preset-extra/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.preset_extra_menu_open = false)
        .child(card.absolute(x, 86.0))
}

/// Save / Edit Preset Details modal (`save-preset-modal.html`).
pub fn build_save_preset_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let heading = if s.save_preset_as_mode { "Save Preset As" } else { "Edit Preset Details" };
    let field = |label: &str, input: El| {
        col()
            .w_full()
            .gap(4.0)
            .child(text(label).font(theme.ui_font(10.0, 700.0).tracking(0.6)).color(theme.modal_text_secondary()))
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(input),
            )
    };

    let card = col()
        .key("save-preset/card")
        .w(460.0)
        .padding(18.0)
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
                .child(text(heading).font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("sp/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(26.0), 26.0, 13.0, false, |s| {
                    s.save_preset_modal_open = false;
                })),
        )
        .child(field(
            "PRESET NAME",
            text_input(&s.save_preset_name, theme.ui_font(12.0, 500.0))
                .label("Preset name")
                .placeholder("Enter preset name…", theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.save_preset_name),
        ))
        .child(field(
            "CATEGORY",
            text_input(&s.save_preset_category, theme.ui_font(12.0, 500.0))
                .label("Category")
                .placeholder("e.g. High Gain, Clean, Crunch…", theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.save_preset_category),
        ))
        .child(field(
            "DESCRIPTION",
            text_input(&s.save_preset_desc, theme.ui_font(12.0, 400.0))
                .label("Description")
                .placeholder("Optional tone notes…", theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.save_preset_desc),
        ))
        .child(field(
            "TAGS (COMMA-SEPARATED)",
            text_input(&s.save_preset_tags, theme.ui_font(12.0, 400.0))
                .label("Tags")
                .placeholder("metal, lead, nam…", theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.save_preset_tags),
        ))
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("sp/cancel", theme, &s.assets, ButtonLook::Edged, None, Some("Cancel"), None, 28.0, 11.5, false, |s| {
                    s.save_preset_modal_open = false;
                }))
                .child(skinned_button("sp/confirm", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some(if s.save_preset_as_mode { "Save As New" } else { "Save" }), None, 28.0, 11.5, s.save_preset_name.text.trim().is_empty(), |s| {
                    let name = s.save_preset_name.text.trim().to_string();
                    let cat = s.save_preset_category.text.trim().to_string();
                    let desc = s.save_preset_desc.text.trim().to_string();
                    let tags: Vec<String> = s
                        .save_preset_tags
                        .text
                        .split(',')
                        .map(|t| t.trim().to_string())
                        .filter(|t| !t.is_empty())
                        .collect();
                    let mode = if s.save_preset_as_mode { "save-as" } else { "overwrite" };
                    let pid = s.client.active_preset_id.clone();
                    let fid = s.save_preset_folder_id.clone();
                    s.proto.save_preset_detailed(&pid, &name, &cat, &desc, &tags, &fid, mode);
                    s.save_preset_modal_open = false;
                })),
        );

    el().key("save-preset/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.save_preset_modal_open = false)
        .child(card)
}

/// Preset Details inspection modal (`preset-details-modal.html`).
pub fn build_preset_details_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(pid) = &s.preset_details_id else {
        return el();
    };
    let summary = s.client.find_preset_summary(pid);
    let title = summary
        .map(|p| p.name.clone())
        .unwrap_or_else(|| s.client.preset_title());
    let category = summary.map(|p| p.category.as_str()).unwrap_or("");
    let source = summary.map(|p| p.source.as_str()).unwrap_or("factory");

    let mut nodes_row = row().w_full().gap(6.0).wrap();
    if let Some(p) = &s.client.active_preset {
        if p.id == *pid || *pid == s.client.active_preset_id {
            for n in &p.graph.nodes {
                let dname = s.client.node_display_name(n);
                nodes_row = nodes_row.child(
                    el().px(8.0)
                        .py(4.0)
                        .radius(6.0)
                        .fill(theme.modal_bg_raised())
                        .border(1.0, theme.modal_border())
                        .child(text(dname).font(theme.ui_font(10.5, 600.0)).color(theme.modal_text())),
                );
            }
        }
    }

    let pid_load = pid.clone();
    let card = col()
        .key("pdet/card")
        .w(520.0)
        .padding(18.0)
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
                .gap(8.0)
                .child(text(title).font(theme.title_font(15.0)).color(theme.modal_text()))
                .child(
                    el().px(7.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.16))
                        .child(text(source.to_uppercase()).font(theme.ui_font(9.0, 700.0)).color(theme.accent())),
                )
                .child(spacer())
                .child(skinned_button("pdet/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(26.0), 26.0, 13.0, false, |s| {
                    s.preset_details_id = None;
                })),
        )
        .child(text(format!("Category: {}", if category.is_empty() { "General" } else { category })).font(theme.ui_font(11.5, 500.0)).color(theme.modal_text_secondary()))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(text("SIGNAL CHAIN").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(nodes_row),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("pdet/audition", theme, &s.assets, ButtonLook::Edged, Some(if s.client.demo_playing { "ui-stop" } else { "ui-play" }), Some(if s.client.demo_playing { "Stop Demo" } else { "Audition Demo" }), None, 28.0, 11.5, false, |s| {
                    s.proto.toggle_demo_play(&mut s.client);
                }))
                .child(skinned_button("pdet/load", theme, &s.assets, ButtonLook::Primary, None, Some("Load Preset"), None, 28.0, 11.5, false, move |s| {
                    s.proto.load_preset(&pid_load);
                    s.preset_details_id = None;
                })),
        );

    el().key("pdet/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| s.preset_details_id = None)
        .child(card)
}

/// Input Mode dropdown flyout (`Mono In 1`, `Mono In 2`, `Mono 1+2`, `Stereo`, `Dual mono`).
pub fn build_input_mode_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let modes: &[(&str, &str, &str)] = &[
        ("mono1", "Mono In 1", "Use left / channel 1 input (default guitar)"),
        ("mono2", "Mono In 2", "Use right / channel 2 input"),
        ("monoSum", "Mono 1+2", "Sum channels 1 and 2 to mono"),
        ("stereo", "Stereo", "True stereo L/R input"),
        ("dualMono", "Dual mono", "Route Input 1 & 2 independently in Multi-Rig"),
    ];
    let mut list = col().w_full().gap(3.0);
    for &(id, label, desc) in modes {
        let active = s.client.ext.input_mode.mode == id;
        list = list.child(
            row()
                .key(format!("imode/{id}"))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
                .border(1.0, if active { set_alpha(theme.accent(), 0.5) } else { Color::TRANSPARENT })
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.input_mode.mode = id.to_string();
                    s.proto.set_input_mode(id);
                    s.input_mode_flyout_open = false;
                })
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(text(label).font(theme.ui_font(12.0, 600.0)).color(if active { theme.accent() } else { theme.modal_text() }))
                        .child(text(desc).font(theme.ui_font(10.0, 400.0)).color(theme.modal_text_muted())),
                )
                .child(if active { icon_el(&s.assets, "ui-check", 12.0, theme.accent()) } else { el().size(12.0, 12.0) }),
        );
    }
    let card = col()
        .key("imode/card")
        .w(280.0)
        .padding(8.0)
        .gap(6.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(text("INPUT ROUTING").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()).px(6.0))
        .child(list);

    el().key("imode/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.input_mode_flyout_open = false)
        .child(card.absolute(60.0, 152.0))
}

/// Input Levelling & Global Pickup Match flyout (`inputCalibration.ts`).
pub fn build_input_levelling_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let il = &s.client.ext.input_levelling;
    let mut rows = col().w_full().gap(4.0);
    let none_active = il.active_id.is_empty();
    rows = rows.child(
        row()
            .key("il/none")
            .w_full()
            .px(10.0)
            .py(7.0)
            .center_y()
            .radius(6.0)
            .fill(if none_active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if none_active { set_alpha(theme.accent(), 0.5) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| {
                s.client.ext.input_levelling.active_id.clear();
                s.proto.send("selectInputLevellingProfile", json!({ "id": "" }));
            })
            .child(text("No levelling (0.0 dB)").font(theme.ui_font(12.0, 600.0)).color(if none_active { theme.accent() } else { theme.modal_text() })),
    );
    for prof in &il.profiles {
        let active = il.active_id == prof.id;
        let pid1 = prof.id.clone();
        let pid2 = prof.id.clone();
        rows = rows.child(
            row()
                .key(format!("il/p/{}", prof.id))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
                .border(1.0, if active { set_alpha(theme.accent(), 0.5) } else { Color::TRANSPARENT })
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.input_levelling.active_id = pid1.clone();
                    s.proto.send("selectInputLevellingProfile", json!({ "id": pid1 }));
                })
                .child(text(prof.name.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()).grow(1.0))
                .child(text(format!("{:+.1} dB", prof.trim_db)).font(theme.ui_font(11.0, 700.0)).color(theme.accent()))
                .child(skinned_button(&format!("il/del/{}", prof.id), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(22.0), 22.0, 11.0, false, move |s| {
                    s.proto.send("deleteInputLevellingProfile", json!({ "id": pid2 }));
                })),
        );
    }

    let card = col()
        .key("il/card")
        .w(320.0)
        .padding(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("Input Levelling").font(theme.title_font(13.0)).color(theme.modal_text()))
                .child(spacer())
                .child(text(format!("Peak {:.1} dBFS", s.client.telemetry.input.peak_db)).font(theme.ui_font(10.5, 600.0)).color(theme.modal_text_secondary())),
        )
        .child(rows)
        .child(skinned_button("il/train", theme, &s.assets, ButtonLook::Primary, None, Some("Train Input Level…"), None, 28.0, 11.5, false, |s| {
            s.input_levelling_flyout_open = false;
            s.input_levelling_modal_open = true;
            s.proto.send("startInputLevellingTraining", json!({}));
        }));

    el().key("il/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.input_levelling_flyout_open = false)
        .child(card.absolute(16.0, 152.0))
}

/// Train Input Level modal (`user-input-calibration-modal.html`).
pub fn build_input_levelling_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let il = &s.client.ext.input_levelling;
    let card = col()
        .key("il-mod/card")
        .w(440.0)
        .padding(18.0)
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
                .child(text("Train Input Level").font(theme.title_font(14.5)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button("ilm/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(26.0), 26.0, 13.0, false, |s| {
                    s.input_levelling_modal_open = false;
                    s.proto.send("stopInputLevellingTraining", json!({}));
                })),
        )
        .child(text("Strum hard open chords on your guitar to capture peak level and compute optimal input trim.").font(theme.ui_font(11.5, 400.0)).color(theme.modal_text_secondary()))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(metric_tile("LIVE PEAK", &format!("{:.1} dBFS", il.live_peak_dbfs), theme))
                .child(metric_tile("CAPTURED PEAK", &format!("{:.1} dBFS", il.captured_peak_dbfs), theme))
                .child(metric_tile("RECOMMENDED", &format!("{:+.1} dB", il.recommended_trim_db), theme)),
        )
        .child(
            row()
                .w_full()
                .h(32.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.input_levelling_name, theme.ui_font(12.0, 500.0))
                        .label("Guitar profile name")
                        .placeholder("Profile name (e.g. Strat Neck, Les Paul Bridge)…", theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.input_levelling_name),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button("ilm/reset", theme, &s.assets, ButtonLook::Edged, None, Some("Reset Peak Hold"), None, 28.0, 11.5, false, |s| {
                    s.proto.send("resetInputLevellingTraining", json!({}));
                }))
                .child(skinned_button("ilm/save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save Profile"), None, 28.0, 11.5, s.input_levelling_name.text.trim().is_empty(), |s| {
                    let name = s.input_levelling_name.text.trim().to_string();
                    s.proto.send("saveInputLevellingProfile", json!({ "name": name, "description": "" }));
                    s.proto.send("stopInputLevellingTraining", json!({}));
                    s.input_levelling_modal_open = false;
                })),
        );

    el().key("il-mod/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0x66000000))
        .on_press(|s: &mut AppState| {
            s.input_levelling_modal_open = false;
            s.proto.send("stopInputLevellingTraining", json!({}));
        })
        .child(card)
}

/// Global Gate Settings + Noise Floor Learn flyout (`gateSettings.ts`).
pub fn build_gate_settings_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let gl = &s.client.ext.gate_learn;
    let listening = gl.state == "listening" && gl.scope == "global";
    let floor_norm = ((gl.noise_floor_db + 96.0) / 96.0).clamp(0.0, 1.0) as f32;

    let card = col()
        .key("gate-fly/card")
        .w(320.0)
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("Global Noise Gate").font(theme.title_font(13.5)).color(theme.modal_text()))
                .child(spacer())
                .child(toggle_switch("gf/on", theme, gc.gate_enabled, true, |s| {
                    s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                    let on = s.client.global_chain.gate_enabled;
                    s.proto.set_global_chain_param("gate.enabled", json!(on));
                })),
        )
        .child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(text("NOISE FLOOR LEARN").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                        .child(spacer())
                        .child(skinned_button("gf/learn", theme, &s.assets, if listening { ButtonLook::Unsaved } else { ButtonLook::Primary }, None, Some(if listening { "Cancel" } else { "Learn (2s)" }), None, 24.0, 10.5, false, move |s| {
                            if listening {
                                s.proto.gate_learn("cancel", "global", "global_gate");
                            } else {
                                if !s.client.global_chain.gate_enabled {
                                    s.client.global_chain.gate_enabled = true;
                                    s.proto.set_global_chain_param("gate.enabled", json!(true));
                                }
                                s.proto.gate_learn("start", "global", "global_gate");
                            }
                        })),
                )
                .child(
                    el().w_full()
                        .h(8.0)
                        .radius(4.0)
                        .fill(theme.input())
                        .child(el().w(268.0 * floor_norm).h(8.0).radius(4.0).fill(theme.accent())),
                )
                .child(
                    text(if listening {
                        format!("Listening… {:.0}% (don't play guitar)", gl.progress * 100.0)
                    } else if gl.state == "done" {
                        format!("Learned floor {:.1} dB → threshold {:.1} dB", gl.noise_floor_db, gl.threshold_db)
                    } else {
                        format!("Current threshold: {:.0} dB", gc.gate_threshold_db)
                    })
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.modal_text_secondary()),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_around()
                .child(rotary_knob(
                    "gf/thresh",
                    theme,
                    &s.assets,
                    36.0,
                    ((gc.gate_threshold_db + 90.0) / 80.0).clamp(0.0, 1.0) as f32,
                    0.375,
                    "THRESHOLD",
                    &format!("{:.0}dB", gc.gate_threshold_db),
                    None,
                    |s, norm| {
                        let db = ((norm as f64) * 80.0 - 90.0).clamp(-90.0, -10.0);
                        s.client.global_chain.gate_threshold_db = db;
                        s.proto.set_global_chain_param("gate.threshold", json!(db));
                    },
                ))
                .child(rotary_knob(
                    "gf/attack",
                    theme,
                    &s.assets,
                    34.0,
                    ((gc.gate_attack_ms - 0.1) / 49.9).clamp(0.0, 1.0) as f32,
                    0.02,
                    "ATTACK",
                    &format!("{:.1}ms", gc.gate_attack_ms),
                    None,
                    |s, norm| {
                        let ms = 0.1 + (norm as f64) * 49.9;
                        s.client.global_chain.gate_attack_ms = ms;
                        s.proto.set_global_chain_param("gate.attack", json!(ms));
                    },
                ))
                .child(rotary_knob(
                    "gf/hold",
                    theme,
                    &s.assets,
                    34.0,
                    (gc.gate_hold_ms / 200.0).clamp(0.0, 1.0) as f32,
                    0.25,
                    "HOLD",
                    &format!("{:.0}ms", gc.gate_hold_ms),
                    None,
                    |s, norm| {
                        let ms = (norm as f64) * 200.0;
                        s.client.global_chain.gate_hold_ms = ms;
                        s.proto.set_global_chain_param("gate.hold", json!(ms));
                    },
                ))
                .child(rotary_knob(
                    "gf/rel",
                    theme,
                    &s.assets,
                    34.0,
                    ((gc.gate_release_ms - 10.0) / 490.0).clamp(0.0, 1.0) as f32,
                    0.22,
                    "RELEASE",
                    &format!("{:.0}ms", gc.gate_release_ms),
                    None,
                    |s, norm| {
                        let ms = 10.0 + (norm as f64) * 490.0;
                        s.client.global_chain.gate_release_ms = ms;
                        s.proto.set_global_chain_param("gate.release", json!(ms));
                    },
                )),
        );

    el().key("gate-fly/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.gate_settings_flyout_open = false)
        .child(card.absolute(112.0, 152.0))
}

/// Output DSP Status flyout (`outputStatus.ts` + `dspStatusReadout.ts`).
pub fn build_output_status_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let o = &s.client.telemetry.output;
    let dp = &s.client.ext.dsp_perf;
    let l = &dp.output_loudness;
    let lat_ms = if dp.sample_rate > 0.0 {
        (dp.total_latency_samples as f64 / dp.sample_rate) * 1000.0
    } else {
        0.0
    };

    let card = col()
        .key("out-stat/card")
        .w(340.0)
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("Output & DSP Status").font(theme.title_font(13.5)).color(theme.modal_text()))
                .child(spacer())
                .child(text(if o.clipped { "CLIP" } else { "OK" }).font(theme.ui_font(10.0, 700.0)).color(if o.clipped { theme.error() } else { theme.success() })),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(metric_tile("PEAK", &format!("{:.1} dBFS", o.peak_db), theme))
                .child(metric_tile("RMS", &format!("{:.1} dBFS", o.rms_db), theme))
                .child(metric_tile("HEADROOM", &format!("{:.1} dB", (-o.peak_db).max(0.0)), theme)),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(metric_tile("MOMENTARY", &format!("{:.1} LUFS", l.momentary), theme))
                .child(metric_tile("SHORT-TERM", &format!("{:.1} LUFS", l.short_term), theme))
                .child(metric_tile("INTEGRATED", &format!("{:.1} LUFS", l.integrated), theme)),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(metric_tile("DSP LOAD", &format!("{:.1}%", dp.dsp_load_percent), theme))
                .child(metric_tile("PEAK LOAD", &format!("{:.1}%", dp.peak_dsp_load_percent), theme))
                .child(metric_tile("LATENCY", &format!("{lat_ms:.1} ms"), theme)),
        );

    let x = (s.viewport[0] - 356.0).max(16.0);
    el().key("out-stat/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.output_status_flyout_open = false)
        .child(card.absolute(x, 152.0))
}

fn metric_tile(label: &str, value: &str, theme: &Theme) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .padding(8.0)
        .gap(3.0)
        .radius(6.0)
        .fill(theme.modal_bg_raised())
        .border(1.0, theme.modal_border())
        .child(text(label).font(theme.ui_font(8.5, 700.0).tracking(0.6)).color(theme.modal_text_muted()))
        .child(text(value).font(theme.ui_font(12.0, 700.0)).color(theme.modal_text()))
}

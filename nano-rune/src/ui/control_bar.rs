#![allow(dead_code)]

use crate::app_state::AppState;
use crate::theme::{Theme, apply_control_box, argb, backdrop_layers, set_alpha, visible};
use crate::ui::widgets::{
    ButtonLook, dressed, icon_el, level_meter, rotary_knob, skinned_button, toggle_switch,
};
use rune::{Cursor, El, col, el, row, spacer, text};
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

    // Left global group: Input meter + IN + GATE + TRANSPOSE
    let in_meter = col()
        .items_center()
        .gap(3.0)
        .child(level_meter(
            "ctrl/in-meter",
            theme,
            &s.assets,
            s.client.telemetry.input.peak_db,
            s.client.telemetry.input.clipped,
            66.0,
        ))
        .child(
            text("IN")
                .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                .color(theme.text_muted()),
        );

    let in_knob = rotary_knob(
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
            s.proto.set_global_param("inputGain", json!(db));
        },
    );

    let gate_cell = col()
        .items_center()
        .gap(3.0)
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
                s.proto.set_global_param("gateThreshold", json!(db));
            },
        ))
        .child(toggle_switch("ctrl/gate-on", theme, gc.gate_enabled, false, |s| {
            s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
            let on = s.client.global_chain.gate_enabled;
            s.proto.set_global_param("gateEnabled", json!(on));
        }));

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
            s.proto.set_global_param("transposeSemitones", json!(st));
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

    let toolbar = row()
        .center_y()
        .gap(5.0)
        .child(skinned_button(
            "tb/new",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-new"),
            if labelled { Some("NEW") } else { None },
            if labelled { None } else { Some(28.0) },
            26.0,
            12.0,
            false,
            |s| s.proto.new_preset(),
        ))
        .child(skinned_button(
            "tb/save",
            theme,
            &s.assets,
            if s.client.active_preset_dirty { ButtonLook::Unsaved } else { ButtonLook::Tool },
            Some("ui-save"),
            Some("SAVE"),
            None,
            26.0,
            12.0,
            s.client.active_preset.is_none(),
            |s| s.proto.save_preset(&s.client),
        ))
        .child(vdiv())
        .child(skinned_button(
            "tb/random",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-random"),
            None,
            Some(26.0),
            26.0,
            12.0,
            false,
            |s| s.proto.load_random_preset(&s.client),
        ))
        .child(vdiv())
        .child(skinned_button(
            "tb/back",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-undo"),
            None,
            Some(26.0),
            26.0,
            13.0,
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
            Some(26.0),
            26.0,
            13.0,
            !can_fwd,
            |s| {
                if s.client.preset_trail_pos + 1 < s.client.preset_trail.len() {
                    s.client.preset_trail_pos += 1;
                    let id = s.client.preset_trail[s.client.preset_trail_pos].clone();
                    s.proto.load_preset(&id);
                }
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
            s.proto.set_global_param("eqEnabled", json!(on));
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
                s.proto.set_global_param("doublerDelay", json!(ms));
            },
        ))
        .child(toggle_switch("ctrl/doubler-on", theme, gc.doubler_enabled, false, |s| {
            s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
            let on = s.client.global_chain.doubler_enabled;
            s.proto.set_global_param("doublerEnabled", json!(on));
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
            s.proto.set_global_param("outputGain", json!(db));
        },
    );

    let out_meter = col()
        .items_center()
        .gap(3.0)
        .child(level_meter(
            "ctrl/out-meter",
            theme,
            &s.assets,
            s.client.telemetry.output.peak_db,
            s.client.telemetry.output.clipped,
            66.0,
        ))
        .child(skinned_button(
            "ctrl/mute",
            theme,
            &s.assets,
            if s.client.output_muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
            Some(if s.client.output_muted { "ui-out-muted" } else { "ui-out-speaker" }),
            None,
            Some(24.0),
            20.0,
            13.0,
            false,
            |s| {
                let m = !s.client.output_muted;
                s.proto.set_output_muted(&mut s.client, m);
            },
        ));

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
                        s.proto.set_global_param("inputGain", json!(db));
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
                                s.proto.set_global_param("gateThreshold", json!(db));
                            },
                        ))
                        .child(toggle_switch("sheet/gate-on", theme, gc.gate_enabled, false, |s| {
                            s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                            let on = s.client.global_chain.gate_enabled;
                            s.proto.set_global_param("gateEnabled", json!(on));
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
                        s.proto.set_global_param("transposeSemitones", json!(st));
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
                                s.proto.set_global_param("doublerDelay", json!(ms));
                            },
                        ))
                        .child(toggle_switch("sheet/doubler-on", theme, gc.doubler_enabled, false, |s| {
                            s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
                            let on = s.client.global_chain.doubler_enabled;
                            s.proto.set_global_param("doublerEnabled", json!(on));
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
                        s.proto.set_global_param("outputGain", json!(db));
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

/// Global 4-band EQ modal dialog.
pub fn build_global_eq_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let labels = ["Low", "Low-Mid", "High-Mid", "High"];
    let mut bands_row = row().w_full().justify_around().gap(10.0);
    for (idx, band) in gc.eq_bands.iter().enumerate() {
        let lbl = labels[idx];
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
                        s.proto.set_global_param(&format!("eqBand{idx}Gain"), json!(g));
                    },
                )),
        );
    }

    let card = col()
        .key("geq/card")
        .w(480.0)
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
                .child(toggle_switch("geq/on", theme, gc.eq_enabled, true, |s| {
                    s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
                    let on = s.client.global_chain.eq_enabled;
                    s.proto.set_global_param("eqEnabled", json!(on));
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

use super::*;

/// Skinned preset selector pill (using `presetDisplay` DisplaySkin — e.g., LCD screen in Studio 2003, warm amber glow in Studio 1973, sleek dark pill in Dark).
pub fn build_preset_pill(s: &AppState, theme: &Theme, h: f32, badges: bool) -> El {
    let title = s.client.preset_title();
    let pid = s.client.active_preset_id.clone();
    let fav = s.client.favorite_preset_ids.contains(&pid);
    let source = s
        .client
        .find_preset_summary(&pid)
        .map(|p| p.source.as_str())
        .unwrap_or("factory");
    let badge_base = if s.client.active_preset_created {
        tr("common.new")
    } else {
        match source {
            "factory" => tr("common.factory"),
            "user" => tr("common.user"),
            "archive" => tr("common.archive"),
            "imported" => tr("common.imported2"),
            _ => "",
        }
    };
    let badge_text = if s.client.active_preset_dirty {
        if badge_base.is_empty() {
            tr("app.unsaved").to_string()
        } else {
            tr_args("app.unsaved2", &[("badge", &badge_base)])
        }
    } else {
        badge_base.to_string()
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
        .pl(4.0)
        .pr(8.0)
        .py(2.0)
        .gap(0.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.toggle_preset_chooser();
        });

    // Dragged onto a setlist pad or a folder, as the web UI's preset label.
    if !pid.is_empty() {
        let drag = crate::app_state::PresetDrag {
            preset_id: pid.clone(),
            name: title.to_string(),
        };
        pill = pill
            .drag_payload(drag.clone())
            .drag_preview_label(drag.name.clone())
            .on_payload_drag_start(move |s: &mut AppState, _p, _tx| s.dragging_preset = Some(drag.clone()))
            .on_payload_drag_end(|s: &mut AppState, _o, _tx| s.dragging_preset = None);
    }

    if disp.face.drawn {
        let r = disp.face.box_.radius.min(h * 0.5);
        pill = apply_control_box(pill, &disp.face.box_, Some(r));

        for layer in backdrop_layers(&theme.skin.backdrops.preset_display, r, |rel| s.assets.image(rel)) {
            pill = pill.child(layer);
        }
    } else {
        pill = pill
            .radius(theme.corner(10.0))
            .fill(theme.input())
            .border(
                1.0,
                if s.client.active_preset_dirty {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    set_alpha(theme.text(), 0.06)
                },
            )
            .hover_border(set_alpha(theme.text(), 0.14));
    }

    // The studio themes write everything on this display in its own ink.
    let is_green_lcd = matches!(theme.id(), "studio" | "studio-2003");
    let pid_for_fav = pid.clone();
    let heart = el()
        .key("preset/fav")
        .role("button")
        .focusable(true)
        .label(tr("presets.toggleFavorite"))
        .help(tr("presets.toggleFavorite"))
        .size(32.0, (h - 4.0).max(20.0))
        .center()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.proto.set_preset_favorite(&mut s.client, &pid_for_fav, !fav);
        })
        .child(icon_el(
            &s.assets,
            if fav { "ui-heart-filled" } else { "ui-heart" },
            15.0,
            if fav && is_green_lcd {
                text_col
            } else if fav {
                theme.preset_favorite()
            } else {
                set_alpha(text_col, 0.7)
            },
        ));

    let name_font = if disp.face.drawn {
        let mut st = theme.control_text_style(&disp.text);
        st.size = 11.0;
        st
    } else {
        theme.ui_font(11.0, 700.0).tracking(0.55)
    };
    let name_el = text(title)
        .px(10.0)
        .font(name_font)
        .color(text_col)
        .truncate()
        .grow(1.0)
        .min_w(0.0);

    pill = pill.child(heart).child(name_el);

    if badges && !badge_text.is_empty() {
        let badge_r = if disp.face.drawn {
            disp.face.box_.radius.min(3.0)
        } else {
            4.0
        };
        let (badge_fill, badge_fg) = if is_green_lcd && s.client.active_preset_dirty {
            (argb(0xD9102016), argb(0xFFE8FFF0))
        } else if disp.face.drawn {
            (
                set_alpha(text_col, 0.10),
                if s.client.active_preset_dirty {
                    theme.accent()
                } else {
                    set_alpha(text_col, 0.72)
                },
            )
        } else {
            (
                set_alpha(theme.text(), 0.06),
                if s.client.active_preset_dirty {
                    theme.accent()
                } else {
                    set_alpha(theme.text(), 0.62)
                },
            )
        };
        pill = pill.child(
            el().px(7.0).py(2.0).radius(badge_r).fill(badge_fill).child(
                text(&badge_text)
                    .font(theme.ui_font(9.0, 700.0).tracking(0.54))
                    .color(badge_fg),
            ),
        );
    }

    pill.help(tr("app.openPresetLibrary")).help_keys(["Ctrl", "O"])
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum TbLook {
    /// `.preset-action-btn`: uses `theme.skin.keys.tool` when drawn, else flat until hover (tinted while menu open).
    Tool(bool),
    /// The unsaved Save (`.preset-action-btn-unsaved`).
    Unsaved,
    /// Publish (`.preset-action-btn-primary`): uses `theme.skin.keys.primary` when drawn, else accent-tinted.
    Share,
}

/// A WebView preset-toolbar button (`preset-library/toolbar.css`): 28 px tall, 12 px icon,
/// optional uppercase 10 px bold label and optional 9 px menu caret.
#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn tb_btn<F>(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: Option<&str>,
    label: Option<&str>,
    chevron: bool,
    tight: bool,
    look: TbLook,
    disabled: bool,
    on_click: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    let face = tb_btn_face(key, s, theme, icon, label, chevron, tight, look, disabled);

    if disabled { face } else { face.on_press(on_click) }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn tb_btn_face(
    key: &str,
    s: &AppState,
    theme: &Theme,
    icon: Option<&str>,
    label: Option<&str>,
    chevron: bool,
    tight: bool,
    look: TbLook,
    disabled: bool,
) -> El {
    let size = if tight { PresetKeys::KEY[1] } else { PresetKeys::KEY[0] };
    let menu = if tight {
        PresetKeys::MENU[1]
    } else {
        PresetKeys::MENU[0]
    };

    let skin_key = match look {
        TbLook::Tool(true) if theme.skin.keys.on.drawn => Some((&theme.skin.keys.on, &theme.skin.backdrops.key_on)),
        TbLook::Tool(_) if theme.skin.keys.tool.drawn => Some((&theme.skin.keys.tool, &theme.skin.backdrops.key_tool)),
        TbLook::Share if theme.skin.keys.primary.drawn => {
            Some((&theme.skin.keys.primary, &theme.skin.backdrops.key_primary))
        }
        _ => None,
    };

    let ink = match look {
        TbLook::Unsaved => theme.preset_unsaved_ink(),
        TbLook::Share => match skin_key {
            Some((ks, _)) if visible(ks.ink) => argb(ks.ink),
            _ => theme.text(),
        },
        TbLook::Tool(_) => match skin_key {
            Some((ks, _)) if visible(ks.ink) => argb(ks.ink),
            _ => theme.text(),
        },
    };

    let mut b = row()
        .key(key)
        .role("button")
        .h(28.0)
        .gap(if chevron { 3.0 } else { 5.0 })
        .center();

    if label.is_some() {
        b = b.px(8.0);
    } else if chevron {
        b = b.min_w(menu).pl(7.0).pr(5.0);
    } else {
        b = b.w(size);
    }

    if let Some((ks, bd)) = skin_key {
        let r = ks.box_.radius.min(14.0);
        b = apply_control_box(b, &ks.box_, Some(r));

        if ks.wall > 0.0 && visible(ks.wall_bottom) {
            b = b.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(ks.wall.min(4.0))
                    .radius(r)
                    .gradient(argb(ks.wall_top), argb(ks.wall_bottom)),
            );

            if ks.wall_edge > 0.0 && visible(ks.wall_edge_colour) {
                b = b.child(
                    el().pin(Some(0.0), None, Some(0.0), Some(ks.wall.min(4.0)))
                        .h(ks.wall_edge.min(1.5))
                        .fill(argb(ks.wall_edge_colour)),
                );
            }
        }

        for layer in backdrop_layers(bd, r, |rel| s.assets.image(rel)) {
            b = b.child(layer);
        }

        if matches!(look, TbLook::Share) {
            b = b.hover_brightness(1.08);
        } else {
            b = b.hover_fill(set_alpha(theme.text(), 0.12));
        }
    } else {
        match look {
            TbLook::Tool(true) => {
                b = b
                    .radius(8.0)
                    .fill(set_alpha(theme.text(), 0.12))
                    .hover_fill(set_alpha(theme.text(), 0.16));
            }
            TbLook::Tool(false) => {
                b = b
                    .radius(8.0)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(set_alpha(theme.text(), 0.12));
            }
            TbLook::Unsaved => {
                b = b
                    .radius(8.0)
                    .fill(set_alpha(theme.preset_unsaved_border(), 0.18))
                    .border(1.0, set_alpha(theme.preset_unsaved_border(), 0.38))
                    .hover_fill(set_alpha(theme.preset_unsaved_border(), 0.28));
            }
            TbLook::Share => {
                b = b
                    .radius(8.0)
                    .fill(set_alpha(theme.accent(), 0.14))
                    .border(1.0, set_alpha(theme.accent(), 0.64))
                    .hover_fill(set_alpha(theme.accent(), 0.22));
            }
        }
    }

    if let Some(ic) = icon {
        b = b.child(icon_el(&s.assets, ic, 12.0, ink));
    }

    if let Some(l) = label {
        b = b.child(text(l).font(theme.ui_font(10.0, 700.0).tracking(0.6)).color(ink));
    }

    if chevron {
        b = b.child(icon_el(&s.assets, "ui-caret", 9.0, set_alpha(ink, 0.7)));
    }

    if disabled {
        b.opacity(0.35).disabled(true).focusable(false)
    } else {
        b.focusable(true).cursor(Cursor::Pointer)
    }
}

/// The peak readout over a control-bar meter (`-∞ dB` in silence).
/// Fixed-width box so live telemetry changes never shift the control bar layout.
pub(super) fn meter_readout(
    key: &str,
    theme: &Theme,
    s: &AppState,
    pick: fn(&TelemetryState) -> LevelReading,
    width: f32,
) -> El {
    let label = s.live_levels.text(key, &s.client.telemetry, move |t| {
        let r = pick(t);
        let peak_db = if r.peak_hold_at.is_some() {
            r.peak_hold_db
        } else {
            r.peak_db
        };

        if !peak_db.is_finite() || peak_db <= -60.0 {
            "-∞ dB".to_string()
        } else {
            let rounded = peak_db.round() as i32;

            if rounded > 0 {
                format!("+{rounded} dB")
            } else {
                format!("{rounded} dB")
            }
        }
    });
    text(&*label.get())
        .key(key)
        .w(width)
        .h(10.0)
        .align(Align::Center)
        .font(theme.ui_font(9.0, 500.0))
        .color(if theme.id() == "studio-1973" {
            theme.text()
        } else {
            theme.text_muted()
        })
        .live_text(&label)
}

/// Compact Controls popover sheet (opened by the `CONTROLS` button in compact mode).
pub fn build_controls_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let gc = &s.client.global_chain;
    let card_w = s.fit_w(540.0);
    let card = col()
        .key("controls-sheet/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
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
                .child(
                    text(tr("app.globalControls"))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    skinned_button(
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
                    )
                    .help(tr("common.close")),
                ),
        )
        .child({
            let pick_raw_in: fn(&TelemetryState) -> LevelReading =
                |t| if t.has_raw_input { t.raw_input } else { t.input };
            row()
                .w_full()
                .justify_around()
                .center_y()
                .gap(10.0)
                .flex_wrap()
                .child(
                    col()
                        .items_center()
                        .gap(3.0)
                        .child(meter_readout("sheet/in-readout", theme, s, pick_raw_in, 50.0))
                        .child(level_meter("sheet/in-meter", theme, s, pick_raw_in, 54.0)),
                )
                .child(with_midi_learn(
                    rotary_knob_editable(
                        s,
                        "sheet/in",
                        theme,
                        36.0,
                        ((gc.input_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        tr("common.in"),
                        &fmt_signed_db(gc.input_gain_db),
                        format!("{:.1}", gc.input_gain_db),
                        None,
                        |s, norm| {
                            let db = ((norm as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                            s.client.global_chain.input_gain_db = db;
                            s.proto.set_global_chain_param("input.gain", json!(db));
                        },
                        |s, v| {
                            let db = v.clamp(-12.0, 12.0);
                            s.client.global_chain.input_gain_db = db;
                            s.proto.set_global_chain_param("input.gain", json!(db));
                        },
                    ),
                    "global.inputTrim".to_string(),
                    tr("app.globalInputTrim").to_string(),
                ))
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(
                            rotary_knob_editable(
                                s,
                                "sheet/gate",
                                theme,
                                36.0,
                                ((gc.gate_threshold_db + 80.0) / 80.0).clamp(0.0, 1.0) as f32,
                                0.25,
                                tr("common.gate"),
                                &format!("{:.0} dB", gc.gate_threshold_db),
                                format!("{:.0}", gc.gate_threshold_db),
                                None,
                                |s, norm| {
                                    let db = ((norm as f64) * 80.0 - 80.0).clamp(-80.0, 0.0);
                                    s.client.global_chain.gate_threshold_db = db;
                                    s.proto.set_global_chain_param("gate.threshold", json!(db));
                                },
                                |s, v| {
                                    let db = v.clamp(-80.0, 0.0);
                                    s.client.global_chain.gate_threshold_db = db;
                                    s.proto.set_global_chain_param("gate.threshold", json!(db));
                                },
                            )
                            .opacity(if gc.gate_enabled { 1.0 } else { 0.48 }),
                        )
                        .child(mini_toggle_switch("sheet/gate-on", theme, gc.gate_enabled, |s| {
                            s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                            let on = s.client.global_chain.gate_enabled;
                            s.proto.set_global_chain_param("gate.enabled", json!(on));
                        })),
                )
                .child(rotary_knob_editable(
                    s,
                    "sheet/transpose",
                    theme,
                    36.0,
                    ((gc.transpose_semitones + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                    0.5,
                    tr("common.transpose"),
                    &format!("{:+.0} st", gc.transpose_semitones),
                    format!("{:.0}", gc.transpose_semitones),
                    None,
                    |s, norm| {
                        let st = ((norm as f64) * 24.0 - 12.0).round().clamp(-12.0, 12.0);
                        s.client.global_chain.transpose_semitones = st;
                        s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
                        s.proto
                            .set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
                    },
                    |s, v| {
                        let st = v.round().clamp(-12.0, 12.0);
                        s.client.global_chain.transpose_semitones = st;
                        s.proto.set_global_chain_param("transpose.semitones", json!(st as i32));
                        s.proto
                            .set_global_chain_param("transpose.enabled", json!(st.abs() > 0.1));
                    },
                ))
                .child(
                    col()
                        .items_center()
                        .gap(6.0)
                        .child(
                            rotary_knob_editable(
                                s,
                                "sheet/doubler",
                                theme,
                                36.0,
                                ((gc.doubler_delay_ms - 0.5) / 49.5).clamp(0.0, 1.0) as f32,
                                ((6.0 - 0.5) / 49.5) as f32,
                                tr("common.doubler"),
                                &format!("{:.2} ms", gc.doubler_delay_ms),
                                format!("{:.2}", gc.doubler_delay_ms),
                                None,
                                |s, norm| {
                                    let ms = (0.5 + (norm as f64) * 49.5).clamp(0.5, 50.0);
                                    s.client.global_chain.doubler_delay_ms = ms;
                                    s.proto.set_global_chain_param("doubler.delay", json!(ms));
                                },
                                |s, v| {
                                    let ms = v.clamp(0.5, 50.0);
                                    s.client.global_chain.doubler_delay_ms = ms;
                                    s.proto.set_global_chain_param("doubler.delay", json!(ms));
                                },
                            )
                            .opacity(if gc.doubler_enabled { 1.0 } else { 0.48 }),
                        )
                        .child(mini_toggle_switch("sheet/doubler-on", theme, gc.doubler_enabled, |s| {
                            s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
                            let on = s.client.global_chain.doubler_enabled;
                            s.proto.set_global_chain_param("doubler.enabled", json!(on));
                        })),
                )
                .child(with_midi_learn(
                    rotary_knob_editable(
                        s,
                        "sheet/out",
                        theme,
                        36.0,
                        ((gc.output_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        tr("common.out"),
                        &fmt_signed_db(gc.output_gain_db),
                        format!("{:.1}", gc.output_gain_db),
                        None,
                        |s, norm| {
                            let db = ((norm as f64) * 24.0 - 12.0).clamp(-12.0, 12.0);
                            s.client.global_chain.output_gain_db = db;
                            s.proto.set_global_chain_param("output.gain", json!(db));
                        },
                        |s, v| {
                            let db = v.clamp(-12.0, 12.0);
                            s.client.global_chain.output_gain_db = db;
                            s.proto.set_global_chain_param("output.gain", json!(db));
                        },
                    ),
                    "global.outputTrim".to_string(),
                    tr("app.globalOutputTrim").to_string(),
                ))
                .child(
                    col()
                        .items_center()
                        .gap(3.0)
                        .child(meter_readout("sheet/out-readout", theme, s, |t| t.output, 50.0))
                        .child(level_meter("sheet/out-meter", theme, s, |t| t.output, 54.0)),
                )
        })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(skinned_button(
                    "sheet/in-mode",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.inputMode")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.input_mode_flyout_open = true;
                    },
                ))
                .child(skinned_button(
                    "sheet/in-lvl",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.inputLevelling")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.input_levelling_flyout_open = true;
                    },
                ))
                .child(skinned_button(
                    "sheet/gate-cfg",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.gateLearn")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.gate_settings_flyout_open = true;
                    },
                ))
                .child(skinned_button(
                    "sheet/eq",
                    theme,
                    &s.assets,
                    if gc.eq_enabled {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("app.4BandEq")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.global_eq_open = true;
                        s.proto.watch_spectrum("post", "global_eq");
                        s.last_spectrum_watch_key = "post::global_eq".to_string();
                    },
                ))
                .child(skinned_button(
                    "sheet/out-status",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.outputStatus")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.controls_sheet_open = false;
                        s.output_status_flyout_open = true;
                        let items = output_status_shown_items(s);

                        if output_status_shows_loudness(&items) {
                            s.proto.watch_loudness("output", "");
                        }
                    },
                ))
                .child(spacer())
                .child(skinned_button(
                    "sheet/mute",
                    theme,
                    &s.assets,
                    if s.client.output_muted {
                        ButtonLook::Unsaved
                    } else {
                        ButtonLook::Edged
                    },
                    Some(if s.client.output_muted {
                        "ui-out-muted"
                    } else {
                        "ui-out-speaker"
                    }),
                    Some(if s.client.output_muted {
                        tr("common.muted")
                    } else {
                        tr("common.mute")
                    }),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        let m = !s.client.output_muted;
                        s.proto.set_output_muted(&mut s.client, m);
                    },
                )),
        );

    el().key("controls-sheet/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.controls_sheet_open = false)
        .child(card)
}

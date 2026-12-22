use super::*;

/// Input Mode dropdown flyout: the modes with their routing icons, what stands in the way of each,
/// the fallback badge and the note, all as the engine words them.
pub fn build_input_mode_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let im = &s.client.ext.input_mode;
    let mut list = col().w_full().gap(4.0);

    for option in &im.options {
        let active = im.shown_mode == option.mode;
        let disabled = !option.unavailable.is_empty();
        let desc = if disabled {
            &option.unavailable
        } else {
            &option.description
        };

        let icon_badge = el()
            .size(46.0, 34.0)
            .center()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { theme.input() })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.55)
                } else {
                    theme.modal_border()
                },
            )
            .child(icon_rect_el(
                &s.assets,
                &option.icon,
                30.0,
                20.0,
                if active {
                    theme.accent()
                } else {
                    theme.modal_text_secondary()
                },
            ));

        let mut row_el = row()
            .key(format!("imode/{}", option.mode))
            .role("option")
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(10.0)
            .center_y()
            .radius(7.0)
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
            .child(icon_badge)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(option.name.as_str())
                            .font(theme.ui_font(12.0, 600.0))
                            .color(if active { theme.accent() } else { theme.modal_text() }),
                    )
                    .child(
                        text(desc.as_str())
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                    ),
            )
            .child(if active {
                icon_el(&s.assets, "ui-check", 13.0, theme.accent())
            } else {
                el().size(13.0, 13.0)
            });

        if disabled {
            row_el = row_el.opacity(0.45).disabled(true).focusable(false);
        } else {
            let id = option.mode.clone();
            row_el = row_el
                .focusable(true)
                .hover_fill(set_alpha(theme.modal_text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.ext.input_mode.choose(&id);
                    s.hide_other_input_hint();
                    s.proto.set_input_mode(&id);
                    s.input_mode_flyout_open = false;
                });
        }

        list = list.child(row_el);
    }

    let mut card = col()
        .key("imode/card")
        .w(s.fit_w(316.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(10.0)
        .gap(6.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .px(4.0)
                .center_y()
                .child(
                    text(tr("app.inputRouting"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(if !im.fallback.is_empty() {
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.warning(), 0.16))
                        .child(
                            text(tr_args("common.running", &[("effectiveMode", &im.fallback)]))
                                .font(theme.ui_font(9.0, 700.0))
                                .color(theme.warning()),
                        )
                } else {
                    el()
                }),
        )
        .child(list);

    if !im.note.is_empty() {
        card = card.child(
            el().w_full().px(6.0).pt(4.0).child(
                text(im.note.as_str())
                    .font(theme.ui_font(10.0, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap(),
            ),
        );
    }

    let (ax, ay) = if let Some(r) = s.anchor_rects.get("anchor/input-mode").copied() {
        // record_anchor reports [x, y, width, height]: open under the trigger's bottom edge.
        (
            r[0].clamp(8.0, (s.viewport[0] - s.fit_w(316.0) - 8.0).max(8.0)),
            (r[1] + r[3] + 6.0).clamp(8.0, (s.viewport[1] - 260.0).max(8.0)),
        )
    } else {
        (
            56.0_f32.min((s.viewport[0] - 8.0).max(8.0)),
            152.0_f32.min((s.viewport[1] - 8.0).max(8.0)),
        )
    };

    el().key("imode/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.input_mode_flyout_open = false)
        .child(card.absolute(ax, ay))
}

/// Non-modal popover anchored under the input mode trigger when sustained audio is detected
/// on the unselected mono input channel (matching `core/ui/ts/inputModeHint.ts`).
pub fn build_other_input_hint_overlay(s: &AppState, theme: &Theme) -> El {
    let h = &s.client.ext.other_input_hint;
    let Some(sugg) = h.suggested_mode.clone() else {
        return el();
    };
    let active_num = if sugg == "mono2" { 2 } else { 1 };
    let current_num = if h.source_mode == "mono2" { 2 } else { 1 };
    let icon_name = if sugg == "mono2" { "ui-im-mono2" } else { "ui-im-mono1" };
    let sugg_click = sugg.clone();

    let card = col()
        .key("imode-hint/card")
        .w(s.fit_w(258.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(10.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.accent())
        .shadow(8.0, 24.0, argb(0x77000000))
        .on_hover_change(|s: &mut AppState, hovered, _tx| {
            s.client.ext.other_input_hint.hovered = hovered;

            if !hovered {
                s.client.ext.other_input_hint.shown_at = Some(std::time::Instant::now());
            }
        })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_start()
                .child(
                    el().size(38.0, 28.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.accent_tint())
                        .border(1.0, set_alpha(theme.accent(), 0.5))
                        .child(icon_rect_el(&s.assets, icon_name, 26.0, 17.0, theme.accent())),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(tr_args("common.signalOnInput", &[("activeInputNum", &active_num)]))
                                .font(theme.ui_font(11.5, 700.0))
                                .color(theme.modal_text()),
                        )
                        .child(
                            text(tr_args(
                                "common.inputIsCurrentlySelected",
                                &[("inputNum", &current_num)],
                            ))
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.modal_text_muted()),
                        ),
                )
                .child(
                    el().key("imode-hint/close")
                        .role("button")
                        .focusable(true)
                        .size(20.0, 20.0)
                        .center()
                        .radius(4.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.1))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| s.dismiss_other_input_hint())
                        .child(icon_el(&s.assets, "ui-close", 11.0, theme.modal_text_muted())),
                ),
        )
        .child(skinned_button(
            "imode-hint/switch",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(&tr_args("common.switchToInput", &[("activeInputNum", &active_num)])),
            None,
            26.0,
            11.0,
            false,
            move |s| {
                s.client.ext.input_mode.choose(&sugg_click);
                s.hide_other_input_hint();
                s.proto.set_input_mode(&sugg_click);
            },
        ));

    let (ax, ay) = if let Some(r) = s.anchor_rects.get("anchor/input-mode").copied() {
        let cx = r[0] + r[2] * 0.5 - 129.0;
        (
            cx.clamp(8.0, (s.viewport[0] - s.fit_w(258.0) - 8.0).max(8.0)),
            (r[1] + r[3] + 6.0).clamp(8.0, (s.viewport[1] - 110.0).max(8.0)),
        )
    } else {
        (
            50.0_f32.min((s.viewport[0] - 8.0).max(8.0)),
            152.0_f32.min((s.viewport[1] - 8.0).max(8.0)),
        )
    };

    card.absolute(ax, ay)
}

/// Input Level Training modal (`user-input-calibration-modal.html`).
pub fn build_input_levelling_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let il = &s.client.ext.input_levelling;
    let has_capture = il.captured_peak_dbfs.is_finite() && il.captured_peak_dbfs > -90.0;
    let train_tile = |title: &str, value: String, sub: &str| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .padding(10.0)
            .gap(4.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(1.0, theme.modal_border())
            .child(
                text(title)
                    .font(theme.ui_font(9.0, 700.0).tracking(0.6))
                    .color(theme.modal_text_muted()),
            )
            .child(text(value).font(theme.title_font(16.0)).color(theme.accent()))
            .child(
                text(sub)
                    .font(theme.ui_font(9.5, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap(),
            )
    };
    let live_str = if il.live_peak_dbfs.is_finite() && il.live_peak_dbfs > -115.0 {
        format!("{:.1} dBFS", il.live_peak_dbfs)
    } else {
        "—".to_string()
    };
    let cap_str = if has_capture {
        format!("{:.1} dBFS", il.captured_peak_dbfs)
    } else {
        "—".to_string()
    };
    let trim_str = if has_capture {
        fmt_signed_db(il.recommended_trim_db)
    } else {
        "—".to_string()
    };
    let target_str = format!("{:.1} dBFS", il.target_peak_dbfs);
    let status_msg = if il.clipped {
        tr("app.inputClippedLowerYourAudio").to_string()
    } else if has_capture {
        tr_args(
            "settings.capturedSavingThisProfileWill",
            &[
                ("capturedPeakDbfs", &cap_str),
                ("recommendedTrimDb", &trim_str),
                ("targetPeakDbfs", &target_str),
            ],
        )
    } else {
        tr("audio.playYourLoudestPickingOr").to_string()
    };
    let card = col()
        .key("il-mod/card")
        .w(s.fit_w(500.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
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
                .child(
                    text(tr("audio.inputLevelTraining"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "ilm/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    13.0,
                    false,
                    |s| {
                        s.input_levelling_modal_open = false;
                        s.proto.stop_input_levelling_training();
                    },
                )),
        )
        .child(
            text(tr("audio.playTheLoudestPickingOr"))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(train_tile(
                    tr_upper("common.livePeak"),
                    live_str,
                    tr("audio.rawInputBeforeAnyTrim"),
                ))
                .child(train_tile(
                    tr_upper("common.capturedPeak"),
                    cap_str,
                    tr("audio.peakHoldSavedIntoThis"),
                ))
                .child(train_tile(
                    tr_upper("common.recommendedTrim"),
                    trim_str,
                    tr("audio.appliedGloballyBeforeTheChain"),
                )),
        )
        .child(
            row()
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(10.0)
                .center_y()
                .radius(8.0)
                .fill(if il.clipped {
                    set_alpha(theme.error(), 0.16)
                } else {
                    theme.modal_bg_raised()
                })
                .border(
                    1.0,
                    if il.clipped {
                        theme.error()
                    } else {
                        theme.modal_border()
                    },
                )
                .child(
                    text(status_msg)
                        .font(theme.ui_font(10.5, if il.clipped { 600.0 } else { 500.0 }))
                        .color(if il.clipped {
                            theme.error()
                        } else {
                            theme.modal_text_secondary()
                        })
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(skinned_button(
                    "ilm/reset",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    narrow_icon("ui-refresh"),
                    Some(tr("common.resetPeakHold")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.send("resetInputLevellingTraining", json!({}));
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("app.guitarProfileName"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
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
                                .single_line()
                                .label(tr("app.guitarProfileName"))
                                .placeholder(tr("app.profileNameEGStrat"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.input_levelling_name),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.description"))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.6))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    el().w_full()
                        .h(62.0)
                        .padding(8.0)
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.input_levelling_desc, theme.ui_font(11.5, 400.0))
                                .label(tr("app.profileDescription"))
                                .placeholder(tr("app.optionalNotesEGInterface"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .w_full()
                                .h_full()
                                .on_edit(|s: &mut AppState| &mut s.input_levelling_desc),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "ilm/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.cancel")),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| {
                        s.input_levelling_modal_open = false;
                        s.proto.stop_input_levelling_training();
                    },
                ))
                .child(skinned_button(
                    "ilm/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.saveProfile")),
                    None,
                    28.0,
                    11.5,
                    s.input_levelling_name.text.trim().is_empty() || il.clipped || !has_capture,
                    |s| {
                        let name = s.input_levelling_name.text.trim().to_string();
                        let desc = s.input_levelling_desc.text.trim().to_string();
                        s.client.ext.input_levelling.save_succeeded = false;
                        s.proto.send(
                            "saveInputLevellingProfile",
                            json!({ "name": name, "description": desc }),
                        );
                    },
                )),
        );

    el().key("il-mod/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            s.input_levelling_modal_open = false;
            s.proto.stop_input_levelling_training();
        })
        .child(card)
}

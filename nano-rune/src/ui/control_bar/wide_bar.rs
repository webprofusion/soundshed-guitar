use super::*;

pub(super) fn wide_stack_label(theme: &Theme, label: &str) -> El {
    let mut st = theme.control_text_style(&theme.skin.label);
    st.size = 9.0;
    let txt = if theme.skin.label.upper {
        label.to_uppercase()
    } else {
        label.to_string()
    };
    // Studio 1973 silk-screens cream legends (`--s73-cream`) onto its dark teak control bar
    // (`studio-1973-skin.css`), whereas `theme.skin.label.colour` is the softer effect-panel label.
    let col = if theme.id() == "studio-1973" {
        theme.text()
    } else {
        argb(theme.skin.label.colour)
    };
    text(txt).font(st).color(col)
}

pub(super) fn wide_pill_btn_base(theme: &Theme, key: &str, w: f32, h: f32, active: bool, active_col: Color) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .size(w, h)
        .center()
        .radius(h * 0.5)
        .fill(theme.elevated())
        .border(1.0, if active { active_col } else { theme.border() })
        .hover_fill(set_alpha(theme.text(), 0.08))
        .cursor(Cursor::Pointer)
}

pub(super) fn wide_measured(side: usize) -> impl Fn(&mut AppState, [f32; 4], &mut rune::Tx) + 'static {
    move |s: &mut AppState, r: [f32; 4], tx: &mut rune::Tx| {
        if (s.control_bar_sides[side] - r[2]).abs() > 0.5 {
            s.control_bar_sides[side] = r[2];
        } else {
            tx.live_only();
        }
    }
}

/// The width of a level meter and what is over and under it.
pub(super) fn meter_column_width(theme: &Theme) -> f32 {
    if !theme.skin.gauge_face.is_empty() {
        theme.skin.gauge_width.max(68.0)
    } else {
        36.0
    }
}

/// The small buttons beside and under the knobs, larger in a small window, where a finger may press them.
pub(super) fn small_pill(s: &AppState, w: f32, h: f32) -> (f32, f32) {
    if s.is_wide() { (w, h) } else { (w + 8.0, h + 6.0) }
}

/// The global input controls: the meter, In, Gate and Transpose. One line, in the bar and in the sheet.
pub(super) fn build_input_group(s: &AppState, theme: &Theme, meter_col_w: f32, cell_gap: f32) -> El {
    let gc = &s.client.global_chain;
    let is_1973 = theme.id() == "studio-1973";
    let stack_label = |label: &str| wide_stack_label(theme, label);
    let pill_btn_base = |key: &str, w: f32, h: f32, active: bool, active_col: Color| {
        wide_pill_btn_base(theme, key, w, h, active, active_col)
    };

    let pick_in: fn(&TelemetryState) -> LevelReading = |t| t.input;
    let pickup_on = s.client.ext.feature_enabled("pickupMatch") && gc.pickup_enabled;
    let cal_open = s.input_levelling_flyout_open;
    let (cal_w, cal_h) = small_pill(s, 18.0, 16.0);
    let mut in_cal_btn = row()
        .key("ctrl/in-cal-btn")
        .role("button")
        .focusable(true)
        .h(cal_h)
        .px(if pickup_on { 5.0 } else { 0.0 })
        .min_w(cal_w)
        .gap(if pickup_on { 3.0 } else { 0.0 })
        .center()
        .radius(cal_h * 0.5)
        .fill(if cal_open {
            set_alpha(theme.accent(), 0.14)
        } else {
            theme.elevated()
        })
        .border(1.0, if cal_open { theme.accent() } else { theme.border() })
        .hover_fill(set_alpha(theme.text(), 0.08))
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.input_levelling_flyout_open;
            s.close_popovers_over_controls();

            if open && s.client.ext.feature_enabled("pickupMatch") && s.client.global_chain.pickup_enabled {
                s.input_levelling_tab = crate::app_state::InputLevellingTab::PickupMatch;
            }

            s.input_levelling_flyout_open = open;
        })
        .help(if pickup_on {
            tr("app.inputLevellingPickupMatchActive")
        } else {
            tr("audio.inputLevellingOptions")
        });

    if pickup_on {
        in_cal_btn = in_cal_btn.child(text(tr("app.pu")).font(theme.ui_font(8.0, 800.0)).color(if cal_open {
            theme.accent()
        } else {
            theme.text_secondary()
        }));
    }

    in_cal_btn = in_cal_btn.child(icon_el(
        &s.assets,
        "ui-chevron-down",
        10.0,
        if cal_open {
            theme.accent()
        } else {
            theme.text_secondary()
        },
    ));

    let in_meter = col()
        .w(meter_col_w)
        .mt(2.0)
        .items_center()
        .gap(4.0)
        .child(meter_readout("ctrl/in-readout", theme, s, pick_in, meter_col_w))
        .child(level_meter("ctrl/in-meter", theme, s, pick_in, 54.0))
        .child(record_anchor(in_cal_btn, "anchor/in-levelling"));

    let im = &s.client.ext.input_mode;
    let mode_label = im.shown().map_or(tr("audio.monoIn1"), |o| o.name.as_str());
    let mode_ink = if !im.fallback.is_empty() || im.shares_plugins() {
        theme.warning()
    } else if is_1973 {
        theme.text_secondary()
    } else {
        theme.text_tertiary()
    };

    let in_knob = col()
        .min_w(67.0)
        .items_center()
        .gap(8.0)
        .child(row().h(22.0).center().child(stack_label(tr("common.in"))))
        .child(
            col()
                .items_center()
                .gap(2.0)
                .child(with_midi_learn(
                    control_bar_knob_editable(
                        s,
                        "ctrl/in-gain",
                        theme,
                        ((gc.input_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                        0.5,
                        tr("common.inputLevel2"),
                        &fmt_signed_db(gc.input_gain_db),
                        format!("{:.1}", gc.input_gain_db),
                        Some(46.0),
                        false,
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
                    tr("common.inputLevel").to_string(),
                ))
                .child(record_anchor(
                    row()
                        .key("ctrl/in-mode")
                        .role("button")
                        .focusable(true)
                        .h(small_pill(s, 0.0, 14.0).1)
                        .px(4.0)
                        .gap(2.0)
                        .center_y()
                        .radius(7.0)
                        .fill(if s.input_mode_flyout_open {
                            set_alpha(theme.text(), 0.08)
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(set_alpha(theme.text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            let open = !s.input_mode_flyout_open;
                            s.close_popovers_over_controls();

                            if open {
                                s.hide_other_input_hint();
                            }

                            s.input_mode_flyout_open = open;
                        })
                        .help(tr("common.inputMode"))
                        .child(
                            text(mode_label)
                                .min_w(49.0)
                                .align(Align::Center)
                                .font(theme.ui_font(10.0, 500.0))
                                .color(mode_ink),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 8.0, mode_ink)),
                    "anchor/input-mode",
                )),
        );

    let (more_w, more_h) = small_pill(s, 16.0, 14.0);
    let gate_more_btn = record_anchor(
        pill_btn_base(
            "ctrl/gate-more",
            more_w,
            more_h,
            s.gate_settings_flyout_open,
            theme.accent(),
        )
        .help(tr("audio.noiseGateSettings"))
        .on_press(|s: &mut AppState| {
            let open = !s.gate_settings_flyout_open;
            s.close_popovers_over_controls();
            s.gate_settings_flyout_open = open;
        })
        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_secondary())),
        "anchor/gate-cfg",
    );

    let gate_cell = col()
        .min_w(57.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.gate")))
                .child(
                    mini_toggle_switch("ctrl/gate-on", theme, gc.gate_enabled, |s| {
                        s.client.global_chain.gate_enabled = !s.client.global_chain.gate_enabled;
                        let on = s.client.global_chain.gate_enabled;
                        s.proto.set_global_chain_param("gate.enabled", json!(on));
                    })
                    .help(tr("common.noiseGate")),
                ),
        )
        .child(control_bar_knob_editable(
            s,
            "ctrl/gate-thresh",
            theme,
            ((gc.gate_threshold_db + 80.0) / 80.0).clamp(0.0, 1.0) as f32,
            0.25,
            tr("audio.gateThreshold"),
            &format!("{:.0} dB", gc.gate_threshold_db),
            format!("{:.0}", gc.gate_threshold_db),
            Some(37.0),
            !gc.gate_enabled,
            Some(gate_more_btn),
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
        ));

    let transpose_cell = col()
        .min_w(59.0)
        .items_center()
        .gap(8.0)
        .child(row().h(22.0).center().child(stack_label(tr("common.transpose"))))
        .child(control_bar_knob_editable(
            s,
            "ctrl/transpose",
            theme,
            ((gc.transpose_semitones + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
            0.5,
            tr("common.transpose2"),
            &format!("{:+.0} st", gc.transpose_semitones),
            format!("{:.0}", gc.transpose_semitones),
            None,
            false,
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
        ));

    row()
        .items_start()
        .gap(cell_gap)
        .child(in_meter)
        .child(in_knob)
        .child(gate_cell)
        .child(transpose_cell)
}

/// Wide collapsible Control Bar (matching WebView `control-bar.html` and Nano Q `WideFrame.cpp`:
/// input meter + IN / GATE / TRANSPOSE | preset toolbar + selector | EQ / DOUBLER / OUT + output meter & mute).
pub fn build_wide_control_bar(s: &AppState, theme: &Theme) -> El {
    let fold_btn = row()
        .key("ctrl/fold")
        .h(13.0)
        .px(6.0)
        .gap(4.0)
        .center_y()
        .opacity(0.38)
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| s.toggle_controls_collapsed())
        .help(if s.client.ext.ui_settings.control_bar_collapsed {
            tr("app.showControls")
        } else {
            tr("common.collapseControls")
        })
        .child(icon_el(
            &s.assets,
            if s.client.ext.ui_settings.control_bar_collapsed {
                "ui-chevron-down"
            } else {
                "ui-caret-up"
            },
            11.0,
            theme.text_muted(),
        ));

    if s.client.ext.ui_settings.control_bar_collapsed {
        let mut collapsed = row().w_full().min_h(20.0).px(4.0).gap(8.0).center_y().child(
            fold_btn.child(
                text(tr_upper("app.controls"))
                    .font(theme.ui_font(10.0, 600.0).tracking(0.8))
                    .color(theme.text_muted()),
            ),
        );
        let has_preview = !s.client.ext.previewing_community_title.is_empty();

        if has_preview {
            collapsed = collapsed.child(
                build_community_preview_banner(s, theme, "collapsed")
                    .grow(1.0)
                    .min_w(0.0),
            );
        }

        let bar_h = if has_preview { 30.0 } else { 20.0 };
        return dressed(
            theme,
            &s.assets,
            theme.tertiary(),
            &theme.skin.backdrops.control_bar,
            0.0,
            collapsed,
        )
        .w_full()
        .h(bar_h);
    }

    let meter_col_w = meter_column_width(theme);

    // WebView `.control-bar-body-inner` & `.control-bar-group` clamps; tighten further if forced Full on a narrow window (A7-44).
    let squeezed = s.viewport[0] < 960.0;
    let outer_pad = if squeezed {
        8.0
    } else {
        (s.viewport[0] * 0.03).round().clamp(18.0, 44.0)
    };
    let col_gap = if squeezed {
        10.0
    } else {
        (s.viewport[0] * 0.03).round().clamp(24.0, 56.0)
    };
    let cell_gap = if squeezed {
        6.0
    } else {
        (s.viewport[0] * 0.016).round().clamp(12.0, 24.0)
    };
    let left_group = build_input_group(s, theme, meter_col_w, cell_gap).on_layout_tx(wide_measured(0));
    let centre = wide_bar_sections::build_wide_centre(s, theme, meter_col_w, outer_pad, col_gap, cell_gap);
    let right_group =
        wide_bar_sections::build_output_group(s, theme, meter_col_w, cell_gap).on_layout_tx(wide_measured(1));
    let mut main_row = row()
        .w_full()
        .grow(1.0)
        .px(outer_pad)
        .pt(10.0)
        .pb(10.0)
        .items_start()
        .justify_between()
        .gap(col_gap)
        .child(left_group)
        .child(centre)
        .child(right_group);

    if squeezed {
        main_row = main_row.scroll_x();
    }

    let bar_body = col()
        .w_full()
        .h(134.0)
        .child(row().w_full().h(13.0).child(fold_btn))
        .child(main_row);

    dressed(
        theme,
        &s.assets,
        theme.tertiary(),
        &theme.skin.backdrops.control_bar,
        0.0,
        bar_body,
    )
    .w_full()
    .h(134.0)
}

use super::wide_bar::{small_pill, wide_pill_btn_base, wide_stack_label};
use super::*;

/// The kind of preset shows beside its name in a display this wide or wider.
const WIDE_BADGE_ROOM: f32 = 300.0;

pub(super) fn build_wide_centre(
    s: &AppState,
    theme: &Theme,
    meter_col_w: f32,
    outer_pad: f32,
    col_gap: f32,
    cell_gap: f32,
) -> El {
    let left_w = if s.control_bar_sides[0] > 1.0 {
        s.control_bar_sides[0]
    } else {
        meter_col_w + 67.0 + 57.0 + 59.0 + 3.0 * cell_gap
    };
    let right_w = if s.control_bar_sides[1] > 1.0 {
        s.control_bar_sides[1]
    } else {
        48.0 + 68.0 + 46.0 + 16.0 + meter_col_w + 2.0 * cell_gap
    };
    let room = (s.viewport[0] - 2.0 * (outer_pad + col_gap) - left_w - right_w).clamp(320.0, 800.0);
    // Less the padding, and the arrows with their gaps.
    let pill_w = room - 16.0 - 2.0 * 42.0;
    // New, Save and "..." in the middle, over the name between its arrows.
    let keys = row()
        .center_y()
        .gap(6.0)
        .child(new_key(s, theme, "tb/new", true, 30.0))
        .child(save_key(s, theme, "tb/save", true, 30.0))
        .child(more_key(s, theme, "tb/more", 30.0));
    let selector = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(step_key(s, theme, "sel/prev", -1, 34.0))
        .child(
            build_preset_pill(s, theme, 36.0, pill_w >= WIDE_BADGE_ROOM)
                .w(0.0)
                .grow(1.0)
                .min_w(0.0),
        )
        .child(step_key(s, theme, "sel/next", 1, 34.0));

    let mut centre = col()
        .grow(1.0)
        .min_w(320.0)
        .max_w(800.0)
        // As tall as the knobs beside it.
        .min_h(98.0)
        .px(8.0)
        .items_center()
        .justify_center()
        .gap(6.0)
        .child(keys)
        .child(selector);

    if !s.client.ext.previewing_community_title.is_empty() {
        centre = centre.child(build_community_preview_banner(s, theme, "wide"));
    } else if s.client.ext.preset_archive_session.active {
        let pas = &s.client.ext.preset_archive_session;
        centre = centre.child(
            row()
                .w_full()
                .px(8.0)
                .py(3.0)
                .gap(8.0)
                .center_y()
                .radius(theme.corner(5.0))
                .fill(set_alpha(theme.warning(), 0.15))
                .border(1.0, set_alpha(theme.warning(), 0.45))
                .child(
                    text(tr_args(
                        "app.archiveSessionPresets",
                        &[("archiveName", &pas.archive_name), ("presetCount", &pas.preset_count)],
                    ))
                    .font(theme.ui_font(10.0, 600.0))
                    .color(theme.warning())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
                )
                .child(skinned_button(
                    "ctrl/end-arch",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.exitArchive")),
                    None,
                    20.0,
                    9.0,
                    false,
                    |s| {
                        s.proto.end_preset_archive_session();
                    },
                )),
        );
    }

    centre
}

/// The global output controls: EQ, Doubler, Out and the meter. One line, in the bar and in the sheet.
pub(super) fn build_output_group(s: &AppState, theme: &Theme, meter_col_w: f32, cell_gap: f32) -> El {
    let gc = &s.client.global_chain;
    let stack_label = |label: &str| wide_stack_label(theme, label);
    let pill_btn_base = |key: &str, w: f32, h: f32, active: bool, active_col: Color| {
        wide_pill_btn_base(theme, key, w, h, active, active_col)
    };
    let eq_lit = gc.eq_enabled || s.global_eq_open;
    let eq_skin_key = if eq_lit && theme.skin.keys.on.drawn {
        Some((&theme.skin.keys.on, &theme.skin.backdrops.key_on))
    } else if super::tool_key_has_box(theme) {
        Some((&theme.skin.keys.tool, &theme.skin.backdrops.key_tool))
    } else {
        None
    };
    let eq_radius = if let Some((ks, _)) = eq_skin_key {
        ks.box_.radius.min(6.0)
    } else if theme.skin.keys.plain.drawn {
        theme.skin.keys.plain.box_.radius.min(6.0)
    } else {
        6.0
    };
    let mut eq_btn = el()
        .key("ctrl/eq-edit")
        .role("button")
        .focusable(true)
        .size(48.0, 48.0)
        .center();

    let eq_icon_col = if let Some((ks, bd)) = eq_skin_key {
        eq_btn = apply_control_box(eq_btn, &ks.box_, Some(eq_radius));

        if ks.wall > 0.0 && visible(ks.wall_bottom) {
            eq_btn = eq_btn.child(
                el().pin(Some(0.0), None, Some(0.0), Some(0.0))
                    .h(ks.wall.min(4.0))
                    .radius(eq_radius)
                    .gradient(argb(ks.wall_top), argb(ks.wall_bottom)),
            );

            if ks.wall_edge > 0.0 && visible(ks.wall_edge_colour) {
                eq_btn = eq_btn.child(
                    el().pin(Some(0.0), None, Some(0.0), Some(ks.wall.min(4.0)))
                        .h(ks.wall_edge.min(1.5))
                        .fill(argb(ks.wall_edge_colour)),
                );
            }
        }

        for layer in backdrop_layers(bd, eq_radius, |rel| s.assets.image(rel)) {
            eq_btn = eq_btn.child(layer);
        }

        eq_btn = eq_btn.hover_brightness(1.06);

        if eq_lit {
            theme.accent()
        } else if visible(ks.ink) {
            argb(ks.ink)
        } else {
            theme.text_muted()
        }
    } else {
        eq_btn = eq_btn
            .radius(eq_radius)
            .fill(set_alpha(theme.text(), if eq_lit { 0.12 } else { 0.05 }))
            .border(
                1.0,
                if s.global_eq_open {
                    theme.accent()
                } else {
                    theme.border()
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.12));

        if eq_lit { theme.accent() } else { theme.text_muted() }
    };

    eq_btn = eq_btn
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            let open = !s.global_eq_open;
            s.close_popovers_over_controls();
            s.global_eq_open = open;

            if open {
                s.proto.watch_spectrum("post", "global_eq");
                s.last_spectrum_watch_key = "post::global_eq".to_string();
            }
        })
        .help(tr("common.eq"))
        .child(icon_el(&s.assets, "ui-eq-bars", 18.0, eq_icon_col));

    if gc.eq_enabled {
        eq_btn = eq_btn.shadow(0.0, 8.0, set_alpha(theme.accent(), 0.65));
    }

    let eq_cell = col()
        .w(48.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.eq")))
                .child(
                    mini_toggle_switch("ctrl/eq-on", theme, gc.eq_enabled, |s| {
                        s.client.global_chain.eq_enabled = !s.client.global_chain.eq_enabled;
                        let on = s.client.global_chain.eq_enabled;
                        s.proto.set_global_chain_param("eq.enabled", json!(on));
                    })
                    .help(tr("common.globalEq")),
                ),
        )
        .child(eq_btn);

    let doubler_cell = col()
        .min_w(68.0)
        .items_center()
        .gap(8.0)
        .child(
            row()
                .h(22.0)
                .center()
                .gap(6.0)
                .child(stack_label(tr("common.doubler")))
                .child(
                    mini_toggle_switch("ctrl/doubler-on", theme, gc.doubler_enabled, |s| {
                        s.client.global_chain.doubler_enabled = !s.client.global_chain.doubler_enabled;
                        let on = s.client.global_chain.doubler_enabled;
                        s.proto.set_global_chain_param("doubler.enabled", json!(on));
                    })
                    .help(tr("common.doubler2")),
                ),
        )
        .child(control_bar_knob_editable(
            s,
            "ctrl/doubler-delay",
            theme,
            ((gc.doubler_delay_ms - 0.5) / 49.5).clamp(0.0, 1.0) as f32,
            ((6.0 - 0.5) / 49.5) as f32,
            tr("audio.doublerDelay"),
            &format!("{:.2} ms", gc.doubler_delay_ms),
            format!("{:.2}", gc.doubler_delay_ms),
            None,
            !gc.doubler_enabled,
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
        ));

    let out_knob = col()
        .min_w(46.0)
        .items_center()
        .gap(8.0)
        .child(row().h(22.0).center().child(stack_label(tr("common.out"))))
        .child(with_midi_learn(
            control_bar_knob_editable(
                s,
                "ctrl/out-gain",
                theme,
                ((gc.output_gain_db + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                0.5,
                tr("effects.outputLevel"),
                &fmt_signed_db(gc.output_gain_db),
                format!("{:.1}", gc.output_gain_db),
                Some(46.0),
                false,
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
            tr("effects.outputLevel").to_string(),
        ));

    let mute_coral = argb(0xFFF08A65);
    let (mute_w, mute_h) = small_pill(s, 18.0, 14.0);
    let (_, status_h) = small_pill(s, 18.0, 10.0);
    let out_mute_btn = pill_btn_base("ctrl/mute", mute_w, mute_h, s.client.output_muted, mute_coral)
        .help(if s.client.output_muted {
            tr("common.unmuteOutput")
        } else {
            tr("common.muteOutput")
        })
        .on_press(|s: &mut AppState| {
            let m = !s.client.output_muted;
            s.proto.set_output_muted(&mut s.client, m);
        })
        .child(icon_el(
            &s.assets,
            if s.client.output_muted {
                "ui-out-muted"
            } else {
                "ui-out-speaker"
            },
            10.0,
            if s.client.output_muted {
                mute_coral
            } else {
                theme.text_secondary()
            },
        ));

    let out_status_btn = record_anchor(
        pill_btn_base(
            "ctrl/out-status",
            mute_w,
            status_h,
            s.output_status_flyout_open,
            theme.accent(),
        )
        .help(tr("audio.outputDspStatus"))
        .on_press(|s: &mut AppState| {
            let open = !s.output_status_flyout_open;
            s.close_popovers_over_controls();
            s.output_status_flyout_open = open;

            if open && output_status_shows_loudness(&output_status_shown_items(s)) {
                s.proto.watch_loudness("output", "");
            }
        })
        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_secondary())),
        "anchor/out-status",
    );

    let out_meter = col()
        .w(meter_col_w)
        .mt(2.0)
        .items_center()
        .gap(4.0)
        .child(meter_readout("ctrl/out-readout", theme, s, |t| t.output, meter_col_w))
        .child(level_meter("ctrl/out-meter", theme, s, |t| t.output, 54.0))
        .child(col().items_center().gap(2.0).child(out_mute_btn).child(out_status_btn));

    let out_pair = row().items_start().gap(16.0).child(out_knob).child(out_meter);

    row()
        .items_start()
        .gap(cell_gap)
        .child(eq_cell)
        .child(doubler_cell)
        .child(out_pair)
}

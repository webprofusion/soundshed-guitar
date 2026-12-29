use super::compact_and_popovers::render_rate;
use super::*;
use crate::ui::dialog::close_button;
use crate::ui::scroll_bar::ScrollBar;

/// Compact Options sheet.
pub fn build_options_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let card_w = s.fit_w(360.0);
    let card = col()
        .key("options/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(16.0)
        .gap(12.0)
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
                    text(tr("common.options"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(close_button(s, theme, "options/close", |s| {
                    s.options_sheet_open = false
                })),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    skinned_button(
                        "opt/undo",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-undo"),
                        Some(tr("common.undo")),
                        None,
                        28.0,
                        11.0,
                        s.client.chain_history.undo_stack.is_empty(),
                        |s| s.undo_chain(),
                    )
                    .help(s.undo_help()),
                )
                .child(
                    skinned_button(
                        "opt/redo",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-redo"),
                        Some(tr("common.redo")),
                        None,
                        28.0,
                        11.0,
                        s.client.chain_history.redo_stack.is_empty(),
                        |s| s.redo_chain(),
                    )
                    .help(s.redo_help()),
                )
                .child(
                    skinned_button(
                        "opt/ab",
                        theme,
                        &s.assets,
                        if s.client.chain_history.active_slot_b {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(if s.client.chain_history.active_slot_b {
                            tr("app.slotB")
                        } else {
                            tr("app.slotA")
                        }),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| s.toggle_ab(),
                    )
                    .help(s.chain_slot_help(s.client.chain_history.active_slot_b)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    skinned_button(
                        "opt/tuner",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-tuner"),
                        Some(tr("common.tuner")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.options_sheet_open = false;
                            s.tuner_modal_open = true;
                            s.proto.tuner_action(
                                "start",
                                json!({ "referenceFrequency": s.client.ext.tuner.reference_hz }),
                            );
                            s.proto
                                .tuner_action("setLiveMode", json!({ "liveMode": s.client.ext.tuner.live_mode }));
                        },
                    )
                    .help(tr("app.tipTuner")),
                )
                .child(
                    skinned_button(
                        "opt/midi",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("app.midi")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.options_sheet_open = false;
                            s.midi_modal_open = true;
                            s.proto.get_automation();

                            if s.midi_modal_tab == crate::app_state::MidiModalTab::MidiLog {
                                s.client.ext.automation.midi_log_enabled = true;
                                s.proto.set_midi_log_enabled(true);
                            }
                        },
                    )
                    .help(tr("app.midiAutomation")),
                )
                // Gated as the full footer's Loop button: the feature on and the host able to loop.
                .child(if s.looper_available() {
                    skinned_button(
                        "opt/looper",
                        theme,
                        &s.assets,
                        if s.looper_strip_open {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        Some("ui-loop"),
                        Some(tr("app.looper")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.options_sheet_open = false;
                            s.toggle_looper_strip();
                        },
                    )
                    .help(tr("app.tipLooper"))
                } else {
                    el()
                }),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                // The navigation rail has it where there is one.
                .children((!s.has_nav_rail()).then(|| {
                    skinned_button(
                        "opt/setlists",
                        theme,
                        &s.assets,
                        if s.page == Page::Setlist {
                            ButtonLook::Active
                        } else {
                            ButtonLook::Edged
                        },
                        Some("ui-pads"),
                        Some(tr("app.setlists")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.options_sheet_open = false;
                            s.page = if s.page == Page::Setlist {
                                Page::Chain
                            } else {
                                Page::Setlist
                            };
                        },
                    )
                    .help(tr("app.tipSetlists"))
                }))
                .children(s.footer_tap_shown().then(|| {
                    skinned_button(
                        "opt/tap",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("app.tapTempo")),
                        None,
                        28.0,
                        11.0,
                        !s.client.ext.metronome.editable,
                        |s| {
                            if let Some(bpm) = s.client.ext.metronome.record_tap() {
                                s.proto.set_metronome_bpm(&mut s.client, bpm);
                            }
                        },
                    )
                    .help(tr("app.tipTapTempo"))
                }))
                .child(skinned_button(
                    "opt/metro",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-metronome"),
                    Some(tr("common.metronome")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.metronome_modal_open = true;
                    },
                ))
                .children(s.footer_record_shown().then(|| {
                    skinned_button(
                        "opt/rec",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-dot"),
                        Some(tr("app.recordRiff")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            if s.client.ext.auto_record.available {
                                s.press_footer_record();
                                return;
                            }

                            s.close_all_popovers();
                            s.open_new_riff();
                        },
                    )
                })),
        )
        // The demo clip: what its "…" has on the full footer.
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button(
                    "opt/repeat",
                    theme,
                    &s.assets,
                    if s.client.demo_repeat {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-repeat"),
                    Some(tr("common.repeat")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.client.demo_repeat = !s.client.demo_repeat;
                    },
                ))
                .child(render_rate("opt/rate", s, theme, 124.0))
                .child(skinned_button(
                    "opt/render",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("app.renderWav")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.proto.render_demo_audio(&s.client);
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    skinned_button(
                        "opt/theme",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-theme"),
                        Some(&tr_args("app.theme", &[("label", &theme.label())])),
                        None,
                        30.0,
                        11.5,
                        false,
                        |s| {
                            s.options_sheet_open = false;
                            s.theme_flyout_open = true;
                        },
                    )
                    .help(tr("app.themeAndZoom")),
                )
                .child(skinned_button(
                    "opt/wrap",
                    theme,
                    &s.assets,
                    if s.chain_wrap() {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-wrap"),
                    Some(tr("app.wrap")),
                    None,
                    30.0,
                    11.5,
                    false,
                    |s| s.toggle_chain_wrap(),
                )),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text(tr_upper("common.layout"))
                        .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(skinned_button(
                    "opt/d-auto",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Auto {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.auto")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.client.density = DensityMode::Auto;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!("auto"));
                    },
                ))
                .child(skinned_button(
                    "opt/d-full",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Full {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.full")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.client.density = DensityMode::Full;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!("full"));
                    },
                ))
                .child(skinned_button(
                    "opt/d-cmp",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Compact {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(tr("common.compact")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.client.density = DensityMode::Compact;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!("compact"));
                    },
                )),
        );

    let x = (s.viewport[0] - 376.0).max(8.0);
    let y = (s.viewport[1] - 310.0).max(40.0);

    let (ox, oy) = anchored_popover_pos(s, "anchor/options", card_w, 330.0, true, x, y);
    el().key("options/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.options_sheet_open = false)
        .child(card.absolute(ox, oy))
}

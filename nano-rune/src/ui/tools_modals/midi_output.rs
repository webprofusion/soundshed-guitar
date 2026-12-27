use super::*;
use crate::app_config;

/// A checkbox with its label after it.
pub(super) fn checkbox_row(
    s: &AppState,
    theme: &Theme,
    key: &'static str,
    checked: bool,
    label: &'static str,
    on_toggle: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("checkbox")
        .focusable(true)
        .gap(8.0)
        .min_h(24.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| on_toggle(s))
        .child(
            el().size(15.0, 15.0)
                .radius(3.5)
                .center()
                .fill(if checked { theme.accent() } else { theme.input() })
                .border(
                    1.5,
                    if checked {
                        theme.accent()
                    } else {
                        set_alpha(theme.modal_text(), 0.55)
                    },
                )
                .child(if checked {
                    icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                } else {
                    el()
                }),
        )
        .child(
            text(label)
                .font(theme.ui_font(11.5, 500.0))
                .color(theme.modal_text())
                .min_w(0.0)
                .shrink()
                .wrap(),
        )
}

/// "What is sent to your MIDI device", folded away until it is pressed.
pub(super) fn build_midi_output(s: &AppState, theme: &Theme) -> El {
    let open = s.midi_output_open;
    let heading = row()
        .key("midi/output")
        .role("button")
        .focusable(true)
        .w_full()
        .h(32.0)
        .gap(6.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| s.midi_output_open = !s.midi_output_open)
        .child(icon_el(
            &s.assets,
            if open { "ui-chevron-down" } else { "ui-chevron-right" },
            10.0,
            theme.modal_text_secondary(),
        ))
        .child(
            text(tr("midi.whatIsSentToYour"))
                .font(theme.ui_font(12.0, 600.0))
                .color(theme.modal_text_secondary()),
        );
    col()
        .w_full()
        .child(heading)
        .children(open.then(|| output_options(s, theme).pl(16.0)))
}

fn output_options(s: &AppState, theme: &Theme) -> El {
    let ext = &s.client.ext;
    let sysex_disp = ext.setting_bool(app_config::MIDI_CONTROLLER_DISPLAY_PRESET_NAME, true);
    let send_pc = ext.setting_bool(app_config::MIDI_SETLIST_OUT_ENABLED, false);
    let pc_ch = (ext.setting_f64(app_config::MIDI_SETLIST_OUT_CHANNEL, 1.0).round() as i64).clamp(1, 16);
    // As the engine and the web view store it: "msbLsb", "msb", "lsb" or "none".
    let bank_sel_mode = ext.setting_str(app_config::MIDI_SETLIST_OUT_BANK_SELECT, "msbLsb");
    let ch_items: Vec<DropdownItem> = (1..=16)
        .map(|c| DropdownItem::new(format!("{c}"), c == pc_ch))
        .collect();
    let bank_opts: [(&str, &str); 4] = [
        ("msbLsb", tr("midi.cc0Cc32")),
        ("msb", tr("midi.cc0Only")),
        ("lsb", tr("midi.cc32Only")),
        ("none", tr("midi.dontSend")),
    ];
    let bank_label = bank_opts
        .iter()
        .find(|(v, _)| bank_sel_mode.eq_ignore_ascii_case(v))
        .map(|(_, l)| *l)
        .unwrap_or(tr("midi.cc0Cc32"));
    let bank_items: Vec<DropdownItem> = bank_opts
        .iter()
        .map(|(v, l)| DropdownItem::new(*l, bank_sel_mode.eq_ignore_ascii_case(v)))
        .collect();

    let mut pc_fields = row()
        .pl(23.0)
        .gap(14.0)
        .center_y()
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    text(tr("midi.channel"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(if send_pc {
                            theme.modal_text_secondary()
                        } else {
                            theme.modal_text_muted()
                        }),
                )
                .child(if send_pc {
                    dropdown(
                        "midi/pc-ch",
                        s,
                        theme,
                        &format!("{pc_ch}"),
                        Some(64.0),
                        26.0,
                        ch_items,
                        |s, idx| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::MIDI_SETLIST_OUT_CHANNEL,
                                json!((idx as i64 + 1).clamp(1, 16)),
                            );
                        },
                    )
                    .help(tr("midi.channel"))
                } else {
                    row()
                        .w(64.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text(format!("{pc_ch}"))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_muted())
                                .grow(1.0),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.modal_text_muted()))
                }),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .help(tr("midi.howTheSetlistsBankNumber"))
                .child(
                    text(tr("midi.bankSelect"))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(if send_pc {
                            theme.modal_text_secondary()
                        } else {
                            theme.modal_text_muted()
                        }),
                )
                .child(if send_pc {
                    dropdown(
                        "midi/pc-bs",
                        s,
                        theme,
                        bank_label,
                        Some(126.0),
                        26.0,
                        bank_items,
                        move |s, idx| {
                            if let Some((val, _)) = bank_opts.get(idx) {
                                s.proto.set_app_setting(
                                    &mut s.client,
                                    app_config::MIDI_SETLIST_OUT_BANK_SELECT,
                                    json!(*val),
                                );
                            }
                        },
                    )
                } else {
                    row()
                        .w(126.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text(bank_label)
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_muted())
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.modal_text_muted()))
                }),
        );

    if !send_pc {
        pc_fields = pc_fields.opacity(0.68);
    }

    col()
        .w_full()
        .gap(8.0)
        .child(
            checkbox_row(
                s,
                theme,
                "midi/sysex",
                sysex_disp,
                tr("midi.showThePresetNameOn"),
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::MIDI_CONTROLLER_DISPLAY_PRESET_NAME,
                        json!(!sysex_disp),
                    );
                },
            )
            .w_full()
            .help(tr("midi.sentAsSysexWheneverThe")),
        )
        .child(
            checkbox_row(
                s,
                theme,
                "midi/pc",
                send_pc,
                tr("midi.sendAProgramChangeTo"),
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::MIDI_SETLIST_OUT_ENABLED, json!(!send_pc));
                },
            )
            .w_full()
            .help(tr("midi.aSetlistSendsItsBank")),
        )
        .child(pc_fields.flex_wrap())
}

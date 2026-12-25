use super::*;
use crate::ui::scroll_bar::ScrollBar;

pub fn build_midi_modal_overlay(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::MidiModalTab;
    let auto = &s.client.ext.automation;
    let tab_btn = |tab: MidiModalTab, label: &'static str| {
        let active = s.midi_modal_tab == tab;
        col()
            .key(format!("midi/tab/{}", tab.as_usize()))
            .role("tab")
            .focusable(true)
            .px(12.0)
            .pt(4.0)
            .pb(8.0)
            .gap(6.0)
            .items_center()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.midi_modal_tab = tab;
                s.midi_add_target_open = false;
            })
            .child(
                text(label)
                    .font(theme.ui_font(12.0, if active { 700.0 } else { 500.0 }))
                    .color(if active {
                        theme.accent()
                    } else {
                        theme.modal_text_secondary()
                    }),
            )
            .child(
                el().w_full()
                    .h(2.0)
                    .radius(1.0)
                    .fill(if active { theme.accent() } else { Color::TRANSPARENT }),
            )
    };

    let body = match s.midi_modal_tab {
        MidiModalTab::Mappings => midi_mappings::build_midi_mappings_tab(s, theme, auto),
        MidiModalTab::Keyboard => midi_keys::build_keyboard_tab(s, theme, auto),
        MidiModalTab::MidiLog => {
            let log_en = auto.midi_log_enabled;
            let mut rows = col().w_full().gap(3.0);

            for (idx, e) in auto.midi_log.iter().rev().enumerate() {
                rows = rows.child(
                    row()
                        .key(format!("mlog/{idx}"))
                        .w_full()
                        .px(8.0)
                        .py(4.0)
                        .gap(10.0)
                        .radius(4.0)
                        .fill(theme.input())
                        .child(if !e.timestamp.is_empty() {
                            text(e.timestamp.as_str())
                                .font(theme.ui_font(9.5, 500.0))
                                .color(theme.modal_text_muted())
                        } else {
                            el()
                        })
                        .child(
                            text(e.midi_type.as_str())
                                .font(theme.ui_font(11.0, 700.0))
                                .color(theme.accent()),
                        )
                        .child(
                            text(if e.channel < 0 {
                                tr("app.chAny").to_string()
                            } else {
                                tr_args("midi.ch", &[("channel", &(e.channel + 1))])
                            })
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.modal_text()),
                        )
                        .child(
                            text(tr_args("app.data1Data2", &[("data1", &e.data1), ("data2", &e.data2)]))
                                .font(theme.ui_font(11.0, 500.0))
                                .color(theme.modal_text_secondary()),
                        ),
                );
            }

            if auto.midi_log.is_empty() {
                rows = rows.child(
                    el().w_full().py(28.0).center().child(
                        text(if log_en {
                            tr("midi.noMidiEventsReceivedYet")
                        } else {
                            tr("midi.midiLoggingIsDisabledEnable")
                        })
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.modal_text_muted()),
                    ),
                );
            }

            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .child(
                    row()
                        .center_y()
                        .gap(10.0)
                        .child(midi_output::checkbox_row(
                            s,
                            theme,
                            "midi/log-en",
                            log_en,
                            tr("midi.enableMidiLogging"),
                            |s| {
                                let en = !s.client.ext.automation.midi_log_enabled;
                                s.client.ext.automation.midi_log_enabled = en;
                                s.proto.set_midi_log_enabled(en);
                            },
                        ))
                        .child(skinned_button(
                            "midi/log-clr",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(tr("common.clear")),
                            None,
                            24.0,
                            11.0,
                            false,
                            |s| {
                                s.client.ext.automation.midi_log.clear();
                            },
                        )),
                )
                .child(
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .padding(8.0)
                        .radius(8.0)
                        .fill(argb(0x4D000000))
                        .border(1.0, theme.modal_border())
                        .key("midi/log-scroll")
                        .scroll_with_bar(theme)
                        .child(rows),
                )
        }
    };

    let modal_w = (s.viewport[0] - 80.0).clamp(620.0, 860.0);
    let modal_h = (s.viewport[1] - 60.0).clamp(440.0, (s.viewport[1] * 0.85).max(440.0));
    let card = col()
        .key("midi/card")
        .w(s.fit_w(modal_w))
        .h(s.fit_h(modal_h))
        .radius(16.0)
        .clip_rounded(16.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .px(20.0)
                .py(14.0)
                .center_y()
                .gap(8.0)
                .fill(theme.modal_bg_raised())
                .child(
                    text(tr("common.midiAutomation"))
                        .font(theme.ui_font(16.0, 600.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(
                    el().key("midi/close")
                        .role("button")
                        .focusable(true)
                        .size(28.0, 28.0)
                        .center()
                        .radius(6.0)
                        .hover_fill(set_alpha(theme.modal_text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut AppState| {
                            s.close_all_popovers();
                        })
                        .child(
                            text("×")
                                .font(theme.ui_font(22.0, 400.0))
                                .color(theme.modal_text_muted()),
                        ),
                ),
        )
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(18.0)
                .py(14.0)
                .gap(10.0)
                .child(
                    col()
                        .w_full()
                        .gap(0.0)
                        .child(
                            row()
                                .w_full()
                                .gap(8.0)
                                .child(tab_btn(MidiModalTab::Mappings, tr("midi.mappings")))
                                .child(tab_btn(MidiModalTab::Keyboard, tr("midi.keyboard")))
                                .child(tab_btn(MidiModalTab::MidiLog, tr("midi.midiLog"))),
                        )
                        .child(el().w_full().h(1.0).fill(theme.modal_border())),
                )
                .child(body),
        );

    el().key("midi/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.close_all_popovers())
        .child(card)
}

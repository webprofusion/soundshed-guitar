use super::*;

pub(super) fn next_automation_slot_id(slots: &[crate::model_ext::AutomationSlot], prefix: &str) -> String {
    let mut n = 1usize;

    loop {
        let cand = format!("{prefix}.{n}");

        if !slots.iter().any(|s| s.slot_id == cand) {
            return cand;
        }

        n += 1;
    }
}

/// Adds a slot for a target the picker offers.
pub(super) fn add_slot_for_target(s: &mut AppState, address: &str, node_selector: &str, preset_id: &str, label: &str) {
    let prefix = if preset_id.is_empty() { "custom" } else { "preset" };
    let slot_id = next_automation_slot_id(&s.client.ext.automation.slots, prefix);
    let mut payload = json!({
        "slotId": slot_id,
        "label": label,
        "address": address,
    });

    if !node_selector.is_empty() {
        payload["nodeSelector"] = json!(node_selector);
    }

    if !preset_id.is_empty() {
        payload["presetId"] = json!(preset_id);
    }

    s.proto.send("setAutomationSlot", payload);
}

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
            .on_press(move |s: &mut AppState| s.midi_modal_tab = tab)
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
        MidiModalTab::Keyboard => {
            let mut list = col().w_full().gap(4.0).child(
                text(tr("midi.mapComputerKeyboardKeysTo"))
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.modal_text_muted())
                    .w_full()
                    .wrap()
                    .pb(6.0),
            );
            let mut key_slot_count = 0usize;

            for slot in auto.slots.iter().filter(|sl| sl.preset_id.is_empty()) {
                key_slot_count += 1;
                let sid = slot.slot_id.clone();
                let sid_clr = slot.slot_id.clone();
                let learning = auto.key_learn_slot_id == slot.slot_id;
                let has_key = !slot.key_desc.is_empty();
                let mut krow = row()
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, if learning { theme.accent() } else { theme.modal_border() })
                    .child(
                        text(slot.label.as_str())
                            .font(theme.ui_font(11.5, 600.0))
                            .color(theme.modal_text())
                            .grow(1.0),
                    )
                    .child(
                        text(if has_key { slot.key_desc.as_str() } else { "—" })
                            .font(theme.ui_font(11.0, 600.0))
                            .color(if has_key {
                                theme.accent()
                            } else {
                                theme.modal_text_muted()
                            }),
                    )
                    .child(skinned_button(
                        &format!("midi/klearn/{}", slot.slot_id),
                        theme,
                        &s.assets,
                        if learning {
                            ButtonLook::Primary
                        } else {
                            ButtonLook::Edged
                        },
                        None,
                        Some(if learning {
                            tr("midi.pressAKey")
                        } else {
                            tr("common.learn")
                        }),
                        None,
                        24.0,
                        10.5,
                        false,
                        move |s| {
                            if s.client.ext.automation.key_learn_slot_id == sid {
                                s.client.ext.automation.key_learn_slot_id.clear();
                                s.proto.arm_key_learn("");
                            } else {
                                s.client.ext.automation.key_learn_slot_id = sid.clone();
                                s.proto.arm_key_learn(&sid);
                            }
                        },
                    ));

                if has_key {
                    krow = krow.child(skinned_button(
                        &format!("midi/kclr/{}", slot.slot_id),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(24.0),
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.proto
                                .send("setAutomationSlot", json!({ "slotId": sid_clr, "keyMap": null }));
                        },
                    ));
                }

                list = list.child(krow);
            }

            if key_slot_count == 0 {
                list = list.child(
                    el().w_full().py(28.0).center().child(
                        text(tr("app.createAutomationSlotsInMappings"))
                            .font(theme.ui_font(12.0, 500.0))
                            .color(theme.modal_text_muted()),
                    ),
                );
            }

            col()
                .key("midi/key-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list)
        }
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
                        .child(midi_mappings_footer::checkbox_row(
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
                        .scroll(ScrollSpec::default())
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

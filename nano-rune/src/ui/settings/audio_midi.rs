use super::*;

pub(super) fn build_audio_midi_tab(s: &AppState, theme: &Theme) -> El {
    let show_ch = s.client.ext.setting_bool(
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL,
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL_DEFAULT,
    );
    let ad = &s.client.ext.audio_device;
    let standalone_audio = s.client.ext.environment.audio_device_settings;

    let mut page = col().w_full().gap(12.0);

    if standalone_audio {
        let mut dev_card = col().w_full().gap(10.0);

        // One alert at a time, the most important first (WebView settings/audioDevice.ts audioDeviceAlert).
        if (ad.known || !s.client.ext.audio_device_error.is_empty())
            && let Some((msg, action)) = crate::model_ext::audio_device_alert(ad, &s.client.ext.audio_device_error)
        {
            let is_error = action.is_some();
            let tint = if is_error { theme.error() } else { theme.warning() };
            let mut alert = row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(set_alpha(tint, 0.14))
                .border(1.0, set_alpha(tint, 0.5))
                .child(
                    text(msg)
                        .font(theme.ui_font(11.0, 600.0))
                        .color(tint)
                        .grow(1.0)
                        .min_w(0.0),
                );

            if let Some((label, request)) = action {
                alert = alert.child(skinned_button(
                    "set/ad-alert",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(label),
                    None,
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto.audio_device_action(request, json!({}));
                    },
                ));
            }

            dev_card = dev_card.child(alert);
        }

        if !ad.known {
            dev_card = dev_card.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(10.0)
                    .child(
                        text(tr("settings.audioDeviceStateNotLoaded"))
                            .font(theme.ui_font(11.5, 500.0))
                            .color(theme.text_secondary()),
                    )
                    .child(skinned_button(
                        "set/ad-load",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("settings.loadDevices")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            s.proto.audio_device_action("getState", json!({ "rescan": true }));
                            s.proto.audio_device_action("watchLevels", json!({ "enabled": true }));
                        },
                    )),
            );
        } else {
            // Audio Driver Type dropdown
            if ad.device_types.len() > 1 {
                let dts = ad.device_types.clone();
                let cur_dt = if ad.device_type.is_empty() {
                    dts.first().cloned().unwrap_or_default()
                } else {
                    ad.device_type.clone()
                };
                let dt_items: Vec<DropdownItem> = dts
                    .iter()
                    .map(|dt| DropdownItem::new(dt.clone(), *dt == cur_dt))
                    .collect();
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.audioDriver"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.text_muted())
                                .w(130.0),
                        )
                        .child(dropdown(
                            "set/ad-drv-dd",
                            s,
                            theme,
                            &cur_dt,
                            Some(240.0),
                            28.0,
                            dt_items,
                            move |s, i| {
                                if let Some(dt_c) = dts.get(i) {
                                    s.audio_dropdown_open = None;
                                    s.proto
                                        .audio_device_action("setDeviceType", json!({ "deviceType": dt_c }));
                                }
                            },
                        )),
                );
            }

            // Output / Linked Device shared overlay dropdown + Test Tone
            let cur_out = ad.output_device.clone();
            let cur_out_lbl = if cur_out.is_empty() {
                tr("settings.noneChooseDevice").to_string()
            } else {
                cur_out.clone()
            };
            let dev_kind = if ad.separate_io { "output" } else { "linked" };
            let out_label = if ad.separate_io {
                tr_upper("common.outputDevice")
            } else {
                tr_upper("common.audioDevice")
            };
            let out_devs = ad.output_devices.clone();
            let out_items: Vec<DropdownItem> = out_devs
                .iter()
                .map(|d| DropdownItem::new(d.clone(), *d == cur_out))
                .collect();
            dev_card = dev_card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(out_label)
                            .font(theme.ui_font(10.0, 700.0))
                            .color(theme.text_muted())
                            .w(130.0),
                    )
                    .child(if out_items.is_empty() {
                        text(tr("settings.noOutputDevices"))
                            .font(theme.ui_font(11.0, 400.0))
                            .color(theme.text_muted())
                    } else {
                        dropdown(
                            "set/ad-out-dd",
                            s,
                            theme,
                            &cur_out_lbl,
                            Some(320.0),
                            28.0,
                            out_items,
                            move |s, i| {
                                if let Some(dn) = out_devs.get(i) {
                                    s.proto
                                        .audio_device_action("setDevice", json!({ "kind": dev_kind, "name": dn }));
                                }
                            },
                        )
                    })
                    .child(skinned_button(
                        "set/ad-test",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("settings.testTone")),
                        None,
                        28.0,
                        10.5,
                        !ad.device_open || ad.output_device.is_empty(),
                        |s| s.proto.audio_device_action("playTestTone", json!({})),
                    )),
            );

            // Input Device shared overlay dropdown (when separateIO)
            if ad.separate_io {
                let cur_in = ad.input_device.clone();
                let cur_in_lbl = if cur_in.is_empty() {
                    tr("settings.noInput").to_string()
                } else {
                    cur_in.clone()
                };
                let in_devs = ad.input_devices.clone();
                let mut in_items = vec![DropdownItem::new(tr("settings.noInput"), cur_in.is_empty())];

                for d in &in_devs {
                    in_items.push(DropdownItem::new(d.clone(), *d == cur_in));
                }

                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.inputDevice"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.text_muted())
                                .w(130.0),
                        )
                        .child(dropdown(
                            "set/ad-in-dd",
                            s,
                            theme,
                            &cur_in_lbl,
                            Some(320.0),
                            28.0,
                            in_items,
                            move |s, i| {
                                let name = if i == 0 {
                                    String::new()
                                } else {
                                    in_devs.get(i - 1).cloned().unwrap_or_default()
                                };
                                s.proto
                                    .audio_device_action("setDevice", json!({ "kind": "input", "name": name }));
                            },
                        )),
                );
            }

            // Input Channels shared overlay dropdown + Live Input Level Meter
            if !ad.input_channels.is_empty() {
                let active_idx = ad.input_channels.iter().position(|c| c.active);
                let cur_ch = active_idx
                    .map(|i| ad.input_channels[i].name.as_str())
                    .unwrap_or(tr("common.none"));
                let inch_items: Vec<DropdownItem> = ad
                    .input_channels
                    .iter()
                    .map(|c| DropdownItem::new(c.name.clone(), c.active).disabled(ad.input_channels.len() <= 1))
                    .collect();
                let lv_norm = ((ad.input_level_db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
                let lv_col = if ad.input_level_db > -0.5 {
                    theme.error()
                } else if ad.input_level_db > -6.0 {
                    theme.warning()
                } else {
                    theme.success()
                };
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.inputChannels"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.text_muted())
                                .w(130.0),
                        )
                        .child(dropdown(
                            "set/ad-inch-dd",
                            s,
                            theme,
                            cur_ch,
                            Some(220.0),
                            26.0,
                            inch_items,
                            move |s, ci| {
                                s.proto
                                    .audio_device_action("setInputChannels", json!({ "group": ci as i32 }));
                            },
                        ))
                        .child(
                            el().w(140.0)
                                .h(8.0)
                                .radius(4.0)
                                .fill(theme.input())
                                .child(el().w(140.0 * lv_norm).h(8.0).radius(4.0).fill(lv_col)),
                        )
                        .child(
                            text(if ad.input_level_db <= -59.5 {
                                "-∞ dB".to_string()
                            } else {
                                format!("{:.1} dB", ad.input_level_db)
                            })
                            .font(theme.ui_font(10.0, 600.0))
                            .color(theme.text_muted()),
                        ),
                );
            }

            // Output Channels shared overlay dropdown
            if !ad.output_channels.is_empty() {
                let active_out_idx = ad.output_channels.iter().position(|c| c.active);
                let cur_out_ch = active_out_idx
                    .map(|i| ad.output_channels[i].name.as_str())
                    .unwrap_or(tr("common.none"));
                let outch_items: Vec<DropdownItem> = ad
                    .output_channels
                    .iter()
                    .map(|c| DropdownItem::new(c.name.clone(), c.active).disabled(ad.output_channels.len() <= 1))
                    .collect();
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.outputChannels"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.text_muted())
                                .w(130.0),
                        )
                        .child(dropdown(
                            "set/ad-outch-dd",
                            s,
                            theme,
                            cur_out_ch,
                            Some(220.0),
                            26.0,
                            outch_items,
                            move |s, ci| {
                                s.proto
                                    .audio_device_action("setOutputChannels", json!({ "group": ci as i32 }));
                            },
                        )),
                );
            }

            // Sample Rate & Buffer Size dropdowns (matching WebView `<select>`)
            if !ad.sample_rates.is_empty() {
                let srs = ad.sample_rates.clone();
                let sr_lbl = format!("{:.1} kHz", ad.sample_rate / 1000.0);
                let sr_items: Vec<DropdownItem> = srs
                    .iter()
                    .map(|&sr| {
                        DropdownItem::new(format!("{:.1} kHz", sr / 1000.0), (ad.sample_rate - sr).abs() < 1.0)
                            .disabled(srs.len() <= 1)
                    })
                    .collect();
                let mut sr_col = col().w_full().gap(3.0).child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.sampleRate"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.text_muted())
                                .w(130.0),
                        )
                        .child(dropdown(
                            "set/ad-sr-dd",
                            s,
                            theme,
                            &sr_lbl,
                            Some(180.0),
                            28.0,
                            sr_items,
                            move |s, i| {
                                if let Some(&sr) = srs.get(i) {
                                    s.proto
                                        .audio_device_action("setSampleRate", json!({ "sampleRate": sr }));
                                }
                            },
                        )),
                );

                if !ad.sample_rate_hint.is_empty() {
                    sr_col = sr_col.child(
                        text(ad.sample_rate_hint.as_str())
                            .font(theme.ui_font(9.5, 400.0))
                            .color(theme.text_muted())
                            .pl(138.0),
                    );
                }

                dev_card = dev_card.child(sr_col);
            }

            if !ad.buffer_sizes.is_empty() {
                let sr_cur = ad.sample_rate.max(48000.0);
                let bss = ad.buffer_sizes.clone();
                let cur_ms = (ad.buffer_size as f64 / sr_cur) * 1000.0;
                let bs_lbl = tr_args(
                    "common.samplesMs",
                    &[
                        ("latencySamples", &ad.buffer_size),
                        ("latencyMs", &format!("{:.1}", cur_ms)),
                    ],
                );
                let bs_items: Vec<DropdownItem> = bss
                    .iter()
                    .map(|&bs| {
                        let ms = (bs as f64 / sr_cur) * 1000.0;
                        DropdownItem::new(
                            tr_args(
                                "common.samplesMs",
                                &[("latencySamples", &bs), ("latencyMs", &format!("{:.1}", ms))],
                            ),
                            ad.buffer_size == bs,
                        )
                        .disabled(bss.len() <= 1)
                    })
                    .collect();
                let mut bs_col = col().w_full().gap(3.0).child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.bufferSize"))
                                .font(theme.ui_font(10.0, 700.0))
                                .color(theme.text_muted())
                                .w(130.0),
                        )
                        .child(dropdown(
                            "set/ad-bs-dd",
                            s,
                            theme,
                            &bs_lbl,
                            Some(220.0),
                            28.0,
                            bs_items,
                            move |s, i| {
                                if let Some(&bs) = bss.get(i) {
                                    s.proto
                                        .audio_device_action("setBufferSize", json!({ "bufferSize": bs }));
                                }
                            },
                        )),
                );

                if !ad.buffer_size_hint.is_empty() {
                    bs_col = bs_col.child(
                        text(ad.buffer_size_hint.as_str())
                            .font(theme.ui_font(9.5, 400.0))
                            .color(theme.text_muted())
                            .pl(138.0),
                    );
                }

                dev_card = dev_card.child(bs_col);
            }

            // Driver latency + action buttons
            let sr = ad.sample_rate.max(48000.0);
            let total_ms = ((ad.input_latency + ad.output_latency) as f64 / sr) * 1000.0;
            let mut act_row = row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(tr_args(
                        "settings.driverLatencyMsInOut",
                        &[
                            ("totalMs", &format!("{:.1}", total_ms)),
                            ("inputLatency", &ad.input_latency),
                            ("outputLatency", &ad.output_latency),
                            (
                                "xruns",
                                &(if ad.xruns > 0 {
                                    tr_args("settings.dropouts", &[("xruns", &ad.xruns)])
                                } else {
                                    String::new()
                                }),
                            ),
                        ],
                    ))
                    .font(theme.ui_font(10.5, 500.0))
                    .color(theme.text_secondary()),
                )
                .child(spacer());

            if ad.has_control_panel {
                act_row = act_row.child(skinned_button(
                    "set/ad-panel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("settings.controlPanel")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.audio_device_action("showControlPanel", json!({}));
                    },
                ));
            }

            act_row = act_row
                .child(skinned_button(
                    "set/ad-reset",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.resetDevice")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.audio_device_action("resetDevice", json!({}));
                    },
                ))
                .child(skinned_button(
                    "set/ad-rescan",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.rescan")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.audio_device_action("getState", json!({ "rescan": true }));
                    },
                ));
            dev_card = dev_card.child(act_row);

            if ad.can_mute_input {
                let muted = ad.input_muted;
                dev_card = dev_card.child(setting_toggle_row(
                    "set/ad-mute-in",
                    tr("settings.muteAudioInput"),
                    if ad.feedback_risk {
                        tr("settings.builtInMicSpeakersDetected")
                    } else {
                        tr("settings.temporarilyMuteLiveHardwareAudio")
                    },
                    muted,
                    theme,
                    move |s| s.proto.audio_device_action("setInputMuted", json!({ "muted": !muted })),
                ));
            }
        }

        page = page.child(section_card(tr("settings.audioDeviceJuceStandalone"), theme, dev_card));

        // MIDI Inputs & Output card
        if ad.known {
            let mut midi_col = col().w_full().gap(6.0);

            if ad.midi_inputs.is_empty() {
                midi_col = midi_col.child(
                    text(tr("settings.noMidiInputDevicesDetected"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted()),
                );
            } else {
                for mi in &ad.midi_inputs {
                    let id = mi.identifier.clone();
                    let en = mi.enabled;
                    midi_col = midi_col.child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(mi.name.as_str())
                                    .font(theme.ui_font(11.5, 500.0))
                                    .color(theme.text()),
                            )
                            .child(spacer())
                            .child(toggle_switch(
                                &format!("set/midi-in/{}", mi.identifier),
                                theme,
                                en,
                                true,
                                move |s| {
                                    s.proto.audio_device_action(
                                        "setMidiInputEnabled",
                                        json!({ "identifier": id, "enabled": !en }),
                                    );
                                },
                            )),
                    );
                }
            }

            if ad.show_midi_output || !ad.midi_outputs.is_empty() {
                let cur_mo_name = if ad.midi_output.is_empty() {
                    tr("common.none").to_string()
                } else {
                    ad.midi_outputs
                        .iter()
                        .find(|o| o.identifier == ad.midi_output)
                        .map(|o| o.name.clone())
                        .unwrap_or_else(|| ad.midi_output.clone())
                };
                let mut mo_ids = vec![String::new()];
                let mut mo_items = vec![DropdownItem::new(tr("common.none"), ad.midi_output.is_empty())];

                for mo in &ad.midi_outputs {
                    mo_ids.push(mo.identifier.clone());
                    mo_items.push(DropdownItem::new(mo.name.clone(), ad.midi_output == mo.identifier));
                }

                let mo_row = row()
                    .w_full()
                    .pt(6.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(tr_upper("common.midiOutput"))
                            .font(theme.ui_font(10.0, 700.0))
                            .color(theme.text_muted())
                            .w(130.0),
                    )
                    .child(dropdown(
                        "set/midi-out-dd",
                        s,
                        theme,
                        &cur_mo_name,
                        Some(260.0),
                        26.0,
                        mo_items,
                        move |s, i| {
                            if let Some(id) = mo_ids.get(i) {
                                s.proto
                                    .audio_device_action("setMidiOutput", json!({ "identifier": id }));
                            }
                        },
                    ));
                midi_col = midi_col
                    .child(el().w_full().h(1.0).my(4.0).fill(theme.border()))
                    .child(mo_row);
            }

            page = page.child(section_card(tr_upper("common.midiDevices"), theme, midi_col));
        }
    } else {
        page = page.child(section_card(
            tr("settings.audioEngine"),
            theme,
            col()
                .w_full()
                .gap(8.0)
                .child(
                    text(tr_args(
                        "settings.sampleRateHzBlockSize",
                        &[
                            // Read static audio format fields directly without subscribing this view
                            // to continuous live-meter telemetry ticks.
                            ("max", &format!("{:.0}", s.client.telemetry.sample_rate.max(48000.0))),
                            ("max2", &s.client.ext.dsp_perf.block_size.max(512)),
                            ("effectiveMode", &s.client.ext.input_mode.effective_mode),
                        ],
                    ))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.text())
                    .w_full()
                    .wrap(),
                )
                .child(
                    text(tr("settings.theHostChoosesTheAudio"))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.text_muted())
                        .w_full()
                        .wrap(),
                ),
        ));
    }

    page.child(section_card(
        tr("settings.signalPathAutomation"),
        theme,
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(skinned_button(
                        "set/sig-test",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("settings.runSignalPathTest")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.proto.send("runSignalPathTest", json!({}));
                        },
                    ))
                    .child(
                        text(s.client.ext.dsp_perf.signal_test_result.as_str())
                            .font(theme.ui_font(11.0, 600.0))
                            .color(if s.client.ext.dsp_perf.signal_test_passed {
                                theme.success()
                            } else {
                                theme.error()
                            }),
                    ),
            )
            .child(setting_toggle_row(
                "set/show-ch",
                tr("midi.showEffectChannelsChoice"),
                tr("settings.displayFollowMonoMonoL"),
                show_ch,
                theme,
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL,
                        json!(!show_ch),
                    )
                },
            ))
            .child(fit_row(s, "set/midi", || {
                row()
                    .center_y()
                    .child(
                        text(tr_args(
                            "settings.automationSlotsConfigured",
                            &[("count", &s.client.ext.automation.slots.len())],
                        ))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                    )
                    .child(spacer())
                    .child(skinned_button(
                        "set/open-midi",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        narrow_icon("ui-midi"),
                        Some(tr("settings.openMidiAutomation")),
                        None,
                        28.0,
                        11.0,
                        false,
                        |s| {
                            s.midi_modal_open = true;
                        },
                    ))
            })),
    ))
}

// ── Tab 2: DSP Performance (Diagnostics / Processing / Levels & Switching) ─────

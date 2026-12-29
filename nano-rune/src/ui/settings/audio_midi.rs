use super::audio_device::{build_audio_device, build_midi_devices};
use super::*;

/// A figure the engine has not given yet reads "—", never a made-up one.
fn known(value: f64) -> String {
    if value > 0.0 {
        format!("{value:.0}")
    } else {
        "—".to_string()
    }
}

pub(super) fn build_audio_midi_tab(s: &AppState, theme: &Theme) -> El {
    let show_ch = s.client.ext.setting_bool(
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL,
        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL_DEFAULT,
    );
    let test_result = s.client.ext.dsp_perf.signal_test_result.as_str();
    let signal_test = setting_row(
        tr("common.signalPathTest"),
        theme,
        row()
            .w_full()
            .gap(10.0)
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
                |s| s.proto.send("runSignalPathTest", json!({})),
            ))
            .child(
                text(test_result)
                    .font(theme.ui_font(11.0, 600.0))
                    .color(if s.client.ext.dsp_perf.signal_test_passed {
                        theme.success()
                    } else {
                        theme.error()
                    })
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            ),
    );
    let mut page = col().w_full().gap(12.0);

    if s.client.ext.environment.audio_device_settings {
        page = page.child(section_card(
            tr_upper("common.audioDevice"),
            theme,
            col()
                .w_full()
                .gap(8.0)
                .child(build_audio_device(s, theme))
                .child(signal_test),
        ));
    } else {
        page = page.child(section_card(
            tr_upper("common.audioDevice"),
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
                            ("max", &known(s.client.telemetry.sample_rate)),
                            ("max2", &known(f64::from(s.client.ext.dsp_perf.block_size))),
                            ("effectiveMode", &s.client.ext.input_mode.effective_mode),
                        ],
                    ))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.text())
                    .w_full()
                    .wrap(),
                )
                .children(setting_hint(tr("settings.theHostChoosesTheAudio"), theme))
                .child(signal_test),
        ));
    }

    if s.client.ext.environment.midi_device_settings && s.client.ext.audio_device.known {
        page = page.child(section_card(
            tr_upper("common.midiDevices"),
            theme,
            build_midi_devices(s, theme),
        ));
    }

    page.child(output_levels::build_output_card(s, theme))
        .child(output_levels::build_calibration_card(s, theme))
        .child(section_card(
            tr_upper("common.signalPath"),
            theme,
            setting_toggle_row(
                "set/show-ch",
                tr("midi.showEffectChannelsChoice"),
                tr("midi.addsAChannelsChoiceTo"),
                show_ch,
                theme,
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::AUDIO_SIGNAL_PATH_CHANNEL_MODE_CONTROL,
                        json!(!show_ch),
                    )
                },
            ),
        ))
        .child(section_card(
            tr_upper("common.midiAutomation"),
            theme,
            fit_row(s, "set/midi", || {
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
                            s.proto.get_automation();
                        },
                    ))
            }),
        ))
}

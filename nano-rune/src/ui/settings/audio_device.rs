//! The standalone app's own audio and MIDI devices (`settings/audioDevice.ts`).
use super::*;
use crate::model_ext::{AudioChannelOption, AudioDeviceState, audio_device_alert};

/// A menu's choices with what each stands for.
struct Choices<T> {
    items: Vec<DropdownItem>,
    values: Vec<T>,
    label: String,
}

impl<T: PartialEq> Choices<T> {
    fn new(options: Vec<(T, String)>, chosen: &T) -> Self {
        let label = options
            .iter()
            .find(|(v, _)| v == chosen)
            .map(|(_, l)| l.clone())
            .unwrap_or_default();
        let items = options.iter().map(|(v, l)| DropdownItem::new(l, v == chosen)).collect();
        Self {
            items,
            values: options.into_iter().map(|(v, _)| v).collect(),
            label,
        }
    }
}

/// Devices, then "none". A chosen device that has gone stays listed, so the menu shows what broke.
fn device_options(devices: &[String], chosen: &str, none: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = devices.iter().map(|d| (d.clone(), d.clone())).collect();

    if !chosen.is_empty() && !devices.iter().any(|d| d == chosen) {
        out.insert(
            0,
            (
                chosen.to_string(),
                tr_args("settings.disconnected", &[("selected", &chosen)]),
            ),
        );
    }

    out.push((String::new(), none.to_string()));
    out
}

/// "None" (-1), then each channel group by index.
fn channel_options(groups: &[AudioChannelOption]) -> Vec<(i32, String)> {
    std::iter::once((-1, tr("common.none").to_string()))
        .chain(groups.iter().enumerate().map(|(i, g)| (i as i32, g.name.clone())))
        .collect()
}

fn active_channel_group(groups: &[AudioChannelOption]) -> i32 {
    groups.iter().position(|g| g.active).map_or(-1, |i| i as i32)
}

/// The rates or sizes the device offers, with the one it runs at even when that is not one of them.
fn with_current<T: Copy + PartialOrd + Default>(values: &[T], current: T) -> Vec<T> {
    let mut out = values.to_vec();

    if current > T::default() && !out.contains(&current) {
        out.push(current);
        out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    }

    out
}

fn ms_text(samples: i32, sample_rate: f64) -> String {
    format!("{:.1}", samples as f64 * 1000.0 / sample_rate)
}

fn buffer_size_label(samples: i32, sample_rate: f64) -> String {
    if sample_rate > 0.0 {
        tr_args(
            "common.samplesMs",
            &[
                ("latencySamples", &samples),
                ("latencyMs", &ms_text(samples, sample_rate)),
            ],
        )
    } else {
        tr_args("effects.samples", &[("latency", &samples)])
    }
}

/// Why the sample rate cannot be changed, when the device offers only one.
fn sample_rate_hint(ad: &AudioDeviceState) -> &'static str {
    if ad.sample_rates.len() > 1 {
        ""
    } else if ad.device_type == "Windows Audio" {
        tr("settings.windowsFixesTheRateIn")
    } else {
        tr("settings.theAudioDriverSetsThe")
    }
}

fn buffer_size_hint(ad: &AudioDeviceState) -> &'static str {
    if ad.buffer_sizes.len() > 1 {
        ""
    } else if ad.has_control_panel {
        tr("settings.thisDriverSetsItsOwn")
    } else {
        tr("settings.theAudioDriverSetsTheBuffer")
    }
}

/// What the driver says its latency is, and the dropouts since it opened.
fn latency_text(ad: &AudioDeviceState) -> String {
    let mut parts: Vec<String> = Vec::new();

    if ad.device_open && ad.sample_rate > 0.0 && (ad.input_latency > 0 || ad.output_latency > 0) {
        parts.push(tr_args(
            "settings.latencyReportedByTheDriver",
            &[
                ("total", &ms_text(ad.input_latency + ad.output_latency, ad.sample_rate)),
                ("input", &ms_text(ad.input_latency, ad.sample_rate)),
                ("output", &ms_text(ad.output_latency, ad.sample_rate)),
            ],
        ));
    }

    if ad.xruns > 0 {
        parts.push(tr_args(
            "settings.dropoutsSinceTheDeviceOpened",
            &[("xruns", &ad.xruns)],
        ));
    }

    parts.join(" ")
}

fn mute_hint(ad: &AudioDeviceState) -> &'static str {
    match (ad.input_muted, ad.feedback_risk) {
        (true, true) => tr("settings.mutedBecauseTheBuiltIn"),
        (true, false) => tr("settings.theAmpHearsNothingWhile"),
        (false, true) => tr("settings.theBuiltInMicrophoneCan"),
        (false, false) => tr("settings.silencesTheInputToStop"),
    }
}

fn menu<T: PartialEq + Clone + 'static>(
    s: &AppState,
    theme: &Theme,
    key: &str,
    choices: Choices<T>,
    fixed: bool,
    pick: impl Fn(&mut AppState, T) + 'static,
) -> El {
    let Choices { items, values, label } = choices;
    // A list of one is shown for what it reads, but cannot be opened.
    let items = if fixed {
        items.into_iter().map(|i| i.disabled(true)).collect()
    } else {
        items
    };
    dropdown(key, s, theme, &label, None, 30.0, items, move |s, i| {
        if let Some(v) = values.get(i) {
            pick(s, v.clone());
        }
    })
    .w(0.0)
    .grow(1.0)
    .min_w(0.0)
    .max_w(420.0)
}

fn small_button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    label: &str,
    disabled: bool,
    on: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(label),
        None,
        28.0,
        10.5,
        disabled,
        on,
    )
}

fn alert_row(s: &AppState, theme: &Theme, ad: &AudioDeviceState) -> Option<El> {
    let error = s.client.ext.audio_device_error.as_str();
    let (msg, action) = if ad.known || !error.is_empty() {
        audio_device_alert(ad, error)?
    } else {
        (tr("settings.lookingForAudioDevices").to_string(), None)
    };
    let tint = if action.is_some() {
        theme.error()
    } else {
        theme.warning()
    };
    Some(
        row()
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
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            )
            .children(action.map(|(label, request)| {
                small_button(s, theme, "set/ad-alert", label, false, move |s| {
                    s.proto.audio_device_action(request, json!({}))
                })
            })),
    )
}

/// The audio device's rows.
pub(super) fn build_audio_device(s: &AppState, theme: &Theme) -> El {
    let ad = &s.client.ext.audio_device;
    let mut out = col().w_full().gap(8.0).children(alert_row(s, theme, ad));

    if !ad.known {
        return out.child(row().child(small_button(
            s,
            theme,
            "set/ad-load",
            tr("settings.loadDevices"),
            false,
            |s| {
                s.proto.audio_device_action("getState", json!({ "rescan": true }));
                s.proto.audio_device_action("watchLevels", json!({ "enabled": true }));
            },
        )));
    }

    if ad.device_types.len() > 1 {
        let options = ad.device_types.iter().map(|t| (t.clone(), t.clone())).collect();
        out = out.child(setting_row(
            tr("common.audioDriver"),
            theme,
            menu(
                s,
                theme,
                "set/ad-drv-dd",
                Choices::new(options, &ad.device_type),
                false,
                |s, t| {
                    s.proto.audio_device_action("setDeviceType", json!({ "deviceType": t }));
                },
            )
            .help(tr("common.audioDriver")),
        ));
    }

    // One menu for drivers that open both sides as one device, named for that.
    if ad.separate_io {
        out = out.child(setting_row(
            tr("common.inputDevice"),
            theme,
            menu(
                s,
                theme,
                "set/ad-in-dd",
                Choices::new(
                    device_options(&ad.input_devices, &ad.input_device, tr("settings.noInput")),
                    &ad.input_device,
                ),
                false,
                |s, name| {
                    s.proto
                        .audio_device_action("setDevice", json!({ "kind": "input", "name": name }));
                },
            )
            .help(tr("common.inputDevice")),
        ));
    }

    let (label, none, kind) = if ad.separate_io {
        (tr("common.outputDevice"), tr("settings.noOutput"), "output")
    } else {
        (tr("settings.device"), tr("settings.noDevice"), "linked")
    };
    out = out.child(setting_row(
        label,
        theme,
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                menu(
                    s,
                    theme,
                    "set/ad-out-dd",
                    Choices::new(
                        device_options(&ad.output_devices, &ad.output_device, none),
                        &ad.output_device,
                    ),
                    false,
                    move |s, name| {
                        s.proto
                            .audio_device_action("setDevice", json!({ "kind": kind, "name": name }));
                    },
                )
                .help(label),
            )
            .child(small_button(
                s,
                theme,
                "set/ad-test",
                tr("common.test"),
                !ad.device_open || ad.output_device.is_empty(),
                |s| s.proto.audio_device_action("playTestTone", json!({})),
            )),
    ));

    if !ad.input_channels.is_empty() {
        out = out.child(setting_row(
            tr("common.inputChannels"),
            theme,
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    menu(
                        s,
                        theme,
                        "set/ad-inch-dd",
                        Choices::new(
                            channel_options(&ad.input_channels),
                            &active_channel_group(&ad.input_channels),
                        ),
                        false,
                        |s, group| {
                            s.proto
                                .audio_device_action("setInputChannels", json!({ "group": group }));
                        },
                    )
                    .help(tr("common.inputChannels")),
                )
                .child(input_meter(s, theme, ad)),
        ));
    }

    // A two-channel output has nothing to choose, unless it has somehow been switched off.
    let output_group = active_channel_group(&ad.output_channels);

    if ad.output_channels.len() > 1 || (!ad.output_channels.is_empty() && output_group < 0) {
        out = out.child(setting_row(
            tr("common.outputChannels"),
            theme,
            menu(
                s,
                theme,
                "set/ad-outch-dd",
                Choices::new(channel_options(&ad.output_channels), &output_group),
                false,
                |s, group| {
                    s.proto
                        .audio_device_action("setOutputChannels", json!({ "group": group }));
                },
            )
            .help(tr("common.outputChannels")),
        ));
    }

    if ad.device_open {
        let rates = with_current(&ad.sample_rates, ad.sample_rate)
            .into_iter()
            .map(|r| (r, tr_args("common.hz", &[("value", &r)])))
            .collect();
        out = out
            .child(setting_row(
                tr("common.sampleRate"),
                theme,
                menu(
                    s,
                    theme,
                    "set/ad-sr-dd",
                    Choices::new(rates, &ad.sample_rate),
                    ad.sample_rates.len() <= 1,
                    |s, rate| {
                        s.proto
                            .audio_device_action("setSampleRate", json!({ "sampleRate": rate }));
                    },
                )
                .help(tr("common.sampleRate")),
            ))
            .children(setting_hint(sample_rate_hint(ad), theme));
        let sizes = with_current(&ad.buffer_sizes, ad.buffer_size)
            .into_iter()
            .map(|n| (n, buffer_size_label(n, ad.sample_rate)))
            .collect();
        out = out
            .child(setting_row(
                tr("common.bufferSize"),
                theme,
                menu(
                    s,
                    theme,
                    "set/ad-bs-dd",
                    Choices::new(sizes, &ad.buffer_size),
                    ad.buffer_sizes.len() <= 1,
                    |s, size| {
                        s.proto
                            .audio_device_action("setBufferSize", json!({ "bufferSize": size }));
                    },
                )
                .help(tr("common.bufferSize")),
            ))
            .children(setting_hint(buffer_size_hint(ad), theme));
    }

    out = out.children(setting_hint(&latency_text(ad), theme));

    if ad.can_mute_input {
        let muted = ad.input_muted;
        out = out.child(setting_toggle_row(
            "set/ad-mute-in",
            tr("common.muteInput"),
            mute_hint(ad),
            muted,
            theme,
            move |s| s.proto.audio_device_action("setInputMuted", json!({ "muted": !muted })),
        ));
    }

    let buttons = row()
        .gap(8.0)
        .flex_wrap()
        .children(ad.has_control_panel.then(|| {
            small_button(s, theme, "set/ad-panel", tr("common.controlPanel"), false, |s| {
                s.proto.audio_device_action("showControlPanel", json!({}))
            })
        }))
        .child(small_button(
            s,
            theme,
            "set/ad-reset",
            tr("common.resetDevice"),
            false,
            |s| s.proto.audio_device_action("resetDevice", json!({})),
        ))
        .child(small_button(
            s,
            theme,
            "set/ad-rescan",
            tr("common.rescan"),
            false,
            |s| s.proto.audio_device_action("getState", json!({ "rescan": true })),
        ));
    out.child(setting_row(tr("common.driver"), theme, buttons))
}

fn input_meter(s: &AppState, theme: &Theme, ad: &AudioDeviceState) -> El {
    let db = ad.input_level_db;
    let width = if s.is_narrow() { 64.0 } else { 140.0 };
    let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
    let tint = if db > -0.5 {
        theme.error()
    } else if db > -6.0 {
        theme.warning()
    } else {
        theme.success()
    };
    el().w(width)
        .min_w(width)
        .h(8.0)
        .radius(4.0)
        .fill(theme.input())
        .child(el().w(width * norm).h(8.0).radius(4.0).fill(tint))
}

/// The MIDI ports: a switch for each input, and where the preset name goes.
pub(super) fn build_midi_devices(s: &AppState, theme: &Theme) -> El {
    let ad = &s.client.ext.audio_device;
    let mut out = col()
        .w_full()
        .gap(6.0)
        .child(setting_label(tr("common.midiInputs"), theme));

    if ad.midi_inputs.is_empty() {
        out = out.child(
            text(tr("common.none"))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.text_muted()),
        );
    }

    for port in &ad.midi_inputs {
        let (id, enabled) = (port.identifier.clone(), port.enabled);
        out = out.child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    text(port.name.as_str())
                        .font(theme.ui_font(12.0, 500.0))
                        .color(theme.text())
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    toggle_switch(
                        &format!("set/midi-in/{}", port.identifier),
                        theme,
                        enabled,
                        true,
                        move |s| {
                            s.proto.audio_device_action(
                                "setMidiInputEnabled",
                                json!({ "identifier": id, "enabled": !enabled }),
                            );
                        },
                    )
                    .help(port.name.as_str()),
                ),
        );
    }

    out = out.children(setting_hint(tr("midi.enabledInputsDriveMidiLearn"), theme));

    if ad.show_midi_output {
        let mut options: Vec<(String, String)> = ad
            .midi_outputs
            .iter()
            .map(|o| (o.identifier.clone(), o.name.clone()))
            .collect();
        options.push((String::new(), tr("common.none").to_string()));

        if !options.iter().any(|(id, _)| *id == ad.midi_output) {
            let gone = tr_args("settings.disconnected", &[("selected", &"")]);
            options.insert(0, (ad.midi_output.clone(), gone.trim().to_string()));
        }

        out = out
            .child(setting_row(
                tr("common.midiOutput"),
                theme,
                menu(
                    s,
                    theme,
                    "set/midi-out-dd",
                    Choices::new(options, &ad.midi_output),
                    false,
                    |s, id| {
                        s.proto
                            .audio_device_action("setMidiOutput", json!({ "identifier": id }));
                    },
                )
                .help(tr("common.midiOutput")),
            ))
            .children(setting_hint(tr("midi.whereThePresetNameGoes"), theme));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(name: &str, active: bool) -> AudioChannelOption {
        AudioChannelOption {
            name: name.into(),
            active,
        }
    }

    #[test]
    fn a_device_that_has_gone_stays_listed() {
        let have = ["A".to_string(), "B".to_string()];
        let gone = device_options(&have, "C", "No output");
        assert_eq!(gone[0].0, "C");
        assert!(gone[0].1.starts_with("C "));
        assert_eq!(gone[3], (String::new(), "No output".into()));
        assert_eq!(device_options(&have, "B", "None").len(), 3);
        // With nothing chosen the menu reads as its last entry.
        assert_eq!(
            Choices::new(device_options(&have, "", "No output"), &String::new()).label,
            "No output"
        );
    }

    #[test]
    fn channels_offer_none() {
        let groups = [group("1 + 2", false), group("3 + 4", true)];
        let options = channel_options(&groups);
        assert_eq!(options.iter().map(|o| o.0).collect::<Vec<_>>(), [-1, 0, 1]);
        assert_eq!(active_channel_group(&groups), 1);
        assert_eq!(active_channel_group(&groups[..1]), -1);
    }

    #[test]
    fn times_are_worked_out_at_the_rate_the_device_runs_at() {
        assert_eq!(ms_text(441, 44100.0), "10.0");
        assert_eq!(ms_text(256, 44100.0), "5.8");
        assert!(buffer_size_label(256, 44100.0).contains("5.8"));
        assert!(!buffer_size_label(256, 0.0).contains("ms"));
        assert_eq!(with_current(&[64, 128], 96), [64, 96, 128]);
        assert_eq!(with_current(&[64, 128], 0), [64, 128]);
        let ad = AudioDeviceState {
            device_open: true,
            sample_rate: 44100.0,
            input_latency: 441,
            output_latency: 882,
            ..Default::default()
        };
        assert!(latency_text(&ad).contains("30.0"));
    }
}

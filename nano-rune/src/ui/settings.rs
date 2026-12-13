#![allow(dead_code)]

use crate::app_state::AppState;
use crate::model::{DensityMode, Page};
use crate::theme::{THEMES, Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, icon_el, skinned_button, toggle_switch};
use rune::{
    Color, Cursor, El, LineCap, Path, ScrollSpec, Shape, SurfaceFit, canvas, col, el, row, spacer,
    text,
};
use serde_json::json;

/// Complete 6-tab WebView Settings Panel (`settings-panel.html`):
/// 0 = General, 1 = Audio & MIDI, 2 = DSP Performance, 3 = User Interface, 4 = Collections, 5 = Help.
pub fn build_settings_page(s: &AppState, theme: &Theme) -> El {
    let tab = |idx: usize, label: &'static str| {
        let active = s.settings_tab == idx;
        skinned_button(
            &format!("set/tab/{idx}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            28.0,
            11.0,
            false,
            move |s| {
                let prev = s.settings_tab;
                s.settings_tab = idx;
                if idx == 1 && s.client.ext.environment.audio_device_settings {
                    s.proto.audio_device_action("getState", json!({}));
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": true }));
                } else if prev == 1 && idx != 1 && s.client.ext.environment.audio_device_settings {
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                }
            },
        )
    };

    let show_col_tab = s.client.ext.are_advanced_library_features_enabled();
    let eff_tab = if s.settings_tab == 4 && !show_col_tab { 0 } else { s.settings_tab };

    let body = match eff_tab {
        0 => build_general_tab(s, theme),
        1 => build_audio_midi_tab(s, theme),
        2 => build_dsp_performance_tab(s, theme),
        3 => build_ui_tab(s, theme),
        4 => build_collections_tab(s, theme),
        _ => build_help_tab(s, theme),
    };

    let mut tabs_row = row()
        .w_full()
        .gap(6.0)
        .child(tab(0, "General"))
        .child(tab(1, "Audio & MIDI"))
        .child(tab(2, "DSP Performance"))
        .child(tab(3, "User Interface"));
    if show_col_tab {
        tabs_row = tabs_row.child(tab(4, "Collections"));
    }
    tabs_row = tabs_row.child(tab(5, "Help"));

    let update_banner = if !s.client.ext.app_info.update_available_version.is_empty() {
        let ver = s.client.ext.app_info.update_available_version.clone();
        let url = s.client.ext.app_info.update_url.clone();
        row()
            .w_full()
            .max_w(1080.0)
            .px(14.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(8.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(text(format!("Soundshed Guitar v{ver} is available!")).font(theme.ui_font(12.0, 600.0)).color(theme.accent()))
            .child(spacer())
            .child(skinned_button("set/upd-notes", theme, &s.assets, ButtonLook::Edged, None, Some("Release Notes"), None, 24.0, 10.0, false, |s| {
                s.update_modal_open = true;
            }))
            .child(skinned_button("set/upd-dl", theme, &s.assets, ButtonLook::Primary, Some("ui-share"), Some("Download"), None, 24.0, 10.0, url.is_empty(), move |s| {
                s.proto.open_url(&url);
            }))
    } else {
        el()
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(18.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(icon_el(&s.assets, "ui-gear", 18.0, theme.accent()))
                .child(text("Settings").font(theme.title_font(17.0)).color(theme.text()))
                .child(spacer())
                .child(skinned_button("set/close", theme, &s.assets, ButtonLook::Edged, Some("ui-close"), Some("Close"), None, 28.0, 11.5, false, |s| {
                    if s.settings_tab == 1 && s.client.ext.environment.audio_device_settings {
                        s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                    }
                    s.page = s.page_before_settings;
                })),
        )
        .child(tabs_row)
        .child(update_banner)
        .child(el().w_full().h(1.0).fill(theme.border()))
        .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(body))
}

fn section_card(title: &str, theme: &Theme, inner: El) -> El {
    col()
        .w_full()
        .max_w(1080.0)
        .padding(14.0)
        .gap(10.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(text(title).font(theme.ui_font(10.5, 700.0).tracking(0.8)).color(theme.text_muted()))
        .child(inner)
}

fn setting_toggle_row<F>(
    key: &str,
    label: &str,
    hint: &str,
    checked: bool,
    theme: &Theme,
    on_toggle: F,
) -> El
where
    F: Fn(&mut AppState) + 'static,
{
    row()
        .w_full()
        .center_y()
        .gap(12.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(label).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                .child(text(hint).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted())),
        )
        .child(toggle_switch(key, theme, checked, true, on_toggle))
}

// ── Tab 0: General ─────────────────────────────────────────────────────────────

fn build_general_tab(s: &AppState, theme: &Theme) -> El {
    let info = &s.client.ext.app_info;
    let oauth = &s.client.ext.t3k_oauth;
    let auto_upd = s.client.ext.setting_bool("app.updateCheckEnabled", true);
    let active_idx = s.client.ext.setting_bool("resources.folderBrowser.activeIndexing", false);

    col()
        .w_full()
        .gap(12.0)
        .child(section_card(
            "APPLICATION & UPDATES",
            theme,
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .child(text(format!("Soundshed Guitar {} ({} · {})", info.version, info.os, info.cpu)).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                        .child(spacer())
                        .child(skinned_button("set/check-upd", theme, &s.assets, ButtonLook::Edged, None, Some(if info.update_checking { "Checking…" } else { "Check for Updates" }), None, 26.0, 10.5, info.update_checking, |s| {
                            s.client.ext.app_info.update_checking = true;
                            s.proto.send("checkForUpdates", json!({ "force": true }));
                            s.client.toast = Some("Checking for updates…".to_string());
                        })),
                )
                .child(setting_toggle_row(
                    "set/auto-upd",
                    "Check for updates on startup",
                    "Automatically check for new Soundshed Guitar releases when launching.",
                    auto_upd,
                    theme,
                    move |s| s.proto.set_app_setting(&mut s.client, "app.updateCheckEnabled", json!(!auto_upd)),
                )),
        ))
        .child(if s.client.ext.feature_enabled("tone3000") {
            section_card(
                "TONE3000 ACCOUNT & API",
                theme,
                col()
                    .w_full()
                    .gap(8.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(12.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(text(if oauth.status == "connected" { format!("Connected as {}", oauth.username) } else if oauth.status == "pending" { "Waiting for browser authorization…".to_string() } else { "Not connected to TONE3000".to_string() }).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                                    .child(text(if !oauth.error.is_empty() { oauth.error.as_str() } else { "Sign in to sync your TONE3000 favourites and download directly into your library." }).font(theme.ui_font(10.0, 400.0)).color(if !oauth.error.is_empty() { theme.error() } else { theme.text_muted() })),
                            )
                            .child(if oauth.status == "connected" {
                                skinned_button("set/t3k-out", theme, &s.assets, ButtonLook::Edged, None, Some("Disconnect"), None, 28.0, 11.0, false, |s| {
                                    s.proto.send("disconnectTone3000OAuth", json!({}));
                                })
                            } else if oauth.status == "pending" {
                                skinned_button("set/t3k-cancel", theme, &s.assets, ButtonLook::Edged, None, Some("Cancel"), None, 28.0, 11.0, false, |s| {
                                    s.proto.send("cancelTone3000OAuth", json!({}));
                                })
                            } else {
                                skinned_button("set/t3k-in", theme, &s.assets, ButtonLook::Primary, None, Some("Connect TONE3000"), None, 28.0, 11.0, false, |s| {
                                    s.proto.send("startTone3000OAuth", json!({}));
                                })
                            }),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(skinned_button("set/t3k-health", theme, &s.assets, ButtonLook::Edged, None, Some("Check API Health"), None, 24.0, 10.0, false, |s| {
                                s.proto.check_tone3000_health();
                            }))
                            .child(text(s.client.ext.t3k_health_status.as_str()).font(theme.ui_font(10.5, 500.0)).color(theme.text_secondary())),
                    ),
            )
        } else {
            el()
        })
        .child(section_card(
            "DATA & STORAGE",
            theme,
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .wrap()
                        .child(skinned_button("set/open-data", theme, &s.assets, ButtonLook::Edged, Some("ui-folder"), Some("Open Data Folder"), None, 28.0, 11.0, false, |s| {
                            s.proto.send("openDataFolder", json!({}));
                        }))
                        .child(if s.client.ext.feature_enabled("resourceLibrary") {
                            row()
                                .gap(6.0)
                                .child(skinned_button("set/backup-lib", theme, &s.assets, ButtonLook::Edged, Some("ui-save"), Some("Export Used Library…"), None, 28.0, 10.5, false, |s| {
                                    s.proto.send("exportLibraryArchive", json!({ "resources": "used" }));
                                }))
                                .child(skinned_button("set/backup-all", theme, &s.assets, ButtonLook::Edged, Some("ui-save"), Some("Export Full Library…"), None, 28.0, 10.5, false, |s| {
                                    s.proto.send("exportLibraryArchive", json!({ "resources": "all" }));
                                }))
                        } else {
                            el()
                        })
                        .child(skinned_button("set/import-arc", theme, &s.assets, ButtonLook::Edged, None, Some("Import Archive…"), None, 28.0, 11.0, false, |s| {
                            s.proto.import_preset_archive();
                        })),
                )
                .child(setting_toggle_row(
                    "set/active-idx",
                    "Active Local Folder Indexing",
                    "Continuously monitor added watch folders for new NAM models and IR WAV files.",
                    active_idx,
                    theme,
                    move |s| s.proto.set_app_setting(&mut s.client, "resources.folderBrowser.activeIndexing", json!(!active_idx)),
                )),
        ))
}

// ── Tab 1: Audio & MIDI (Full Standalone Device Selector + MIDI Devices) ───────

fn build_audio_midi_tab(s: &AppState, theme: &Theme) -> El {
    let show_ch = s.client.ext.setting_bool("audio.signalPath.channelModeControl", false);
    let ad = &s.client.ext.audio_device;
    let standalone_audio = s.client.ext.environment.audio_device_settings;

    let mut page = col().w_full().gap(12.0);

    if standalone_audio {
        let mut dev_card = col().w_full().gap(10.0);

        if !s.client.ext.audio_device_error.is_empty() {
            dev_card = dev_card.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(set_alpha(theme.error(), 0.14))
                    .border(1.0, set_alpha(theme.error(), 0.5))
                    .child(text(s.client.ext.audio_device_error.as_str()).font(theme.ui_font(11.0, 600.0)).color(theme.error()).grow(1.0))
                    .child(skinned_button("set/ad-reset-err", theme, &s.assets, ButtonLook::Edged, None, Some("Reset Device"), None, 24.0, 10.0, false, |s| {
                        s.proto.audio_device_action("resetDevice", json!({}));
                    })),
            );
        }

        if !ad.known {
            dev_card = dev_card.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(10.0)
                    .child(text("Audio device state not loaded yet.").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                    .child(skinned_button("set/ad-load", theme, &s.assets, ButtonLook::Primary, None, Some("Load Devices"), None, 26.0, 10.5, false, |s| {
                        s.proto.audio_device_action("getState", json!({ "rescan": true }));
                        s.proto.audio_device_action("watchLevels", json!({ "enabled": true }));
                    })),
            );
        } else {
            // Audio Driver Type chips
            if ad.device_types.len() > 1 {
                let mut drv_row = row().w_full().gap(6.0).center_y();
                drv_row = drv_row.child(text("AUDIO DRIVER").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0));
                for dt in &ad.device_types {
                    let active = ad.device_type == *dt;
                    let dt_c = dt.clone();
                    drv_row = drv_row.child(skinned_button(
                        &format!("set/ad-drv/{dt}"),
                        theme,
                        &s.assets,
                        if active { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some(dt),
                        None,
                        26.0,
                        10.5,
                        false,
                        move |s| s.proto.audio_device_action("setDeviceType", json!({ "deviceType": dt_c })),
                    ));
                }
                dev_card = dev_card.child(drv_row);
            }

            // Output / Linked Device cycling + Test Tone
            let out_devs = ad.output_devices.clone();
            let cur_out = ad.output_device.clone();
            let cur_out_lbl = if cur_out.is_empty() {
                "(None — click to pick)".to_string()
            } else {
                cur_out.clone()
            };
            let dev_kind = if ad.separate_io { "output" } else { "linked" };
            let out_label = if ad.separate_io { "OUTPUT DEVICE" } else { "AUDIO DEVICE" };
            dev_card = dev_card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(text(out_label).font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                    .child(skinned_button(
                        "set/ad-out-cycle",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(cur_out_lbl.as_str()),
                        None,
                        28.0,
                        11.0,
                        out_devs.is_empty(),
                        move |s| {
                            if out_devs.is_empty() { return; }
                            let idx = out_devs.iter().position(|d| d == &cur_out).map(|i| (i + 1) % out_devs.len()).unwrap_or(0);
                            s.proto.audio_device_action("setDevice", json!({ "kind": dev_kind, "name": out_devs[idx] }));
                        },
                    ))
                    .child(skinned_button(
                        "set/ad-test",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some("Test Tone"),
                        None,
                        28.0,
                        10.5,
                        !ad.device_open || ad.output_device.is_empty(),
                        |s| s.proto.audio_device_action("playTestTone", json!({})),
                    )),
            );

            // Input Device (when separateIO)
            if ad.separate_io {
                let in_devs = ad.input_devices.clone();
                let cur_in = ad.input_device.clone();
                let cur_in_lbl = if cur_in.is_empty() {
                    "No input".to_string()
                } else {
                    cur_in.clone()
                };
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text("INPUT DEVICE").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                        .child(skinned_button(
                            "set/ad-in-cycle",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(cur_in_lbl.as_str()),
                            None,
                            28.0,
                            11.0,
                            in_devs.is_empty(),
                            move |s| {
                                if in_devs.is_empty() { return; }
                                let idx = in_devs.iter().position(|d| d == &cur_in).map(|i| (i + 1) % in_devs.len()).unwrap_or(0);
                                s.proto.audio_device_action("setDevice", json!({ "kind": "input", "name": in_devs[idx] }));
                            },
                        )),
                );
            }

            // Input Channels + Live Input Level Meter
            if !ad.input_channels.is_empty() {
                let active_idx = ad.input_channels.iter().position(|c| c.active);
                let cur_ch = active_idx.map(|i| ad.input_channels[i].name.as_str()).unwrap_or("None");
                let ch_count = ad.input_channels.len();
                let lv_norm = ((ad.input_level_db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
                let lv_col = if ad.input_level_db > -0.5 { theme.error() } else if ad.input_level_db > -6.0 { theme.warning() } else { theme.success() };
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text("INPUT CHANNELS").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                        .child(skinned_button(
                            "set/ad-inch",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(cur_ch),
                            None,
                            26.0,
                            10.5,
                            ch_count <= 1,
                            move |s| {
                                let next = match active_idx {
                                    Some(i) => ((i + 1) % ch_count) as i32,
                                    None => 0,
                                };
                                s.proto.audio_device_action("setInputChannels", json!({ "group": next }));
                            },
                        ))
                        .child(
                            el().w(140.0)
                                .h(8.0)
                                .radius(4.0)
                                .fill(theme.input())
                                .child(el().w(140.0 * lv_norm).h(8.0).radius(4.0).fill(lv_col)),
                        )
                        .child(text(if ad.input_level_db <= -59.5 { "-∞ dB".to_string() } else { format!("{:.1} dB", ad.input_level_db) }).font(theme.ui_font(10.0, 600.0)).color(theme.text_muted())),
                );
            }

            // Output Channels selector
            if !ad.output_channels.is_empty() {
                let active_out_idx = ad.output_channels.iter().position(|c| c.active);
                let cur_out_ch = active_out_idx.map(|i| ad.output_channels[i].name.as_str()).unwrap_or("None");
                let out_ch_count = ad.output_channels.len();
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text("OUTPUT CHANNELS").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                        .child(skinned_button(
                            "set/ad-outch",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(cur_out_ch),
                            None,
                            26.0,
                            10.5,
                            out_ch_count <= 1,
                            move |s| {
                                let next = match active_out_idx {
                                    Some(i) => ((i + 1) % out_ch_count) as i32,
                                    None => 0,
                                };
                                s.proto.audio_device_action("setOutputChannels", json!({ "group": next }));
                            },
                        )),
                );
            }

            // Sample Rate & Buffer Size chips
            if !ad.sample_rates.is_empty() {
                let mut sr_row = row().w_full().gap(6.0).center_y();
                sr_row = sr_row.child(text("SAMPLE RATE").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0));
                for &sr in ad.sample_rates.iter().take(6) {
                    let active = (ad.sample_rate - sr).abs() < 1.0;
                    sr_row = sr_row.child(skinned_button(
                        &format!("set/ad-sr/{sr:.0}"),
                        theme,
                        &s.assets,
                        if active { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some(&format!("{:.1} kHz", sr / 1000.0)),
                        None,
                        24.0,
                        10.0,
                        ad.sample_rates.len() <= 1,
                        move |s| s.proto.audio_device_action("setSampleRate", json!({ "sampleRate": sr })),
                    ));
                }
                dev_card = dev_card.child(sr_row);
            }

            if !ad.buffer_sizes.is_empty() {
                let mut bs_row = row().w_full().gap(6.0).center_y();
                bs_row = bs_row.child(text("BUFFER SIZE").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0));
                for &bs in ad.buffer_sizes.iter().take(8) {
                    let active = ad.buffer_size == bs;
                    bs_row = bs_row.child(skinned_button(
                        &format!("set/ad-bs/{bs}"),
                        theme,
                        &s.assets,
                        if active { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some(&format!("{bs}")),
                        None,
                        24.0,
                        10.0,
                        ad.buffer_sizes.len() <= 1,
                        move |s| s.proto.audio_device_action("setBufferSize", json!({ "bufferSize": bs })),
                    ));
                }
                dev_card = dev_card.child(bs_row);
            }

            // Driver latency + action buttons
            let sr = ad.sample_rate.max(48000.0);
            let total_ms = ((ad.input_latency + ad.output_latency) as f64 / sr) * 1000.0;
            let mut act_row = row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text(format!("Driver Latency: {total_ms:.1} ms ({} in + {} out smp){}", ad.input_latency, ad.output_latency, if ad.xruns > 0 { format!(" · {} dropouts", ad.xruns) } else { String::new() })).font(theme.ui_font(10.5, 500.0)).color(theme.text_secondary()))
                .child(spacer());
            if ad.has_control_panel {
                act_row = act_row.child(skinned_button("set/ad-panel", theme, &s.assets, ButtonLook::Edged, None, Some("Control Panel…"), None, 26.0, 10.5, false, |s| {
                    s.proto.audio_device_action("showControlPanel", json!({}));
                }));
            }
            act_row = act_row
                .child(skinned_button("set/ad-reset", theme, &s.assets, ButtonLook::Edged, None, Some("Reset Device"), None, 26.0, 10.5, false, |s| {
                    s.proto.audio_device_action("resetDevice", json!({}));
                }))
                .child(skinned_button("set/ad-rescan", theme, &s.assets, ButtonLook::Edged, None, Some("Rescan"), None, 26.0, 10.5, false, |s| {
                    s.proto.audio_device_action("getState", json!({ "rescan": true }));
                }));
            dev_card = dev_card.child(act_row);

            if ad.can_mute_input {
                let muted = ad.input_muted;
                dev_card = dev_card.child(setting_toggle_row(
                    "set/ad-mute-in",
                    "Mute Audio Input",
                    if ad.feedback_risk { "Built-in mic + speakers detected — muting prevents feedback." } else { "Temporarily mute live hardware audio input." },
                    muted,
                    theme,
                    move |s| s.proto.audio_device_action("setInputMuted", json!({ "muted": !muted })),
                ));
            }
        }

        page = page.child(section_card("AUDIO DEVICE (JUCE STANDALONE)", theme, dev_card));

        // MIDI Inputs & Output card
        if ad.known {
            let mut midi_col = col().w_full().gap(6.0);
            if ad.midi_inputs.is_empty() {
                midi_col = midi_col.child(text("No MIDI input devices detected.").font(theme.ui_font(11.0, 400.0)).color(theme.text_muted()));
            } else {
                for mi in &ad.midi_inputs {
                    let id = mi.identifier.clone();
                    let en = mi.enabled;
                    midi_col = midi_col.child(
                        row()
                            .w_full()
                            .center_y()
                            .child(text(mi.name.as_str()).font(theme.ui_font(11.5, 500.0)).color(theme.text()))
                            .child(spacer())
                            .child(toggle_switch(&format!("set/midi-in/{}", mi.identifier), theme, en, true, move |s| {
                                s.proto.audio_device_action("setMidiInputEnabled", json!({ "identifier": id, "enabled": !en }));
                            })),
                    );
                }
            }
            if ad.show_midi_output || !ad.midi_outputs.is_empty() {
                let cur_mo_name = if ad.midi_output.is_empty() {
                    "None".to_string()
                } else {
                    ad.midi_outputs
                        .iter()
                        .find(|o| o.identifier == ad.midi_output)
                        .map(|o| o.name.clone())
                        .unwrap_or_else(|| ad.midi_output.clone())
                };
                let mut mo_row = row().w_full().pt(6.0).gap(6.0).center_y().wrap()
                    .child(text("MIDI OUTPUT").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(110.0))
                    .child(skinned_button("set/midi-out/none", theme, &s.assets, if ad.midi_output.is_empty() { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("None"), None, 24.0, 10.0, false, |s| {
                        s.proto.audio_device_action("setMidiOutput", json!({ "identifier": "" }));
                    }));
                for mo in &ad.midi_outputs {
                    let active = ad.midi_output == mo.identifier;
                    let id = mo.identifier.clone();
                    mo_row = mo_row.child(skinned_button(
                        &format!("set/midi-out/{}", mo.identifier),
                        theme,
                        &s.assets,
                        if active { ButtonLook::Active } else { ButtonLook::Edged },
                        None,
                        Some(mo.name.as_str()),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| s.proto.audio_device_action("setMidiOutput", json!({ "identifier": id })),
                    ));
                }
                let _ = cur_mo_name;
                midi_col = midi_col.child(el().w_full().h(1.0).my(4.0).fill(theme.border())).child(mo_row);
            }
            page = page.child(section_card("MIDI DEVICES", theme, midi_col));
        }
    } else {
        page = page.child(section_card(
            "AUDIO ENGINE",
            theme,
            col()
                .w_full()
                .gap(8.0)
                .child(text(format!("Sample Rate: {:.0} Hz · Block Size: {} samples · Mode: {}", s.client.telemetry.sample_rate.max(48000.0), s.client.ext.dsp_perf.block_size.max(512), s.client.ext.input_mode.effective_mode)).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                .child(text("The host chooses the audio device. The standalone app has its own device settings here.").font(theme.ui_font(10.5, 400.0)).color(theme.text_muted())),
        ));
    }

    page.child(section_card(
        "SIGNAL PATH & AUTOMATION",
        theme,
        col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(skinned_button("set/sig-test", theme, &s.assets, ButtonLook::Primary, None, Some("Run Signal Path Test"), None, 28.0, 11.0, false, |s| {
                        s.proto.send("runSignalPathTest", json!({}));
                    }))
                    .child(text(s.client.ext.signal_test_result.as_str()).font(theme.ui_font(11.0, 600.0)).color(theme.success())),
            )
            .child(setting_toggle_row(
                "set/show-ch",
                "Show Effect Channels Choice",
                "Display Follow / Mono / Mono L / Mono R channel selector in effect editor headers.",
                show_ch,
                theme,
                move |s| s.proto.set_app_setting(&mut s.client, "audio.signalPath.channelModeControl", json!(!show_ch)),
            ))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(text(format!("{} automation slots configured", s.client.ext.automation.slots.len())).font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                    .child(spacer())
                    .child(skinned_button("set/open-midi", theme, &s.assets, ButtonLook::Edged, None, Some("Open MIDI & Automation…"), None, 28.0, 11.0, false, |s| {
                        s.midi_modal_open = true;
                    })),
            ),
    ))
}

// ── Tab 2: DSP Performance (Diagnostics / Processing / Levels & Switching) ─────

fn build_dsp_performance_tab(s: &AppState, theme: &Theme) -> El {
    let dp = &s.client.ext.dsp_perf;
    let lat_ms = if dp.sample_rate > 0.0 {
        (dp.total_latency_samples as f64 / dp.sample_rate) * 1000.0
    } else {
        0.0
    };

    let sub_btn = |idx: usize, lbl: &'static str| {
        skinned_button(&format!("set/perf/{idx}"), theme, &s.assets, if s.settings_perf_subtab == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| s.settings_perf_subtab = idx)
    };

    let summary_tile = |lbl: &str, val: String, accent: Color| {
        col()
            .grow(1.0)
            .min_w(0.0)
            .padding(12.0)
            .gap(4.0)
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(text(lbl).font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.text_muted()))
            .child(text(val).font(theme.title_font(18.0)).color(accent))
    };

    let sub_body = match s.settings_perf_subtab {
        0 => {
            let pw = 760.0_f32;
            let ph = 84.0_f32;
            let mut sh = Shape::new().view_box(pw, ph);
            sh = sh.line([0.0, ph * 0.5], [pw, ph * 0.5], 1.0, LineCap::Butt, theme.plot_grid());
            if dp.load_history.len() >= 2 {
                let mut p = Path::new();
                let n = dp.load_history.len();
                for (i, &pct) in dp.load_history.iter().enumerate() {
                    let x = (i as f32 / (n - 1) as f32) * pw;
                    let y = ph * (1.0 - (pct / 100.0).clamp(0.0, 1.0));
                    if i == 0 { p = p.move_to([x, y]); } else { p = p.line_to([x, y]); }
                }
                sh = sh.stroke_path(&p, 2.0, LineCap::Round, theme.accent());
            }

            let mut table = col().w_full().gap(4.0);
            if let Some(preset) = &s.client.active_preset {
                for node in &preset.graph.nodes {
                    if node.id == crate::model::INPUT_NODE_ID || node.id == crate::model::OUTPUT_NODE_ID {
                        continue;
                    }
                    let us = dp.node_times_us.get(&node.id).copied().unwrap_or(0.0);
                    let lat = dp.node_latency_samples.get(&node.id).copied().unwrap_or(0);
                    let lvl = s.client.telemetry.nodes.get(&node.id).copied().unwrap_or_default();
                    let name = s.client.node_display_name(node);
                    table = table.child(
                        row()
                            .w_full()
                            .h(28.0)
                            .px(10.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.surface())
                            .child(text(name).font(theme.ui_font(11.0, 600.0)).color(theme.text()).grow(1.0).truncate())
                            .child(text(format!("{:.1} dBFS", lvl.peak_db)).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary()).w(90.0))
                            .child(text(format!("{us:.0} µs")).font(theme.ui_font(10.5, 600.0)).color(theme.accent()).w(70.0))
                            .child(text(format!("{lat} smp")).font(theme.ui_font(10.5, 600.0)).color(theme.text_muted()).w(65.0)),
                    );
                }
            }

            section_card(
                "LIVE DSP DIAGNOSTICS",
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(el().w_full().h(ph).radius(6.0).fill(theme.input()).child(canvas(sh).w_full().h(ph)))
                    .child(text("PER-NODE PROCESSING & LATENCY").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                    .child(table),
            )
        }
        1 => {
            let mc_key = if s.client.ext.environment.standalone {
                "audio.processing.multiCore.standalone"
            } else {
                "audio.processing.multiCore.plugin"
            };
            let multicore = s.client.ext.setting_bool(mc_key, s.client.ext.environment.standalone);
            let fast_nam = s.client.ext.setting_bool("audio.nam.fusedEngine", true);
            let os_idx = s.client.ext.setting_f64("audio.nam.oversampling", 0.0).round() as i32;
            let aa_idx = s.client.ext.setting_f64("audio.nam.antiAliasPhase", 0.0).round() as i32;
            let slim = s.client.ext.setting_f64("audio.nam.slimmableSize", 1.0);

            let mut os_row = row().gap(6.0).center_y();
            for (idx, lbl) in [(0, "Off"), (1, "2x"), (2, "4x"), (3, "8x"), (4, "16x"), (5, "32x")] {
                os_row = os_row.child(skinned_button(&format!("set/os/{idx}"), theme, &s.assets, if os_idx == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| {
                    s.proto.set_app_setting(&mut s.client, "audio.nam.oversampling", json!(idx));
                }));
            }
            let mut aa_row = row().gap(6.0).center_y();
            for (idx, lbl) in [(0, "Minimum Phase"), (1, "Linear Short"), (2, "Linear Long")] {
                aa_row = aa_row.child(skinned_button(&format!("set/aa/{idx}"), theme, &s.assets, if aa_idx == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| {
                    s.proto.set_app_setting(&mut s.client, "audio.nam.antiAliasPhase", json!(idx));
                }));
            }
            let mut qual_row = row().gap(6.0).center_y();
            for (q, lbl) in [(0.25, "25%"), (0.5, "50%"), (0.75, "75%"), (1.0, "100% (Full)")] {
                qual_row = qual_row.child(skinned_button(&format!("set/slim/{lbl}"), theme, &s.assets, if (slim - q).abs() < 0.05 { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| {
                    s.proto.set_app_setting(&mut s.client, "audio.nam.slimmableSize", json!(q));
                }));
            }

            section_card(
                "DSP PROCESSING",
                theme,
                col()
                    .w_full()
                    .gap(12.0)
                    .child(setting_toggle_row("set/mc", "Use Multiple CPU Cores", "Process parallel signal-chain branches across worker threads.", multicore, theme, move |s| {
                        s.proto.set_app_setting(&mut s.client, mc_key, json!(!multicore));
                    }))
                    .child(setting_toggle_row("set/fast-nam", "Fast NAM Engine (Fused SIMD)", "Use optimized fused WaveNet/LSTM SIMD kernels for lower CPU usage.", fast_nam, theme, move |s| {
                        s.proto.set_app_setting(&mut s.client, "audio.nam.fusedEngine", json!(!fast_nam));
                    }))
                    .child(row().w_full().center_y().child(text("NAM Oversampling").font(theme.ui_font(12.0, 600.0)).color(theme.text())).child(spacer()).child(os_row))
                    .child(row().w_full().center_y().child(text("Anti-Aliasing Filter").font(theme.ui_font(12.0, 600.0)).color(theme.text())).child(spacer()).child(aa_row))
                    .child(row().w_full().center_y().child(text("NAM Slimmable Quality").font(theme.ui_font(12.0, 600.0)).color(theme.text())).child(spacer()).child(qual_row)),
            )
        }
        _ => {
            let limiter = s.client.ext.setting_bool("audio.dsp.outputLimiterEnabled", false);
            let mono_full = s.client.ext.setting_bool("audio.dsp.monoOutputUnity", false);
            let nam_cal = s.client.ext.setting_bool("audio.nam.autoInputCalibration", true);
            let tail_bars = s.client.ext.setting_f64("audio.presetSwitch.tailBars", 2.0).round() as i32;
            let ceil_db = s.client.ext.setting_f64("audio.dsp.outputProtectionCeilingDbfs", -1.0);
            let iface_dbu = s.client.ext.setting_f64("audio.nam.interfaceCalibrationLevelDbu", 12.0);

            let mut tails_row = row().gap(6.0).center_y();
            for b in 0..=4 {
                let lbl = if b == 0 { "Off".to_string() } else { format!("{b} bar{}", if b == 1 { "" } else { "s" }) };
                tails_row = tails_row.child(skinned_button(&format!("set/tail/{b}"), theme, &s.assets, if tail_bars == b { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(&lbl), None, 24.0, 10.0, false, move |s| {
                    s.proto.set_app_setting(&mut s.client, "audio.presetSwitch.tailBars", json!(b));
                }));
            }

            section_card(
                "LEVELS & SWITCHING",
                theme,
                col()
                    .w_full()
                    .gap(12.0)
                    .child(row().w_full().center_y().child(text("Carry Delay & Reverb Tails").font(theme.ui_font(12.0, 600.0)).color(theme.text())).child(spacer()).child(tails_row))
                    .child(setting_toggle_row("set/lim", "Output Protection Limiter", "Prevent harsh digital clipping at the master output stage.", limiter, theme, move |s| {
                        s.proto.set_app_setting(&mut s.client, "audio.dsp.outputLimiterEnabled", json!(!limiter));
                    }))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(text("Output Protection Ceiling").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                            .child(spacer())
                            .child(skinned_button("set/ceil-dn", theme, &s.assets, ButtonLook::Edged, None, Some("-0.5"), None, 24.0, 10.0, false, move |s| {
                                let v = (ceil_db - 0.5).clamp(-6.0, 0.0);
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.outputProtectionCeilingDbfs", json!(v));
                            }))
                            .child(text(format!("{ceil_db:.1} dBFS")).font(theme.ui_font(11.0, 600.0)).color(theme.text()))
                            .child(skinned_button("set/ceil-up", theme, &s.assets, ButtonLook::Edged, None, Some("+0.5"), None, 24.0, 10.0, false, move |s| {
                                let v = (ceil_db + 0.5).clamp(-6.0, 0.0);
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.outputProtectionCeilingDbfs", json!(v));
                            })),
                    )
                    .child(setting_toggle_row("set/mono-full", "Full Level on Mono Outputs", "Preserve unity level when folding stereo to mono.", mono_full, theme, move |s| {
                        s.proto.set_app_setting(&mut s.client, "audio.dsp.monoOutputUnity", json!(!mono_full));
                    }))
                    .child(setting_toggle_row("set/nam-cal", "NAM Auto Input Calibration", "Automatically align calibrated NAM captures to your audio interface input level.", nam_cal, theme, move |s| {
                        s.proto.set_app_setting(&mut s.client, "audio.nam.autoInputCalibration", json!(!nam_cal));
                    }))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(text("Interface Calibration Level").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                            .child(spacer())
                            .child(skinned_button("set/cal-dn", theme, &s.assets, ButtonLook::Edged, None, Some("-0.5"), None, 24.0, 10.0, false, move |s| {
                                let v = (iface_dbu - 0.5).clamp(0.0, 24.0);
                                s.proto.set_app_setting(&mut s.client, "audio.nam.interfaceCalibrationLevelDbu", json!(v));
                            }))
                            .child(text(format!("{iface_dbu:.1} dBu")).font(theme.ui_font(11.0, 600.0)).color(theme.text()))
                            .child(skinned_button("set/cal-up", theme, &s.assets, ButtonLook::Edged, None, Some("+0.5"), None, 24.0, 10.0, false, move |s| {
                                let v = (iface_dbu + 0.5).clamp(0.0, 24.0);
                                s.proto.set_app_setting(&mut s.client, "audio.nam.interfaceCalibrationLevelDbu", json!(v));
                            })),
                    ),
            )
        }
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .max_w(1080.0)
                .gap(10.0)
                .child(summary_tile("DSP LOAD", format!("{:.1}%", dp.dsp_load_percent), theme.accent()))
                .child(summary_tile("PEAK LOAD", format!("{:.1}%", dp.peak_dsp_load_percent), theme.warning()))
                .child(summary_tile("I/O LATENCY", format!("{lat_ms:.2} ms ({} smp)", dp.total_latency_samples), theme.info_col())),
        )
        .child(row().gap(6.0).child(sub_btn(0, "Diagnostics")).child(sub_btn(1, "Processing")).child(sub_btn(2, "Levels & Switching")))
        .child(sub_body)
}

// ── Tab 3: User Interface (Interface / 21 Canonical Feature Flags) ─────────────

fn build_ui_tab(s: &AppState, theme: &Theme) -> El {
    let sub_btn = |idx: usize, lbl: &'static str| {
        skinned_button(&format!("set/ui/{idx}"), theme, &s.assets, if s.settings_ui_subtab == idx { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| s.settings_ui_subtab = idx)
    };

    let body = if s.settings_ui_subtab == 0 {
        let wheel_adj = s.client.ext.setting_bool("ui.mouseWheelAdjustsControls", true);
        let rune_ui = s.client.ext.setting_bool("ui.runeNativeEditor", true);
        let show_rune_opt = s.client.ext.environment.rune_native_editor || s.client.ext.environment.native_editor;
        let bg_img = s.client.ext.setting_str("ui.visualizerBackground.image", "");

        let mut theme_grid = col().w_full().gap(8.0);
        for chunk in THEMES.chunks(4) {
            let mut r = row().w_full().gap(8.0);
            for tinfo in chunk {
                let active = s.client.theme == tinfo.id;
                let tid = tinfo.id;
                let thumb_rel = format!("images/themes/thumbnails/{tid}.jpg");
                let mut preview = el().w(140.0).h(62.0).fill(argb(tinfo.tokens.bg_primary));
                if let Some(px) = s.assets.image_sized(&thumb_rel, 140.0, 1.5) {
                    preview = preview.pixels_fit(&px, SurfaceFit::Fill);
                }
                r = r.child(
                    col()
                        .key(format!("set/theme/{tid}"))
                        .w(140.0)
                        .radius(8.0)
                        .fill(theme.surface())
                        .border(if active { 2.0 } else { 1.0 }, if active { theme.accent() } else { theme.border() })
                        .clip_rounded(8.0)
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| s.proto.set_theme(&mut s.client, tid))
                        .child(preview)
                        .child(
                            row()
                                .w_full()
                                .px(8.0)
                                .py(4.0)
                                .center_y()
                                .child(text(tinfo.label).font(theme.ui_font(10.5, 600.0)).color(theme.text()))
                                .child(spacer())
                                .child(if active { icon_el(&s.assets, "ui-check", 11.0, theme.accent()) } else { el().size(11.0, 11.0) }),
                        ),
                );
            }
            theme_grid = theme_grid.child(r);
        }

        let d_btn = |lbl: &'static str, mode: DensityMode, wire: &'static str| {
            skinned_button(&format!("set/dens/{lbl}"), theme, &s.assets, if s.client.density == mode { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 26.0, 10.5, false, move |s| {
                s.client.density = mode;
                s.proto.set_app_setting(&mut s.client, "ui.density", json!(wire));
            })
        };

        let layout_inner = col()
            .w_full()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(text("Layout Density").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                    .child(spacer())
                    .child(d_btn("Auto", DensityMode::Auto, "auto"))
                    .child(d_btn("Full", DensityMode::Full, "full"))
                    .child(d_btn("Compact", DensityMode::Compact, "compact")),
            )
            .child(setting_toggle_row("set/wheel", "Mouse wheel adjusts controls", "Allow scrolling over knobs and sliders to adjust parameter values.", wheel_adj, theme, move |s| {
                s.proto.set_app_setting(&mut s.client, "ui.mouseWheelAdjustsControls", json!(!wheel_adj));
            }))
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(text("Effect Panel Background").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                    .child(spacer())
                    .child(skinned_button("set/bg-pick", theme, &s.assets, ButtonLook::Edged, None, Some("Choose Image…"), None, 26.0, 10.5, false, |s| {
                        s.proto.send("browseUiBackgroundImage", json!({}));
                    }))
                    .child(skinned_button("set/bg-clear", theme, &s.assets, ButtonLook::Edged, None, Some("Remove"), None, 26.0, 10.5, bg_img.is_empty(), |s| {
                        s.proto.set_app_setting(&mut s.client, "ui.visualizerBackground.image", json!(null));
                    })),
            );

        let mut stack = col()
            .w_full()
            .gap(12.0)
            .child(section_card("THEME", theme, theme_grid))
            .child(section_card("LAYOUT & CONTROLS", theme, layout_inner));

        if show_rune_opt {
            stack = stack.child(section_card(
                "NATIVE UI (EXPERIMENTAL)",
                theme,
                setting_toggle_row(
                    "set/rune-native-ui",
                    "Use Rust Rune for Nano UI",
                    "When Native (Nano) UI is selected in the Theme menu, launch the experimental Rust + Rune GPU renderer instead of the C++ Nano Q UI. Audio processing remains inside JUCE.",
                    rune_ui,
                    theme,
                    move |s| s.proto.set_app_setting(&mut s.client, "ui.runeNativeEditor", json!(!rune_ui)),
                ),
            ));
        }

        stack
    } else {
        // All 21 canonical features split into Core (11) & Power (10) using `features.<id>.enabled`
        let core_flags: [(&str, &str, &str); 11] = [
            ("features.factoryPresetPacks.enabled", "Factory Preset Packs", "Include built-in factory preset packs in the preset library."),
            ("features.tone3000.enabled", "TONE3000 Browser", "Browse and import neural amp/pedal captures directly from TONE3000."),
            ("features.resourceLibrary.enabled", "Resource Library", "Dedicated Models & IRs library browser."),
            ("features.blendTools.enabled", "NAM Blend Tools", "Create and edit multi-model NAM blends."),
            ("features.riffLibrary.enabled", "Riff Library", "Record, manage, and audition DI guitar riffs."),
            ("features.toneSharing.enabled", "Community Tone Sharing", "Browse, preview, and publish community presets and packs."),
            ("features.jam.enabled", "Jam Panel", "Backing tracks, Scale Guide fretboard, Riff Library, and Practice Tool."),
            ("features.practiceTool.enabled", "Practice Tool", "Slow down, pitch shift, and loop backing audio tracks."),
            ("features.practiceStems.enabled", "6-Stem AI Separation", "Split practice tracks into Guitar, Drums, Bass, Vocals, Piano, and Other stems."),
            ("features.multiRig.enabled", "Multi-Rig Mixer", "Layer and blend multiple complete guitar rigs in parallel."),
            ("features.looper.enabled", "Live Looper", "Docked multi-layer live performance looper with re-amping."),
        ];
        let power_flags: [(&str, &str, &str); 10] = [
            ("features.toneBuilder.enabled", "Tone Builder", "Guided tone creation helpers."),
            ("features.experimentalEffects.enabled", "Experimental Effects", "Show experimental DSP effects in the FX library."),
            ("features.pickupMatch.enabled", "Pickup Match", "Guitar pickup tone matching effect and global stage."),
            ("features.customEffects.enabled", "Custom Effects (WASM)", "Load user WebAssembly DSP effects."),
            ("features.compositeEffects.enabled", "Composite Effects", "Save and reuse multi-node signal-chain subgraphs as single effects."),
            ("features.effectLayouts.enabled", "Custom Effect Layouts", "Enable visual skin layouts and the layout designer."),
            ("features.resourceCleanup.enabled", "Resource Cleanup", "Find and clean up unused or missing model/IR files."),
            ("features.factoryPresetArchives.enabled", "Factory Preset Archives", "Manage factory preset archive loading and effect preset bundling."),
            ("features.debugStateCapture.enabled", "Debug State Capture", "Enable engine state snapshot capture in the footer."),
            ("features.effectsPerformancePads.enabled", "Effects Performance Pads", "Allow toggling individual effects from the Performance Pads view."),
        ];

        let mut core_col = col().w_full().gap(10.0);
        for (k, lbl, hint) in core_flags {
            let on = s.client.ext.setting_bool(k, true);
            core_col = core_col.child(setting_toggle_row(&format!("set/flag/{k}"), lbl, hint, on, theme, move |s| {
                s.proto.set_app_setting(&mut s.client, k, json!(!on));
            }));
        }
        let mut power_col = col().w_full().gap(10.0);
        for (k, lbl, hint) in power_flags {
            let on = s.client.ext.setting_bool(k, false);
            power_col = power_col.child(setting_toggle_row(&format!("set/flag/{k}"), lbl, hint, on, theme, move |s| {
                s.proto.set_app_setting(&mut s.client, k, json!(!on));
            }));
        }

        let mut wrap = col()
            .w_full()
            .gap(12.0)
            .child(section_card("CORE FEATURES", theme, core_col))
            .child(section_card("POWER FEATURES", theme, power_col));

        if s.client.ext.setting_bool("features.factoryPresetArchives.enabled", false) {
            let arch_load = s.client.ext.setting_bool("factoryPresets.archiveLoadingEnabled", true);
            let exp_fx = s.client.ext.setting_bool("factoryPresets.exportIncludesEffectPresets", false);
            wrap = wrap.child(section_card(
                "FACTORY PRESET ARCHIVES",
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(setting_toggle_row("set/arch-load", "Load Factory Preset Archives on Startup", "Automatically load bundled factory preset archives.", arch_load, theme, move |s| {
                        s.proto.set_app_setting(&mut s.client, "factoryPresets.archiveLoadingEnabled", json!(!arch_load));
                    }))
                    .child(setting_toggle_row("set/exp-fx", "Include My Effect Presets in Preset Exports", "Bundle user effect presets when exporting preset archives.", exp_fx, theme, move |s| {
                        s.proto.set_app_setting(&mut s.client, "factoryPresets.exportIncludesEffectPresets", json!(!exp_fx));
                    })),
            ));
        }

        wrap
    };

    col()
        .w_full()
        .gap(12.0)
        .child(row().gap(6.0).child(sub_btn(0, "Interface")).child(sub_btn(1, "Features")))
        .child(body)
}

// ── Tab 4: Collections (Composites, Blends, Effect Layouts, Custom WASM) ───────

fn build_collections_tab(s: &AppState, theme: &Theme) -> El {
    let show_comp = s.client.ext.feature_enabled("compositeEffects");
    let show_blends = s.client.ext.feature_enabled("blendTools");
    let show_layouts = s.client.ext.feature_enabled("effectLayouts");
    let show_wasm = s.client.ext.feature_enabled("customEffects");

    let sub_btn = |idx: usize, lbl: &'static str, count: usize| {
        skinned_button(
            &format!("set/col-sub/{idx}"),
            theme,
            &s.assets,
            if s.settings_col_subtab == idx { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(&format!("{lbl} ({count})")),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                s.settings_col_subtab = idx;
                if idx == 0 {
                    s.proto.send("requestCompositeLibrary", json!({}));
                } else if idx == 2 {
                    s.proto.send("requestLayoutImages", json!({}));
                } else if idx == 3 {
                    s.proto.send("requestCustomEffectLibrary", json!({}));
                }
            },
        )
    };

    let layout_count: usize = s.client.ext.layout_library.by_effect_type.values().map(|v| v.len()).sum();

    let mut sub_tabs = row().w_full().gap(6.0).center_y().wrap();
    if show_comp {
        sub_tabs = sub_tabs.child(sub_btn(0, "Composite Effects", s.client.ext.composites.len()));
    }
    if show_blends {
        sub_tabs = sub_tabs.child(sub_btn(1, "NAM Blends", s.client.ext.blends.len()));
    }
    if show_layouts {
        sub_tabs = sub_tabs.child(sub_btn(2, "Effect Layouts", layout_count));
    }
    if show_wasm {
        sub_tabs = sub_tabs.child(sub_btn(3, "Custom WASM Effects", s.client.ext.custom_effects.len()));
    }
    sub_tabs = sub_tabs
        .child(spacer())
        .child(skinned_button("set/col-lib", theme, &s.assets, ButtonLook::Edged, None, Some("Open Models & IRs Library →"), None, 26.0, 10.5, false, |s| {
            s.page = Page::Tones;
            s.tones_tab = 3;
        }));

    let eff_sub = match s.settings_col_subtab {
        0 if show_comp => 0,
        1 if show_blends => 1,
        2 if show_layouts => 2,
        3 if show_wasm => 3,
        _ => if show_comp { 0 } else if show_blends { 1 } else if show_layouts { 2 } else { 3 },
    };

    let body = match eff_sub {
        0 => {
            let mut list = col().w_full().gap(6.0);
            for comp in &s.client.ext.composites {
                let cid1 = comp.id.clone();
                let cid2 = comp.id.clone();
                let cid3 = comp.id.clone();
                list = list.child(
                    row()
                        .key(format!("col/comp/{}", comp.id))
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.surface())
                        .border(1.0, theme.border())
                        .child(
                            col().grow(1.0).min_w(0.0)
                                .child(text(comp.name.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.text()).truncate())
                                .child(text(format!("{} · {} nodes · {} exposed params", comp.category, comp.node_count, comp.exposed_params.len())).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted())),
                        )
                        .child(skinned_button(&format!("col/cedit/{}", comp.id), theme, &s.assets, ButtonLook::Primary, Some("ui-edit"), Some("Edit"), None, 24.0, 10.0, false, move |s| {
                            s.proto.open_composite_for_edit(&cid1);
                            crate::ui::designers::open_composite_editor_for_active(s, &cid1);
                        }))
                        .child(skinned_button(&format!("col/cclone/{}", comp.id), theme, &s.assets, ButtonLook::Edged, Some("ui-copy"), Some("Clone"), None, 24.0, 10.0, false, move |s| {
                            s.proto.clone_composite(&cid2);
                            s.page = Page::Chain;
                        }))
                        .child(skinned_button(&format!("col/cdel/{}", comp.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, false, move |s| {
                            s.proto.delete_composite_definition(&cid3);
                        })),
                );
            }
            if s.client.ext.composites.is_empty() {
                list = list.child(text("No composite effects saved yet. Combine multiple effects into one reusable block.").font(theme.ui_font(11.5, 400.0)).color(theme.text_muted()));
            }
            section_card(
                "COMPOSITE EFFECTS",
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row()
                            .gap(8.0)
                            .child(skinned_button("col/c-new", theme, &s.assets, ButtonLook::Primary, Some("ui-plus"), Some("New Composite"), None, 26.0, 10.5, false, |s| {
                                s.proto.new_composite("New Composite", "channel");
                                s.page = Page::Chain;
                            }))
                            .child(skinned_button("col/c-from-active", theme, &s.assets, ButtonLook::Edged, Some("ui-save"), Some("Save Active Chain as Composite…"), None, 26.0, 10.5, false, |s| {
                                crate::ui::designers::open_composite_editor_for_active(s, "");
                            })),
                    )
                    .child(list),
            )
        }
        1 => {
            let mut list = col().w_full().gap(6.0);
            for b in &s.client.ext.blends {
                let b_edit = b.clone();
                let bid_del = b.id.clone();
                list = list.child(
                    row()
                        .key(format!("col/bl/{}", b.id))
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.surface())
                        .border(1.0, theme.border())
                        .child(
                            col().grow(1.0).min_w(0.0)
                                .child(text(b.name.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.text()).truncate())
                                .child(text(format!("{} models · mode: {}{}", b.model_mappings.len(), b.mode, if b.factory { " · Factory" } else { "" })).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted())),
                        )
                        .child(skinned_button(&format!("col/bedit/{}", b.id), theme, &s.assets, ButtonLook::Primary, Some("ui-edit"), Some("Edit"), None, 24.0, 10.0, false, move |s| {
                            s.blend_editor_name = rune::TextEdit::new(&b_edit.name);
                            s.blend_editor_draft = b_edit.clone();
                            s.blend_editor_open = true;
                        }))
                        .child(if !b.factory {
                            skinned_button(&format!("col/bdel/{}", b.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, false, move |s| {
                                s.proto.delete_blend_definition(&bid_del);
                            })
                        } else {
                            el()
                        }),
                );
            }
            if s.client.ext.blends.is_empty() {
                list = list.child(text("No NAM blends created yet. Blend multiple NAM captures across gain or tone settings.").font(theme.ui_font(11.5, 400.0)).color(theme.text_muted()));
            }
            section_card(
                "NAM BLENDS",
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row().gap(8.0).child(skinned_button("col/b-new", theme, &s.assets, ButtonLook::Primary, Some("ui-plus"), Some("New NAM Blend"), None, 26.0, 10.5, false, |s| {
                            s.blend_editor_draft = crate::model_ext::BlendDefinition {
                                id: format!("blend-{}", s.client.ext.blends.len() + 1),
                                name: "New NAM Blend".to_string(),
                                mode: "interpolate".to_string(),
                                axis: "params".to_string(),
                                factory: false,
                                model_mappings: Vec::new(),
                            };
                            s.blend_editor_name = rune::TextEdit::new("New NAM Blend");
                            s.blend_editor_open = true;
                        })),
                    )
                    .child(list),
            )
        }
        2 => {
            let mut list = col().w_full().gap(6.0);
            for (lk, entries) in &s.client.ext.layout_library.by_effect_type {
                for entry in entries {
                    let et = entry.layout.effect_type.clone();
                    let bid = entry.layout.blend_id.clone();
                    let lid = entry.layout.layout_id.clone();
                    let lid_del = lid.clone();
                    let et_del = et.clone();
                    let nm = entry.layout.name.clone();
                    let is_fac = entry.is_factory;
                    list = list.child(
                        row()
                            .key(format!("col/lay/{lk}/{lid}"))
                            .w_full()
                            .px(10.0)
                            .py(8.0)
                            .gap(8.0)
                            .center_y()
                            .radius(8.0)
                            .fill(theme.surface())
                            .border(1.0, theme.border())
                            .child(
                                col().grow(1.0).min_w(0.0)
                                    .child(text(nm.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.text()).truncate())
                                    .child(text(format!("{} · {:.0}×{:.0} · {}", lk, entry.layout.width, entry.layout.height, if is_fac { "Factory" } else { "User" })).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted()).truncate()),
                            )
                            .child(skinned_button(&format!("col/ledit/{lk}/{lid}"), theme, &s.assets, ButtonLook::Edged, Some("ui-edit"), Some(if is_fac { "Clone & Edit" } else { "Edit" }), None, 24.0, 10.0, false, move |s| {
                                crate::ui::designers::open_layout_designer_for(s, &et, &bid, &lid, &nm);
                            }))
                            .child(if !is_fac {
                                skinned_button(&format!("col/ldel/{lk}/{lid_del}"), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, false, move |s| {
                                    s.proto.delete_effect_layout(&et_del, &lid_del);
                                })
                            } else {
                                el()
                            }),
                    );
                }
            }
            section_card(
                "EFFECT LAYOUTS",
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row()
                            .gap(8.0)
                            .child(skinned_button("col/l-new", theme, &s.assets, ButtonLook::Primary, Some("ui-plus"), Some("Design New Layout…"), None, 26.0, 10.5, false, |s| {
                                let (et, bid, nm) = s
                                    .client
                                    .active_preset
                                    .as_ref()
                                    .and_then(|p| p.graph.find_node(&s.selected_node_id))
                                    .map(|n| (n.node_type.clone(), n.config.get("blendId").cloned().unwrap_or_default(), format!("{} Layout", s.client.node_display_name(n))))
                                    .unwrap_or_else(|| (crate::model::GUID_PARAMETRIC_EQ.to_string(), String::new(), "Custom Layout".to_string()));
                                crate::ui::designers::open_layout_designer_for(s, &et, &bid, "", &nm);
                            }))
                            .child(skinned_button("col/l-imp", theme, &s.assets, ButtonLook::Edged, Some("ui-folder"), Some("Import Layout…"), None, 26.0, 10.5, false, |s| {
                                s.proto.import_effect_layout("import-col-layout");
                            })),
                    )
                    .child(list),
            )
        }
        _ => {
            let mut list = col().w_full().gap(6.0);
            for ce in &s.client.ext.custom_effects {
                let id_del = ce.id.clone();
                list = list.child(
                    row()
                        .key(format!("col/wasm/{}", ce.id))
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.surface())
                        .border(1.0, theme.border())
                        .child(
                            col().grow(1.0).min_w(0.0)
                                .child(text(ce.name.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.text()).truncate())
                                .child(text(format!("{} · {}", ce.category, ce.description)).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted()).truncate()),
                        )
                        .child(skinned_button(&format!("col/wdel/{}", ce.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, false, move |s| {
                            s.proto.delete_custom_effect_entry(&id_del);
                        })),
                );
            }
            if s.client.ext.custom_effects.is_empty() {
                list = list.child(text("No custom WASM effects saved yet. Load a .wasm module in a Custom Effect node to save it here.").font(theme.ui_font(11.5, 400.0)).color(theme.text_muted()));
            }
            section_card("CUSTOM WASM EFFECTS", theme, list)
        }
    };

    col().w_full().gap(12.0).child(sub_tabs).child(body)
}

// ── Tab 5: Help ────────────────────────────────────────────────────────────────

fn build_help_tab(s: &AppState, theme: &Theme) -> El {
    let info = &s.client.ext.app_info;
    let link_row = |key: &str, title: &str, url: &'static str| {
        row()
            .key(key)
            .w_full()
            .h(34.0)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .fill(theme.surface())
            .hover_fill(theme.elevated())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| s.proto.open_url(url))
            .child(text(title).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
            .child(spacer())
            .child(text("Open ↗").font(theme.ui_font(10.5, 600.0)).color(theme.accent()))
    };

    col()
        .w_full()
        .gap(12.0)
        .child(section_card(
            "ABOUT",
            theme,
            col()
                .w_full()
                .gap(4.0)
                .child(text(format!("Soundshed Guitar {} ({} · {})", info.version, info.os, info.cpu)).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                .child(text("Interface: Native editor (Experimental Rust + Rune GPU)").font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary())),
        ))
        .child(section_card(
            "HELP & RESOURCES",
            theme,
            col()
                .w_full()
                .gap(6.0)
                .child(link_row("help/site", "Soundshed Guitar Website", "https://guitar.soundshed.com"))
                .child(link_row("help/docs", "User Guide & Documentation", "https://github.com/webprofusion/soundshed-guitar"))
                .child(link_row("help/t3k", "TONE3000 Neural Capture Community", "https://www.tone3000.com"))
                .child(link_row("help/issues", "Report an Issue on GitHub", "https://github.com/webprofusion/soundshed-guitar/issues")),
        ))
        .child(section_card(
            "KEYBOARD SHORTCUTS",
            theme,
            col()
                .w_full()
                .gap(4.0)
                .child(text("Ctrl+Z / Ctrl+Shift+Z — Undo / Redo signal chain edit").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Ctrl+ / Ctrl- / Ctrl+0 — UI Zoom In / Out / Reset").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Esc — Close active modal, flyout, or popover").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Double-click knob/fader — Reset to default value (Shift+drag for fine tune)").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Right-click effect card — Bypass / Move / Replace / Remove").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Right-click + edge dot — Split into parallel branch").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary())),
        ))
}

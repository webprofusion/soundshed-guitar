#![allow(dead_code)]

use crate::app_state::{AppState, DropdownItem};
use crate::model::{DensityMode, Page};
use crate::theme::{THEMES, Theme, argb, set_alpha};
use crate::ui::widgets::{
    ButtonLook, dropdown, h_slider, icon_el, pill_tab, segmented, skinned_button, toggle_switch,
};
use rune::{
    Color, Cursor, El, LineCap, Path, ScrollSpec, Shape, SurfaceFit, canvas, col, el, row, spacer,
    text, text_input,
};
use serde_json::json;

/// Complete 6-tab WebView Settings Panel (`settings-panel.html`):
/// 0 = General, 1 = Audio & MIDI, 2 = DSP Performance, 3 = User Interface, 4 = Collections, 5 = Help.
pub fn build_settings_page(s: &AppState, theme: &Theme) -> El {
    // The WebView's left rail (`.equipment-tab-btn`): full-width rows, the open one ringed.
    let tab = |idx: usize, label: &'static str| {
        let active = s.settings_tab == idx;
        row()
            .key(format!("set/tab/{idx}"))
            .role("tab")
            .focusable(true)
            .w_full()
            .h(36.0)
            .px(12.0)
            .center_y()
            .radius(8.0)
            .fill(if active { theme.button_bg() } else { Color::TRANSPARENT })
            .border(if active { 2.0 } else { 1.0 }, if active { theme.accent() } else { Color::TRANSPARENT })
            .hover_fill(theme.button_bg())
            .cursor(Cursor::Pointer)
            .child(text(label).font(theme.ui_font(12.5, 600.0)).color(theme.text()))
            .on_press(move |s: &mut AppState| {
                let prev = s.settings_tab;
                s.settings_tab = idx;
                if idx == 1 && s.client.ext.environment.audio_device_settings {
                    s.proto.audio_device_action("getState", json!({}));
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": true }));
                } else if prev == 1 && idx != 1 && s.client.ext.environment.audio_device_settings {
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                }
                if idx == 4 {
                    s.proto.get_collection_usage();
                }
            })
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

    let mut tabs_row = col()
        .w(220.0)
        .gap(4.0)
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
        .px(24.0)
        .pt(18.0)
        .pb(12.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("Settings").font(theme.title_font(19.0)).color(theme.text()))
                .child(spacer())
                .child(skinned_button("set/close", theme, &s.assets, ButtonLook::Edged, Some("ui-close"), Some("Close"), None, 28.0, 11.5, false, |s| {
                    if s.settings_tab == 1 && s.client.ext.environment.audio_device_settings {
                        s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                    }
                    s.page = s.page_before_settings;
                })),
        )
        .child(update_banner)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(14.0)
                .child(col().h_full().pt(26.0).child(tabs_row))
                .child(col().grow(1.0).min_w(0.0).h_full().min_h(0.0).pt(20.0).scroll(ScrollSpec::default()).child(body)),
        )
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
            "SOFTWARE UPDATES",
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
                            s.client.set_toast("Checking for updates…".to_string());
                        })),
                )
                .child(setting_toggle_row(
                    "set/auto-upd",
                    "Check for updates on startup",
                    "Automatically check for new Soundshed Guitar releases when launching.",
                    auto_upd,
                    theme,
                    move |s| {
                        s.proto.set_app_setting(&mut s.client, "app.updateCheckEnabled", json!(!auto_upd));
                        // Turning it on checks now, as the web UI does.
                        if !auto_upd && !s.client.ext.app_info.update_checking && !s.client.ext.app_info.update_checked {
                            s.client.ext.app_info.update_checking = true;
                            s.proto.send("checkForUpdates", json!({ "force": false }));
                        }
                    },
                )),
        ))
        .child(if s.client.ext.feature_enabled("tone3000") {
            section_card(
                "TONE3000",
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
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(skinned_button("set/t3k-ref", theme, &s.assets, ButtonLook::Edged, Some("ui-refresh"), Some("Refresh"), None, 28.0, 10.5, false, |s| {
                                        s.proto.refresh_tone3000_oauth();
                                    }))
                                    .child(skinned_button("set/t3k-out", theme, &s.assets, ButtonLook::Edged, None, Some("Disconnect"), None, 28.0, 11.0, false, |s| {
                                        s.proto.send("disconnectTone3000OAuth", json!({}));
                                    }))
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
            "LIBRARY & STORAGE",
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
                ))
                .child(el().w_full().h(1.0).fill(theme.border()))
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(text("Riff Library Storage Folder").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                        .child(
                            text(if s.client.ext.riffs.storage_path.is_empty() {
                                "Default Soundshed data directory".to_string()
                            } else {
                                format!("Current: {}", s.client.ext.riffs.storage_path)
                            })
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.text_muted())
                            .truncate(),
                        )
                        .child(
                            row()
                                .w_full()
                                .gap(6.0)
                                .center_y()
                                .child(
                                    row()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .h(28.0)
                                        .px(8.0)
                                        .center_y()
                                        .radius(6.0)
                                        .fill(theme.input())
                                        .border(1.0, theme.border())
                                        .child(
                                            text_input(&s.riff_library_path_edit, theme.ui_font(11.0, 500.0))
                                                .label("Enter custom Riff Library folder path…")
                                                .color(theme.text())
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .on_edit(|s: &mut AppState| &mut s.riff_library_path_edit)
                                                .on_submit(|s: &mut AppState, _tx| {
                                                    let p = s.riff_library_path_edit.text.trim().to_string();
                                                    s.proto.set_riff_library_path(&p);
                                                    s.client.set_toast("Updated Riff Library folder".to_string());
                                                }),
                                        ),
                                )
                                .child(skinned_button("set/riff-path-save", theme, &s.assets, ButtonLook::Primary, None, Some("Save Path"), None, 28.0, 10.5, false, |s| {
                                    let p = s.riff_library_path_edit.text.trim().to_string();
                                    s.proto.set_riff_library_path(&p);
                                    s.client.set_toast("Updated Riff Library folder".to_string());
                                }))
                                .child(skinned_button("set/riff-path-ref", theme, &s.assets, ButtonLook::Edged, None, Some("Refresh"), None, 28.0, 10.5, false, |s| {
                                    s.proto.send("getRiffLibrary", json!({}));
                                })),
                        ),
                ),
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

        // One alert at a time, the most important first (WebView settings/audioDevice.ts audioDeviceAlert).
        if ad.known || !s.client.ext.audio_device_error.is_empty() {
            if let Some((msg, action)) = crate::model_ext::audio_device_alert(ad, &s.client.ext.audio_device_error) {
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
                    .child(text(msg).font(theme.ui_font(11.0, 600.0)).color(tint).grow(1.0).min_w(0.0));
                if let Some((label, request)) = action {
                    alert = alert.child(skinned_button("set/ad-alert", theme, &s.assets, ButtonLook::Edged, None, Some(label), None, 24.0, 10.0, false, move |s| {
                        s.proto.audio_device_action(request, json!({}));
                    }));
                }
                dev_card = dev_card.child(alert);
            }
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
                        .child(text("AUDIO DRIVER").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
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
                                    s.proto.audio_device_action("setDeviceType", json!({ "deviceType": dt_c }));
                                }
                            },
                        )),
                );
            }

            // Output / Linked Device shared overlay dropdown + Test Tone
            let cur_out = ad.output_device.clone();
            let cur_out_lbl = if cur_out.is_empty() {
                "(None — choose device)".to_string()
            } else {
                cur_out.clone()
            };
            let dev_kind = if ad.separate_io { "output" } else { "linked" };
            let out_label = if ad.separate_io { "OUTPUT DEVICE" } else { "AUDIO DEVICE" };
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
                    .child(text(out_label).font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                    .child(if out_items.is_empty() {
                        text("(No output devices)").font(theme.ui_font(11.0, 400.0)).color(theme.text_muted())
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
                                    s.proto.audio_device_action("setDevice", json!({ "kind": dev_kind, "name": dn }));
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
                        Some("Test Tone"),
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
                    "No input".to_string()
                } else {
                    cur_in.clone()
                };
                let in_devs = ad.input_devices.clone();
                let mut in_items = vec![DropdownItem::new("No input", cur_in.is_empty())];
                for d in &in_devs {
                    in_items.push(DropdownItem::new(d.clone(), *d == cur_in));
                }
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text("INPUT DEVICE").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                        .child(dropdown(
                            "set/ad-in-dd",
                            s,
                            theme,
                            &cur_in_lbl,
                            Some(320.0),
                            28.0,
                            in_items,
                            move |s, i| {
                                let name = if i == 0 { String::new() } else { in_devs.get(i - 1).cloned().unwrap_or_default() };
                                s.proto.audio_device_action("setDevice", json!({ "kind": "input", "name": name }));
                            },
                        )),
                );
            }

            // Input Channels shared overlay dropdown + Live Input Level Meter
            if !ad.input_channels.is_empty() {
                let active_idx = ad.input_channels.iter().position(|c| c.active);
                let cur_ch = active_idx.map(|i| ad.input_channels[i].name.as_str()).unwrap_or("None");
                let inch_items: Vec<DropdownItem> = ad
                    .input_channels
                    .iter()
                    .map(|c| DropdownItem::new(c.name.clone(), c.active).disabled(ad.input_channels.len() <= 1))
                    .collect();
                let lv_norm = ((ad.input_level_db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
                let lv_col = if ad.input_level_db > -0.5 { theme.error() } else if ad.input_level_db > -6.0 { theme.warning() } else { theme.success() };
                dev_card = dev_card.child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text("INPUT CHANNELS").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                        .child(dropdown(
                            "set/ad-inch-dd",
                            s,
                            theme,
                            cur_ch,
                            Some(220.0),
                            26.0,
                            inch_items,
                            move |s, ci| {
                                s.proto.audio_device_action("setInputChannels", json!({ "group": ci as i32 }));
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

            // Output Channels shared overlay dropdown
            if !ad.output_channels.is_empty() {
                let active_out_idx = ad.output_channels.iter().position(|c| c.active);
                let cur_out_ch = active_out_idx.map(|i| ad.output_channels[i].name.as_str()).unwrap_or("None");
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
                        .child(text("OUTPUT CHANNELS").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
                        .child(dropdown(
                            "set/ad-outch-dd",
                            s,
                            theme,
                            cur_out_ch,
                            Some(220.0),
                            26.0,
                            outch_items,
                            move |s, ci| {
                                s.proto.audio_device_action("setOutputChannels", json!({ "group": ci as i32 }));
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
                        .child(text("SAMPLE RATE").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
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
                                    s.proto.audio_device_action("setSampleRate", json!({ "sampleRate": sr }));
                                }
                            },
                        )),
                );
                if !ad.sample_rate_hint.is_empty() {
                    sr_col = sr_col.child(text(ad.sample_rate_hint.as_str()).font(theme.ui_font(9.5, 400.0)).color(theme.text_muted()).pl(138.0));
                }
                dev_card = dev_card.child(sr_col);
            }

            if !ad.buffer_sizes.is_empty() {
                let sr_cur = ad.sample_rate.max(48000.0);
                let bss = ad.buffer_sizes.clone();
                let cur_ms = (ad.buffer_size as f64 / sr_cur) * 1000.0;
                let bs_lbl = format!("{} samples ({cur_ms:.1} ms)", ad.buffer_size);
                let bs_items: Vec<DropdownItem> = bss
                    .iter()
                    .map(|&bs| {
                        let ms = (bs as f64 / sr_cur) * 1000.0;
                        DropdownItem::new(format!("{bs} samples ({ms:.1} ms)"), ad.buffer_size == bs)
                            .disabled(bss.len() <= 1)
                    })
                    .collect();
                let mut bs_col = col().w_full().gap(3.0).child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text("BUFFER SIZE").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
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
                                    s.proto.audio_device_action("setBufferSize", json!({ "bufferSize": bs }));
                                }
                            },
                        )),
                );
                if !ad.buffer_size_hint.is_empty() {
                    bs_col = bs_col.child(text(ad.buffer_size_hint.as_str()).font(theme.ui_font(9.5, 400.0)).color(theme.text_muted()).pl(138.0));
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
                let mut mo_ids = vec![String::new()];
                let mut mo_items = vec![DropdownItem::new("None", ad.midi_output.is_empty())];
                for mo in &ad.midi_outputs {
                    mo_ids.push(mo.identifier.clone());
                    mo_items.push(DropdownItem::new(mo.name.clone(), ad.midi_output == mo.identifier));
                }
                let mo_row = row()
                    .w_full()
                    .pt(6.0)
                    .gap(8.0)
                    .center_y()
                    .child(text("MIDI OUTPUT").font(theme.ui_font(10.0, 700.0)).color(theme.text_muted()).w(130.0))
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
                                s.proto.audio_device_action("setMidiOutput", json!({ "identifier": id }));
                            }
                        },
                    ));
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
                .child(text(format!("Sample Rate: {:.0} Hz · Block Size: {} samples · Mode: {}", s.levels().sample_rate.max(48000.0), s.dsp_perf().block_size.max(512), s.client.ext.input_mode.effective_mode)).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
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
                    .child(text(s.client.ext.signal_test_result.as_str()).font(theme.ui_font(11.0, 600.0)).color(if s.client.ext.signal_test_passed { theme.success() } else { theme.error() })),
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
    let dp = s.dsp_perf();
    let lat_ms = if dp.sample_rate > 0.0 {
        (dp.total_latency_samples as f64 / dp.sample_rate) * 1000.0
    } else {
        0.0
    };

    let sub_btn = |idx: usize, lbl: &'static str| {
        pill_tab(&format!("set/perf/{idx}"), theme, lbl, s.settings_perf_subtab == idx, move |s: &mut AppState| s.settings_perf_subtab = idx)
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
            let pw = s.dynamic_widths.get("set_dsp_plot").copied().unwrap_or(760.0).max(280.0);
            let ph = 92.0_f32;
            let max_hist = dp.load_history.iter().copied().fold(0.0_f32, f32::max);
            let y_max = 100.0_f32.max((max_hist * 1.15).ceil());
            let mut sh = Shape::new().view_box(pw, ph);
            for pct in [25.0_f32, 50.0, 75.0] {
                if pct < y_max {
                    let y = ph * (1.0 - pct / y_max);
                    sh = sh.line([0.0, y], [pw, y], 1.0, LineCap::Butt, theme.plot_grid());
                }
            }
            if y_max > 100.0 {
                let y100 = ph * (1.0 - 100.0 / y_max);
                sh = sh.line([0.0, y100], [pw, y100], 1.0, LineCap::Butt, set_alpha(theme.error(), 0.7));
            }
            if dp.load_history.len() >= 2 {
                let mut p = Path::new();
                let mut area = Vec::with_capacity(dp.load_history.len() + 2);
                let n = dp.load_history.len();
                area.push([0.0, ph]);
                for (i, &pct) in dp.load_history.iter().enumerate() {
                    let x = (i as f32 / (n - 1) as f32) * pw;
                    let y = ph * (1.0 - (pct / y_max).clamp(0.0, 1.0));
                    area.push([x, y]);
                    if i == 0 { p = p.move_to([x, y]); } else { p = p.line_to([x, y]); }
                }
                area.push([pw, ph]);
                sh = sh.fill(area, set_alpha(theme.accent(), 0.18));
                sh = sh.stroke_path(&p, 2.0, LineCap::Round, theme.accent());
            }

            let sr = dp.sample_rate.max(s.levels().sample_rate).max(48000.0);
            let rt_us = dp.real_time_us.max(1.0);
            let total_clips: u32 = dp.clip_counts.values().copied().sum();
            let mut table = col().w_full().gap(4.0).child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(2.0)
                    .gap(6.0)
                    .child(text("NODE").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).grow(1.0))
                    .child(text("CH").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).w(30.0))
                    .child(text("PEAK / 10S").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).w(118.0))
                    .child(text("TIME").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).w(62.0))
                    .child(text("%").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).w(44.0))
                    .child(text("LATENCY").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).w(96.0))
                    .child(text("CLIPS").font(theme.ui_font(9.0, 700.0)).color(theme.text_muted()).w(56.0)),
            );

            let make_perf_row = |label: String, ch: &str, peak_db: f64, peak10_db: Option<f64>, us: f64, lat: i32, clips: u32| {
                let pct = (us / rt_us) * 100.0;
                let lat_node_ms = (lat as f64 / sr) * 1000.0;
                let pk_txt = if peak_db <= -119.0 {
                    "—".to_string()
                } else if let Some(p10) = peak10_db.filter(|v| *v > -119.0) {
                    format!("{peak_db:.1} ({p10:.1})")
                } else {
                    format!("{peak_db:.1} dBFS")
                };
                row()
                    .w_full()
                    .h(28.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.surface())
                    .child(text(label).font(theme.ui_font(11.0, 600.0)).color(theme.text()).grow(1.0).truncate())
                    .child(text(ch).font(theme.ui_font(9.5, 700.0)).color(theme.text_muted()).w(30.0))
                    .child(text(pk_txt).font(theme.ui_font(10.0, 600.0)).color(if peak_db > -0.5 { theme.error() } else { theme.text_secondary() }).w(118.0))
                    .child(text(format!("{us:.0} µs")).font(theme.ui_font(10.0, 600.0)).color(theme.accent()).w(62.0))
                    .child(text(format!("{pct:.1}%")).font(theme.ui_font(10.0, 600.0)).color(if pct > 25.0 { theme.warning() } else { theme.text_secondary() }).w(44.0))
                    .child(text(if lat > 0 { format!("{lat} ({lat_node_ms:.1}ms)") } else { "0 smp".to_string() }).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()).w(96.0))
                    .child(if clips > 0 {
                        row().w(56.0).gap(4.0).center_y()
                            .child(el().size(7.0, 7.0).radius(4.0).fill(theme.error()))
                            .child(text(format!("{clips}")).font(theme.ui_font(10.0, 700.0)).color(theme.error()))
                    } else {
                        text("—").font(theme.ui_font(10.0, 500.0)).color(theme.text_muted()).w(56.0)
                    })
            };

            let ch_badge = |mode: Option<&str>| -> &'static str {
                match mode.unwrap_or("follow") {
                    "mono" => "M",
                    "monoLeft" | "monoL" => "ML",
                    "monoRight" | "monoR" => "MR",
                    "stereo" => "ST",
                    _ => "F",
                }
            };

            // Kahn topological sort helper for preset graph nodes + split-branch tagging
            fn topo_nodes(preset: &crate::model::Preset) -> Vec<(&crate::model::GraphNode, String)> {
                let mut in_deg: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
                let mut adj: std::collections::HashMap<&str, Vec<&str>> = std::collections::HashMap::new();
                for n in &preset.graph.nodes {
                    in_deg.insert(n.id.as_str(), 0);
                }
                for e in &preset.graph.edges {
                    adj.entry(e.from.as_str()).or_default().push(e.to.as_str());
                    if let Some(d) = in_deg.get_mut(e.to.as_str()) {
                        *d += 1;
                    }
                }
                let mut q: std::collections::VecDeque<&str> = std::collections::VecDeque::new();
                if in_deg.contains_key(crate::model::INPUT_NODE_ID) {
                    q.push_back(crate::model::INPUT_NODE_ID);
                }
                for n in &preset.graph.nodes {
                    if in_deg.get(n.id.as_str()).copied().unwrap_or(0) == 0 && n.id != crate::model::INPUT_NODE_ID {
                        q.push_back(n.id.as_str());
                    }
                }
                let mut branch_lbl: std::collections::HashMap<&str, String> = std::collections::HashMap::new();
                let mut ordered = Vec::new();
                let mut visited = std::collections::HashSet::new();
                while let Some(u) = q.pop_front() {
                    if !visited.insert(u) {
                        continue;
                    }
                    if let Some(n) = preset.graph.find_node(u) {
                        if u != crate::model::INPUT_NODE_ID && u != crate::model::OUTPUT_NODE_ID {
                            ordered.push((n, branch_lbl.get(u).cloned().unwrap_or_default()));
                        }
                    }
                    if let Some(outs) = adj.get(u) {
                        let parent_b = branch_lbl.get(u).cloned().unwrap_or_default();
                        let split = outs.len() > 1;
                        for (oi, &v) in outs.iter().enumerate() {
                            if split {
                                branch_lbl.entry(v).or_insert_with(|| format!("Branch {}", (b'A' + (oi as u8).min(25)) as char));
                            } else if !parent_b.is_empty() && in_deg.get(v).copied().unwrap_or(0) <= 1 {
                                branch_lbl.entry(v).or_insert_with(|| parent_b.clone());
                            }
                            if let Some(d) = in_deg.get_mut(v) {
                                *d = d.saturating_sub(1);
                                if *d == 0 {
                                    q.push_back(v);
                                }
                            }
                        }
                    }
                }
                for n in &preset.graph.nodes {
                    if !visited.contains(n.id.as_str()) && n.id != crate::model::INPUT_NODE_ID && n.id != crate::model::OUTPUT_NODE_ID {
                        ordered.push((n, String::new()));
                    }
                }
                ordered
            }

            if !dp.sld_roster.is_empty() {
                let mut branch_by_node: std::collections::HashMap<String, String> = std::collections::HashMap::new();
                if let Some(preset) = &s.client.active_preset {
                    for (n, br) in topo_nodes(preset) {
                        if !br.is_empty() {
                            branch_by_node.insert(n.id.clone(), br);
                        }
                    }
                }
                for (scope, preset_id, node_id) in &dp.sld_roster {
                    let owner = if scope == "pre" || scope == "post" { scope.as_str() } else { preset_id.as_str() };
                    let scoped = format!("{owner}::{node_id}");
                    let us = dp.node_times_us.get(&scoped).or_else(|| dp.node_times_us.get(node_id)).copied().unwrap_or(0.0);
                    let lat = dp.node_latency_samples.get(&scoped).or_else(|| dp.node_latency_samples.get(node_id)).copied().unwrap_or(0);
                    let clips = dp.clip_counts.get(&scoped).or_else(|| dp.clip_counts.get(node_id)).copied().unwrap_or(0);
                    let lvl = s.levels().nodes.get(&scoped).or_else(|| s.levels().nodes.get(node_id)).copied().unwrap_or_default();
                    let pk10 = dp.node_peak_10s.get(&scoped).map(|(p, _)| *p);
                    let (label, ch) = if scope == "pre" {
                        (format!("Global Pre · {node_id}"), "M")
                    } else if scope == "post" {
                        (format!("Global Post · {node_id}"), "ST")
                    } else if let Some(preset) = s.client.active_preset.as_ref().filter(|p| p.id == *preset_id) {
                        let node_opt = preset.graph.find_node(node_id);
                        let base = node_opt.map(|n| s.client.node_display_name(n)).unwrap_or_else(|| node_id.clone());
                        let br = branch_by_node.get(node_id).map(|b| format!(" [{b}]")).unwrap_or_default();
                        let ch_m = ch_badge(node_opt.and_then(|n| n.config.get("channelMode").map(|s| s.as_str())));
                        (format!("{base}{br}"), ch_m)
                    } else {
                        let pname = s.client.preset_list.iter().find(|p| p.id == *preset_id).map(|p| p.name.as_str()).unwrap_or(preset_id.as_str());
                        (format!("[{pname}] {node_id}"), "ST")
                    };
                    table = table.child(make_perf_row(label, ch, lvl.peak_db, pk10, us, lat, clips));
                }
            } else {
                let pre_us = dp.node_times_us.get("globalPre").or_else(|| dp.node_times_us.get("global::pre")).copied().unwrap_or(0.0);
                let pre_lat = dp.node_latency_samples.get("globalPre").or_else(|| dp.node_latency_samples.get("global::pre")).copied().unwrap_or(0);
                let post_us = dp.node_times_us.get("globalPost").or_else(|| dp.node_times_us.get("global::post")).copied().unwrap_or(0.0);
                let post_lat = dp.node_latency_samples.get("globalPost").or_else(|| dp.node_latency_samples.get("global::post")).copied().unwrap_or(0);
                if pre_us > 0.0 || pre_lat > 0 {
                    table = table.child(make_perf_row("Global Pre (Gate / Transpose / Pickup)".to_string(), "M", s.levels().input.peak_db, Some(dp.input_raw_peak_10s), pre_us, pre_lat, 0));
                }
                if let Some(preset) = &s.client.active_preset {
                    for (node, br) in topo_nodes(preset) {
                        let scoped = format!("{}::{}", preset.id, node.id);
                        let us = dp.node_times_us.get(&scoped).or_else(|| dp.node_times_us.get(&node.id)).copied().unwrap_or(0.0);
                        let lat = dp.node_latency_samples.get(&scoped).or_else(|| dp.node_latency_samples.get(&node.id)).copied().unwrap_or(0);
                        let clips = dp.clip_counts.get(&scoped).or_else(|| dp.clip_counts.get(&node.id)).copied().unwrap_or(0);
                        let lvl = s.levels().nodes.get(&scoped).or_else(|| s.levels().nodes.get(&node.id)).copied().unwrap_or_default();
                        let pk10 = dp.node_peak_10s.get(&scoped).map(|(p, _)| *p);
                        let base = s.client.node_display_name(node);
                        let lbl = if br.is_empty() { base } else { format!("{base} [{br}]") };
                        let ch_m = ch_badge(node.config.get("channelMode").map(|s| s.as_str()));
                        table = table.child(make_perf_row(lbl, ch_m, lvl.peak_db, pk10, us, lat, clips));
                    }
                }
                if s.client.ext.mixer.active_preset_ids.len() > 1 {
                    for pid in &s.client.ext.mixer.active_preset_ids {
                        let rname = s.client.preset_list.iter().find(|p| p.id == *pid).map(|p| p.name.clone()).unwrap_or_else(|| pid.clone());
                        let rig_us: f64 = dp.node_times_us.iter().filter(|(k, _)| k.starts_with(&format!("{pid}::"))).map(|(_, v)| *v).sum();
                        let rig_lat: i32 = dp.node_latency_samples.iter().filter(|(k, _)| k.starts_with(&format!("{pid}::"))).map(|(_, v)| *v).sum();
                        table = table.child(make_perf_row(format!("Multi-Rig · {rname}"), "ST", -120.0, None, rig_us, rig_lat, 0));
                    }
                }
                if post_us > 0.0 || post_lat > 0 {
                    table = table.child(make_perf_row("Global Post (EQ / Doubler / Limiter)".to_string(), "ST", s.levels().output.peak_db, None, post_us, post_lat, 0));
                }
            }

            // Visual DSP real-time budget bar (responsive width)
            let budget_w = s.dynamic_widths.get("set_dsp_budget").copied().unwrap_or(720.0).max(160.0);
            let budget_frac = (dp.dsp_load_percent / 100.0).clamp(0.0, 1.0) as f32;
            let budget_col = if dp.dsp_load_percent > 80.0 {
                theme.error()
            } else if dp.dsp_load_percent > 50.0 {
                theme.warning()
            } else {
                theme.success()
            };
            let rt_label = if dp.real_time_us > 0.0 {
                format!("{:.0} µs / {:.0} µs real-time budget ({:.1}%)", dp.total_processing_us, dp.real_time_us, dp.dsp_load_percent)
            } else {
                format!("{:.1}% DSP load", dp.dsp_load_percent)
            };

            let designed_pk = s.client.active_preset.as_ref().and_then(|p| p.designed_peak_input_dbfs);
            let in_headroom = (-s.levels().input.peak_db).clamp(0.0, 120.0);
            let out_headroom = (-s.levels().output.peak_db).clamp(0.0, 120.0);
            let in_clipped = s.levels().input.clipped || dp.clip_counts.get("__input__").copied().unwrap_or(0) > 0;
            let out_clipped = s.levels().output.clipped || dp.clip_counts.get("__output__").copied().unwrap_or(0) > 0;
            let sig_diag = row()
                .w_full()
                .gap(10.0)
                .wrap()
                .center_y()
                .child(
                    row().gap(4.0).center_y()
                        .child(el().size(7.0, 7.0).radius(4.0).fill(if in_clipped { theme.error() } else { theme.success() }))
                        .child(text(format!("In: {:.1} dBFS (HR {in_headroom:.1} dB · RMS {:.1})", s.levels().input.peak_db, s.levels().input.rms_db)).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary())),
                )
                .child(
                    row().gap(4.0).center_y()
                        .child(el().size(7.0, 7.0).radius(4.0).fill(if out_clipped { theme.error() } else { theme.success() }))
                        .child(text(format!("Out: {:.1} dBFS (HR {out_headroom:.1} dB)", s.levels().output.peak_db)).font(theme.ui_font(10.5, 600.0)).color(theme.text_secondary())),
                )
                .child(text(format!("10s Raw In Peak: {:.1} dBFS", dp.input_raw_peak_10s)).font(theme.ui_font(10.5, 600.0)).color(theme.text_muted()))
                .child(if let Some(dpk) = designed_pk {
                    text(format!("Preset Target In: {dpk:.1} dBFS")).font(theme.ui_font(10.5, 600.0)).color(theme.accent())
                } else {
                    el()
                })
                .child(text(format!("Total Clips: {total_clips}")).font(theme.ui_font(10.5, 700.0)).color(if total_clips > 0 { theme.error() } else { theme.success() }));

            section_card(
                "LIVE DSP DIAGNOSTICS",
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        col()
                            .w_full()
                            .gap(4.0)
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .child(text("REAL-TIME BUDGET").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.text_muted()))
                                    .child(spacer())
                                    .child(text(rt_label).font(theme.ui_font(10.5, 600.0)).color(budget_col)),
                            )
                            .child(
                                el().w_full()
                                    .h(10.0)
                                    .radius(5.0)
                                    .fill(theme.input())
                                    .on_layout(|s: &mut AppState, r| {
                                        if (s.dynamic_widths.get("set_dsp_budget").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                                            s.dynamic_widths.insert("set_dsp_budget".to_string(), r[2]);
                                        }
                                    })
                                    .child(el().w(budget_w * budget_frac).h(10.0).radius(5.0).fill(budget_col)),
                            ),
                    )
                    .child(sig_diag)
                    .child(
                        el().w_full()
                            .h(ph)
                            .radius(6.0)
                            .fill(theme.input())
                            .on_layout(|s: &mut AppState, r| {
                                if (s.dynamic_widths.get("set_dsp_plot").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                                    s.dynamic_widths.insert("set_dsp_plot".to_string(), r[2]);
                                }
                            })
                            .child(canvas(sh).w_full().h(ph))
                            .child(
                                el().absolute(6.0, 3.0)
                                    .child(text(format!("0 – {y_max:.0}%")).font(theme.ui_font(9.0, 600.0)).color(theme.text_muted())),
                            ),
                    )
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
            let mut qual_row = row().gap(8.0).center_y();
            qual_row = qual_row
                .child(h_slider("set/slim-slider", theme, 160.0, slim.clamp(0.0, 1.0) as f32, 1.0, |s, n| {
                    let v = ((n as f64) * 100.0).round() / 100.0;
                    s.proto.set_app_setting(&mut s.client, "audio.nam.slimmableSize", json!(v));
                }))
                .child(text(format!("{:.0}%", slim * 100.0)).font(theme.ui_font(11.0, 600.0)).color(theme.text()).w(38.0));
            for (q, lbl) in [(0.25, "25%"), (0.5, "50%"), (0.75, "75%"), (1.0, "100%")] {
                qual_row = qual_row.child(skinned_button(&format!("set/slim/{lbl}"), theme, &s.assets, if (slim - q).abs() < 0.03 { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(lbl), None, 24.0, 10.0, false, move |s| {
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
            let nominal_db = s.client.ext.setting_f64("audio.dsp.nominalOperatingLevelDbfs", -18.0);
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
                            .child(skinned_button("set/ceil-dn5", theme, &s.assets, ButtonLook::Edged, None, Some("-0.5"), None, 24.0, 10.0, false, move |s| {
                                let v = ((ceil_db - 0.5).clamp(-6.0, 0.0) * 10.0).round() / 10.0;
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.outputProtectionCeilingDbfs", json!(v));
                            }))
                            .child(skinned_button("set/ceil-dn1", theme, &s.assets, ButtonLook::Edged, None, Some("-0.1"), None, 24.0, 10.0, false, move |s| {
                                let v = ((ceil_db - 0.1).clamp(-6.0, 0.0) * 10.0).round() / 10.0;
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.outputProtectionCeilingDbfs", json!(v));
                            }))
                            .child(text(format!("{ceil_db:.1} dBFS")).font(theme.ui_font(11.0, 600.0)).color(theme.text()).w(62.0))
                            .child(skinned_button("set/ceil-up1", theme, &s.assets, ButtonLook::Edged, None, Some("+0.1"), None, 24.0, 10.0, false, move |s| {
                                let v = ((ceil_db + 0.1).clamp(-6.0, 0.0) * 10.0).round() / 10.0;
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.outputProtectionCeilingDbfs", json!(v));
                            }))
                            .child(skinned_button("set/ceil-up5", theme, &s.assets, ButtonLook::Edged, None, Some("+0.5"), None, 24.0, 10.0, false, move |s| {
                                let v = ((ceil_db + 0.5).clamp(-6.0, 0.0) * 10.0).round() / 10.0;
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.outputProtectionCeilingDbfs", json!(v));
                            })),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                col().grow(1.0).min_w(0.0).gap(2.0)
                                    .child(text("Nominal Operating Level").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                                    .child(text("Internal reference target for input levelling and preset calibration (default -18 dBFS).").font(theme.ui_font(10.0, 400.0)).color(theme.text_muted())),
                            )
                            .child(skinned_button("set/nom-dn", theme, &s.assets, ButtonLook::Edged, None, Some("-1"), None, 24.0, 10.0, false, move |s| {
                                let v = (nominal_db - 1.0).clamp(-24.0, -6.0).round();
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.nominalOperatingLevelDbfs", json!(v));
                            }))
                            .child(text(format!("{nominal_db:.0} dBFS")).font(theme.ui_font(11.0, 600.0)).color(theme.text()).w(58.0))
                            .child(skinned_button("set/nom-up", theme, &s.assets, ButtonLook::Edged, None, Some("+1"), None, 24.0, 10.0, false, move |s| {
                                let v = (nominal_db + 1.0).clamp(-24.0, -6.0).round();
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.nominalOperatingLevelDbfs", json!(v));
                            }))
                            .child(skinned_button("set/nom-18", theme, &s.assets, if (nominal_db + 18.0).abs() < 0.5 { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("-18"), None, 24.0, 10.0, false, |s| {
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.nominalOperatingLevelDbfs", json!(-18.0));
                            }))
                            .child(skinned_button("set/nom-12", theme, &s.assets, if (nominal_db + 12.0).abs() < 0.5 { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("-12"), None, 24.0, 10.0, false, |s| {
                                s.proto.set_app_setting(&mut s.client, "audio.dsp.nominalOperatingLevelDbfs", json!(-12.0));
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
        pill_tab(&format!("set/ui/{idx}"), theme, lbl, s.settings_ui_subtab == idx, move |s: &mut AppState| s.settings_ui_subtab = idx)
    };

    let body = if s.settings_ui_subtab == 0 {
        let wheel_adj = s.client.ext.setting_bool("ui.mouseWheelAdjustsControls", true);
        let native_ui = s.client.ext.setting_bool("ui.nativeEditor", false);
        // Unset means off, as the host reads it (PluginProcessorAdapter::wantsRuneNativeEditor).
        let rune_ui = s.client.ext.setting_bool("ui.runeNativeEditor", false);
        let show_native_opt = s.client.ext.environment.native_editor;
        let show_rune_opt = s.client.ext.environment.rune_native_editor;
        let bg_img = if !s.client.ext.visualizer_bg_image.is_empty() {
            s.client.ext.visualizer_bg_image.clone()
        } else {
            s.client.ext.setting_str("ui.visualizerBackground.image", "").to_string()
        };
        let bg_fade = s.client.ext.visualizer_bg_fade.clamp(0.0, 0.9);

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

        let dens_idx = match s.client.density {
            DensityMode::Auto => 0,
            DensityMode::Full => 1,
            DensityMode::Compact => 2,
        };

        let layout_inner = col()
            .w_full()
            .gap(10.0)
            .child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(text("Layout Density").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                            .child(spacer())
                            .child(segmented(
                                "set/dens",
                                theme,
                                &["Auto".to_string(), "Full".to_string(), "Compact".to_string()],
                                Some(dens_idx),
                                28.0,
                                |s, idx| {
                                    let (mode, wire) = match idx {
                                        1 => (DensityMode::Full, "full"),
                                        2 => (DensityMode::Compact, "compact"),
                                        _ => (DensityMode::Auto, "auto"),
                                    };
                                    s.client.density = mode;
                                    s.proto.set_app_setting(&mut s.client, "ui.density", json!(wire));
                                },
                            )),
                    )
                    .child(
                        text("Auto adapts the interface to the available window size. Choose Compact or Full only to override it.")
                            .font(theme.ui_font(10.0, 400.0))
                            .color(theme.text_muted())
                            .w_full()
                            .wrap(),
                    ),
            )
            .child({
                let zoom_stops: &[f32] = &[0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];
                let cur_z = s.client.zoom;
                let cur_z_lbl = format!("{:.0}%", cur_z * 100.0);
                let z_items: Vec<DropdownItem> = zoom_stops
                    .iter()
                    .map(|&z| DropdownItem::new(format!("{:.0}%", z * 100.0), (cur_z - z).abs() < 0.02))
                    .collect();
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        col().grow(1.0).min_w(0.0).gap(2.0)
                            .child(text("UI Zoom").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                            .child(text("Scale the interface size (also Ctrl+/Ctrl-/Ctrl+0).").font(theme.ui_font(10.0, 400.0)).color(theme.text_muted())),
                    )
                    .child(dropdown(
                        "set/ui-zoom",
                        s,
                        theme,
                        &cur_z_lbl,
                        Some(104.0),
                        28.0,
                        z_items,
                        move |s, i| {
                            if let Some(&z) = zoom_stops.get(i) {
                                s.proto.set_ui_zoom(&mut s.client, z);
                            }
                        },
                    ))
            })
            .child(setting_toggle_row("set/wheel", "Mouse wheel adjusts controls", "Allow scrolling over knobs and sliders to adjust parameter values.", wheel_adj, theme, move |s| {
                s.proto.set_app_setting(&mut s.client, "ui.mouseWheelAdjustsControls", json!(!wheel_adj));
            }))
            .child(
                col()
                    .w_full()
                    .gap(8.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(text("Effect Panel Background").font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                            .child(if !bg_img.is_empty() {
                                if let Some(px) = s.assets.ui_background_image(
                                    &bg_img,
                                    &s.client.ext.app_info.data_folder,
                                    &s.proto,
                                    96.0,
                                ) {
                                    el().size(48.0, 26.0).radius(4.0).border(1.0, theme.border()).clip_rounded(4.0).pixels_fit(&px, SurfaceFit::Fill)
                                } else {
                                    text("Custom image set").font(theme.ui_font(10.0, 500.0)).color(theme.accent())
                                }
                            } else {
                                el()
                            })
                            .child(spacer())
                            .child(skinned_button("set/bg-pick", theme, &s.assets, ButtonLook::Edged, None, Some("Choose Image…"), None, 26.0, 10.5, false, |s| {
                                s.proto.send("browseUiBackgroundImage", json!({}));
                            }))
                            .child(skinned_button("set/bg-clear", theme, &s.assets, ButtonLook::Edged, None, Some("Remove"), None, 26.0, 10.5, bg_img.is_empty(), |s| {
                                s.proto.clear_ui_background_image(&mut s.client);
                            })),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(10.0)
                            .child(text("Background Fade").font(theme.ui_font(11.0, 500.0)).color(theme.text_secondary()))
                            .child(spacer())
                            .child(if bg_img.is_empty() {
                                h_slider("set/bg-fade", theme, 160.0, (bg_fade / 0.9).clamp(0.0, 1.0) as f32, 0.30 / 0.9, |_, _| {})
                                    .opacity(0.4)
                            } else {
                                h_slider("set/bg-fade", theme, 160.0, (bg_fade / 0.9).clamp(0.0, 1.0) as f32, 0.30 / 0.9, |s, n| {
                                    // Whole percent 0-90, the scale the WebView and Nano Q share.
                                    let pct = (n as f64 * 90.0).round().clamp(0.0, 90.0);
                                    s.client.ext.visualizer_bg_fade = pct / 100.0;
                                    s.proto.set_app_setting(&mut s.client, "ui.visualizerBackground.fade", json!(pct as i64));
                                })
                            })
                            .child(text(format!("{:.0}%", bg_fade * 100.0)).font(theme.ui_font(10.5, 600.0)).color(theme.text()).w(36.0)),
                    ),
            );

        let mut stack = col()
            .w_full()
            .gap(12.0)
            .child(section_card("THEME", theme, theme_grid))
            .child(section_card("LAYOUT & CONTROLS", theme, layout_inner));

        if show_native_opt || show_rune_opt {
            let mut native_col = col().w_full().gap(10.0);
            if show_native_opt {
                native_col = native_col.child(setting_toggle_row(
                    "set/native-ui",
                    "Use Native (Nano) Editor",
                    "Switch between the lightweight Native GPU editor and the WebView editor.",
                    native_ui,
                    theme,
                    move |s| s.proto.set_app_setting(&mut s.client, "ui.nativeEditor", json!(!native_ui)),
                ));
            }
            if show_rune_opt {
                native_col = native_col.child(setting_toggle_row(
                    "set/rune-native-ui",
                    "Use Rust Rune for Nano UI",
                    "When Native (Nano) UI is selected, launch the Rust + Rune GPU renderer instead of the C++ Nano Q UI. Audio processing remains inside JUCE.",
                    rune_ui,
                    theme,
                    move |s| s.proto.set_app_setting(&mut s.client, "ui.runeNativeEditor", json!(!rune_ui)),
                ));
            }
            stack = stack.child(section_card("NATIVE UI", theme, native_col));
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
        let blends_on = s.client.ext.feature_enabled("blendTools");
        for (k, lbl, hint) in core_flags {
            // What the app actually does with the flag, including the Advanced Options fallback.
            let fid = k.trim_start_matches("features.").trim_end_matches(".enabled");
            let on = s.client.ext.feature_enabled(fid);
            let eff_hint = if fid == "resourceLibrary" && blends_on {
                "Dedicated Models & IRs library browser (required while NAM Blend Tools is enabled)."
            } else {
                hint
            };
            core_col = core_col.child(setting_toggle_row(&format!("set/flag/{k}"), lbl, eff_hint, on, theme, move |s| {
                let next = !on;
                if fid == "resourceLibrary" && !next && s.client.ext.feature_enabled("blendTools") {
                    s.proto.set_app_setting(&mut s.client, "features.blendTools.enabled", json!(false));
                }
                if fid == "blendTools" && next && !s.client.ext.feature_enabled("resourceLibrary") {
                    s.proto.set_app_setting(&mut s.client, "features.resourceLibrary.enabled", json!(true));
                }
                s.proto.set_app_setting(&mut s.client, k, json!(next));
            }));
        }
        let mut power_col = col().w_full().gap(10.0);
        for (k, lbl, hint) in power_flags {
            // What the app actually does with the flag, including the Advanced Options fallback.
            let on = s.client.ext.feature_enabled(k.trim_start_matches("features.").trim_end_matches(".enabled"));
            power_col = power_col.child(setting_toggle_row(&format!("set/flag/{k}"), lbl, hint, on, theme, move |s| {
                s.proto.set_app_setting(&mut s.client, k, json!(!on));
            }));
        }

        let mut wrap = col()
            .w_full()
            .gap(12.0)
            .child(section_card("CORE FEATURES", theme, core_col))
            .child(section_card("POWER FEATURES", theme, power_col));

        if s.client.ext.feature_enabled("factoryPresetArchives") {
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

    let col_q = s.settings_col_search.text.trim().to_lowercase();
    let tools_bar = row()
        .w_full()
        .max_w(1080.0)
        .gap(8.0)
        .center_y()
        .wrap()
        .child(
            row()
                .w(240.0)
                .h(26.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(
                    text_input(&s.settings_col_search, theme.ui_font(11.0, 500.0))
                        .label("Filter collections")
                        .placeholder("Filter collections…", theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.settings_col_search),
                ),
        )
        .child(spacer())
        .child(skinned_button("set/col-usage", theme, &s.assets, ButtonLook::Edged, Some("ui-refresh"), Some("Check Usage"), None, 26.0, 10.5, false, |s| {
            s.proto.get_collection_usage();
        }))
        .child(skinned_button("set/col-namz", theme, &s.assets, if s.settings_col_namz_open { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-folder"), Some("Import .namz Blend…"), None, 26.0, 10.5, false, |s| {
            s.settings_col_namz_open = !s.settings_col_namz_open;
        }))
        .child(skinned_button("set/col-arc", theme, &s.assets, ButtonLook::Edged, Some("ui-folder"), Some("Import Preset Archive…"), None, 26.0, 10.5, false, |s| {
            s.proto.import_preset_archive();
        }))
        .child(if s.client.ext.feature_enabled("resourceCleanup") {
            skinned_button("set/col-cleanup", theme, &s.assets, ButtonLook::Edged, Some("ui-trash"), Some("Remove Unused Resources…"), None, 26.0, 10.5, false, |s| {
                s.ask_cleanup_unused_resources();
            })
        } else {
            el()
        });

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
                if !col_q.is_empty() && !comp.name.to_lowercase().contains(&col_q) && !comp.category.to_lowercase().contains(&col_q) {
                    continue;
                }
                let cid1 = comp.id.clone();
                let cid2 = comp.id.clone();
                let cid3 = comp.id.clone();
                let usage_badge = s.client.ext.collection_usage.get(&format!("composite:{}", comp.id));
                let in_use = usage_badge.is_some_and(|(u, _, _)| *u);
                let in_use_cnt = usage_badge.map(|(_, c, _)| *c).unwrap_or(0);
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
                        .child(if in_use {
                            el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint())
                                .child(text(format!("In use ({in_use_cnt})")).font(theme.ui_font(9.0, 700.0)).color(theme.accent()))
                        } else {
                            el()
                        })
                        .child(skinned_button(&format!("col/cedit/{}", comp.id), theme, &s.assets, ButtonLook::Primary, Some("ui-edit"), Some("Edit"), None, 24.0, 10.0, false, move |s| {
                            s.pending_composite_edit_id = Some(cid1.clone());
                            s.proto.open_composite_for_edit(&cid1);
                            s.page = Page::Chain;
                        }))
                        .child(skinned_button(&format!("col/cclone/{}", comp.id), theme, &s.assets, ButtonLook::Edged, Some("ui-copy"), Some("Clone"), None, 24.0, 10.0, false, move |s| {
                            s.proto.clone_composite(&cid2);
                            s.page = Page::Chain;
                        }))
                        .child({
                            let cname = comp.name.clone();
                            skinned_button(&format!("col/cdel/{}", comp.id), theme, &s.assets, ButtonLook::Danger, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, in_use, move |s| {
                                s.ask_confirm(
                                    "Delete Composite Effect?",
                                    format!("Delete composite \"{cname}\"? This cannot be undone."),
                                    "Delete",
                                    crate::app_state::ConfirmAction::DeleteComposite(cid3.clone()),
                                );
                            })
                        }),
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
                if !col_q.is_empty() && !b.name.to_lowercase().contains(&col_q) {
                    continue;
                }
                let b_edit = b.clone();
                let bid_del = b.id.clone();
                let usage_badge = s.client.ext.collection_usage.get(&format!("blend:{}", b.id));
                let in_use = usage_badge.is_some_and(|(u, _, _)| *u);
                let in_use_cnt = usage_badge.map(|(_, c, _)| *c).unwrap_or(0);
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
                        .child(if in_use {
                            el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint())
                                .child(text(format!("In use ({in_use_cnt})")).font(theme.ui_font(9.0, 700.0)).color(theme.accent()))
                        } else {
                            el()
                        })
                        .child(skinned_button(&format!("col/bedit/{}", b.id), theme, &s.assets, ButtonLook::Primary, Some("ui-edit"), Some("Edit"), None, 24.0, 10.0, false, move |s| {
                            s.blend_editor_name = crate::text_field::TextEdit::new(&b_edit.name);
                            s.blend_editor_draft = b_edit.clone();
                            s.blend_editor_open = true;
                        }))
                        .child(if !b.factory {
                            let bname = b.name.clone();
                            skinned_button(&format!("col/bdel/{}", b.id), theme, &s.assets, ButtonLook::Danger, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, in_use, move |s| {
                                s.ask_confirm(
                                    "Delete NAM Blend?",
                                    format!("Delete NAM blend \"{bname}\"? This cannot be undone."),
                                    "Delete",
                                    crate::app_state::ConfirmAction::DeleteBlend(bid_del.clone()),
                                );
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
                            let ts = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis())
                                .unwrap_or(1);
                            s.blend_editor_draft = crate::model_ext::BlendDefinition {
                                id: format!("blend-{ts}"),
                                name: "New NAM Blend".to_string(),
                                mode: "interpolate".to_string(),
                                axis: "params".to_string(),
                                ..Default::default()
                            };
                            s.blend_editor_name = crate::text_field::TextEdit::new("New NAM Blend");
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
                    if !col_q.is_empty() && !entry.layout.name.to_lowercase().contains(&col_q) && !lk.to_lowercase().contains(&col_q) {
                        continue;
                    }
                    let et = entry.layout.effect_type.clone();
                    let bid = entry.layout.blend_id.clone();
                    let lid = entry.layout.layout_id.clone();
                    let lid_del = lid.clone();
                    let et_del = et.clone();
                    let nm = entry.layout.name.clone();
                    let is_fac = entry.is_factory;
                    let usage_badge = s.client.ext.collection_usage.get(&format!("layout:{lid}"));
                    let in_use = usage_badge.is_some_and(|(u, _, _)| *u);
                    let in_use_cnt = usage_badge.map(|(_, c, _)| *c).unwrap_or(0);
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
                            .child(if in_use {
                                el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint())
                                    .child(text(format!("In use ({in_use_cnt})")).font(theme.ui_font(9.0, 700.0)).color(theme.accent()))
                            } else {
                                el()
                            })
                            .child(skinned_button(&format!("col/ledit/{lk}/{lid}"), theme, &s.assets, ButtonLook::Edged, Some("ui-edit"), Some(if is_fac { "Clone & Edit" } else { "Edit" }), None, 24.0, 10.0, false, move |s| {
                                crate::ui::designers::open_layout_designer_for(s, &et, &bid, &lid, &nm);
                            }))
                            .child(if !is_fac {
                                let bid_del = entry.layout.blend_id.clone();
                                let nm_del = entry.layout.name.clone();
                                skinned_button(&format!("col/ldel/{lk}/{lid_del}"), theme, &s.assets, ButtonLook::Danger, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, in_use, move |s| {
                                    s.ask_confirm(
                                        "Delete Layout?",
                                        format!("Delete custom layout \"{nm_del}\"? This cannot be undone."),
                                        "Delete",
                                        crate::app_state::ConfirmAction::DeleteLayout(et_del.clone(), lid_del.clone(), bid_del.clone()),
                                    );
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
                if !col_q.is_empty() && !ce.name.to_lowercase().contains(&col_q) && !ce.category.to_lowercase().contains(&col_q) {
                    continue;
                }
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
                        .child({
                            let cname = ce.name.clone();
                            skinned_button(&format!("col/wdel/{}", ce.id), theme, &s.assets, ButtonLook::Unsaved, Some("ui-trash"), None, Some(24.0), 24.0, 10.0, false, move |s| {
                                s.ask_confirm(
                                    "Delete Custom WASM Effect?",
                                    format!("Delete custom effect \"{cname}\"? This cannot be undone."),
                                    "Delete",
                                    crate::app_state::ConfirmAction::DeleteCustomEffect(id_del.clone()),
                                );
                            })
                        }),
                );
            }
            if s.client.ext.custom_effects.is_empty() {
                list = list.child(text("No custom WASM effects saved yet. Load a .wasm module in a Custom Effect node to save it here.").font(theme.ui_font(11.5, 400.0)).color(theme.text_muted()));
            }
            section_card("CUSTOM WASM EFFECTS", theme, list)
        }
    };

    let namz_bar = if s.settings_col_namz_open {
        row()
            .w_full()
            .max_w(1080.0)
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.accent())
            .child(text(".NAMZ FILE").font(theme.ui_font(9.5, 700.0)).color(theme.accent()))
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.settings_col_namz_path, theme.ui_font(11.0, 500.0))
                            .label("Path to .namz blend archive (or drop .namz onto window)")
                            .placeholder("Paste path to .namz file (or drop .namz onto window)…", theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.settings_col_namz_path)
                            .on_submit(|s: &mut AppState, _tx| {
                                let p = s.settings_col_namz_path.text.trim().trim_matches('"').to_string();
                                if !p.is_empty() {
                                    s.import_blend_archive_path(&p);
                                    s.settings_col_namz_open = false;
                                }
                            }),
                    ),
            )
            .child(skinned_button("set/col-namz-go", theme, &s.assets, ButtonLook::Primary, None, Some("Import"), None, 26.0, 10.5, s.settings_col_namz_path.text.trim().is_empty(), |s| {
                let p = s.settings_col_namz_path.text.trim().trim_matches('"').to_string();
                if !p.is_empty() {
                    s.import_blend_archive_path(&p);
                    s.settings_col_namz_open = false;
                }
            }))
    } else {
        el()
    };

    col().w_full().gap(12.0).child(sub_tabs).child(tools_bar).child(namz_bar).child(body)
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
    let guide_card = |title: &str, body: &str| {
        // Zero basis + grow: two equal columns whose body text wraps at the card width
        // (sized by its one-line width, the text spilled past the card).
        col()
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .padding(10.0)
            .gap(4.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(text(title).font(theme.ui_font(11.5, 700.0)).color(theme.accent()))
            .child(text(body).font(theme.ui_font(10.5, 400.0)).color(theme.text_secondary()).w_full().wrap())
    };

    col()
        .w_full()
        .gap(12.0)
        .child(section_card(
            "ABOUT",
            theme,
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(4.0)
                        .child(text(format!("Soundshed Guitar {} ({} · {})", info.version, info.os, info.cpu)).font(theme.ui_font(12.0, 600.0)).color(theme.text()))
                        .child(text("Interface: Native GPU editor (Rust + Rune)").font(theme.ui_font(11.0, 400.0)).color(theme.text_secondary())),
                )
                .child(skinned_button("help/data-dir", theme, &s.assets, ButtonLook::Edged, Some("ui-folder"), Some("Open Data Folder"), None, 26.0, 10.5, false, |s| {
                    s.proto.send("openDataFolder", json!({}));
                }))
                .child(skinned_button("help/upd", theme, &s.assets, ButtonLook::Edged, None, Some("Check for Updates"), None, 26.0, 10.5, info.update_checking, |s| {
                    s.client.ext.app_info.update_checking = true;
                    s.proto.send("checkForUpdates", json!({ "force": true }));
                    s.client.set_toast("Checking for updates…".to_string());
                })),
        ))
        .child({
            let mut topics_col = col().w_full().gap(8.0);
            for pair in s.assets.shared.help_topics.chunks(2) {
                let mut r = row().w_full().gap(8.0);
                for topic in pair {
                    let mut card = guide_card(&topic.title, &topic.body);
                    if !topic.link_url.is_empty() {
                        let url = topic.link_url.clone();
                        let lbl = if topic.link_label.is_empty() {
                            topic.link_url.clone()
                        } else {
                            format!("Open {}", topic.link_label)
                        };
                        card = card.child(row().child(skinned_button(
                            &format!("help/topic-link/{}", topic.id),
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-external"),
                            Some(&lbl),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| s.proto.open_url(&url),
                        )));
                    }
                    r = r.child(card);
                }
                topics_col = topics_col.child(r);
            }
            section_card("HELP TOPICS", theme, topics_col)
        })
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
                .child(text("Ctrl+K — Open Command Palette (jump to presets, effects, tools, themes)").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Ctrl+S / Ctrl+O / Ctrl+, — Save Preset / Preset Chooser / Settings").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Ctrl+Z / Ctrl+Shift+Z — Undo / Redo signal chain edit (zero-dropout diff)").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Space — Bypass/Enable selected effect · Delete — Remove selected effect · F2 — Rename").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Ctrl+ / Ctrl- / Ctrl+0 — UI Zoom In / Out / Reset · Esc — Close modal or Settings").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Double-click knob/fader — Reset to default · Shift+drag — Fine-tune · Right-click — MIDI Learn").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary()))
                .child(text("Right-click effect card — Bypass / Move / Replace / Remove · Right-click + dot — Parallel branch").font(theme.ui_font(11.5, 500.0)).color(theme.text_secondary())),
        ))
}

use crate::app_config;
use crate::app_state::{AppState, DropdownItem};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model::{DensityMode, Page};
use crate::theme::{Theme, set_alpha};
use crate::ui::fit_row::{fit_row, icon_or_narrow, narrow_icon};
use crate::ui::side_menu::tab_strip;
use crate::ui::widgets::{ButtonLook, dropdown, h_slider, pill_tab, skinned_button, toggle_switch};
use crate::ui_shared;
use rune::{
    Color, Cursor, El, LineCap, Path, ScrollSpec, Shape, SurfaceFit, canvas, col, el, row, spacer, text, text_input,
};
use serde_json::json;

/// Complete 6-tab WebView Settings Panel (`settings-panel.html`):
/// 0 = General, 1 = Audio & MIDI, 2 = DSP Performance, 3 = User Interface, 4 = Collections, 5 = Help.
pub fn build_settings_page(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::SettingsTab;
    // The WebView's left rail (`.equipment-tab-btn`): full-width rows, the open one ringed.
    let above = !s.is_wide();
    let narrow = s.is_narrow();
    let tab = |t: SettingsTab, label: &'static str| {
        let active = s.settings_tab == t;
        let tab = row()
            .key(format!("set/tab/{}", t.as_usize()))
            .role("tab")
            .focusable(true)
            .h(36.0)
            .px(12.0)
            .center_y()
            .radius(8.0)
            .fill(if active { theme.tab_bg() } else { Color::TRANSPARENT })
            .border(
                if active { 2.0 } else { 1.0 },
                if active { theme.accent() } else { Color::TRANSPARENT },
            )
            .hover_fill(theme.tab_bg())
            .cursor(Cursor::Pointer)
            .child(text(label).font(theme.ui_font(12.5, 600.0)).color(theme.text()))
            .on_press(move |s: &mut AppState| {
                let prev = s.settings_tab;
                s.settings_tab = t;

                if t == SettingsTab::AudioMidi && s.client.ext.environment.audio_device_settings {
                    s.proto.audio_device_action("getState", json!({}));
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": true }));
                } else if prev == SettingsTab::AudioMidi
                    && t != SettingsTab::AudioMidi
                    && s.client.ext.environment.audio_device_settings
                {
                    s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                }

                if t == SettingsTab::Collections {
                    s.proto.get_collection_usage();
                }
            });

        if above { tab } else { tab.w_full() }
    };

    let show_col_tab = s.client.ext.are_advanced_library_features_enabled();
    let eff_tab = if s.settings_tab == SettingsTab::Collections && !show_col_tab {
        SettingsTab::General
    } else {
        s.settings_tab
    };

    let body = match eff_tab {
        SettingsTab::General => build_general_tab(s, theme),
        SettingsTab::AudioMidi => build_audio_midi_tab(s, theme),
        SettingsTab::DspPerf => build_dsp_performance_tab(s, theme),
        SettingsTab::Ui => build_ui_tab(s, theme),
        SettingsTab::Collections => build_collections_tab(s, theme),
        SettingsTab::Help => build_help_tab(s, theme),
    };

    let mut tabs = vec![
        tab(SettingsTab::General, tr("common.general")),
        tab(SettingsTab::AudioMidi, tr("settings.audioMidi")),
        tab(SettingsTab::DspPerf, tr("settings.dspPerformance")),
        tab(SettingsTab::Ui, tr("settings.userInterface")),
    ];

    if show_col_tab {
        tabs.push(tab(SettingsTab::Collections, tr("settings.collections")));
    }

    tabs.push(tab(SettingsTab::Help, tr("settings.help")));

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
            .child(
                text(tr_args("settings.soundshedGuitarVIsAvailable", &[("ver", &ver)]))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.accent()),
            )
            .child(spacer())
            .child(skinned_button(
                "set/upd-notes",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("settings.releaseNotes")),
                None,
                24.0,
                10.0,
                false,
                |s| {
                    s.update_modal_open = true;
                },
            ))
            .child(skinned_button(
                "set/upd-dl",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-share"),
                Some(tr("common.download")),
                None,
                24.0,
                10.0,
                url.is_empty(),
                move |s| {
                    s.proto.open_url(&url);
                },
            ))
    } else {
        el()
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .px(if narrow { 10.0 } else { 24.0 })
        .pt(if above { 8.0 } else { 18.0 })
        .pb(12.0)
        .gap(if above { 8.0 } else { 14.0 })
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("common.settings"))
                        .font(theme.title_font(19.0))
                        .color(theme.text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "set/close",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-close"),
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.5,
                    false,
                    |s| {
                        if s.settings_tab == SettingsTab::AudioMidi && s.client.ext.environment.audio_device_settings {
                            s.proto.audio_device_action("watchLevels", json!({ "enabled": false }));
                        }

                        s.page = s.page_before_settings;
                    },
                )),
        )
        .child(update_banner)
        .children(above.then(|| {
            tab_strip(
                "set/tabs",
                format!("set/tab/{}", eff_tab.as_usize()),
                std::mem::take(&mut tabs),
            )
        }))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(14.0)
                .children((!above).then(|| col().h_full().pt(26.0).child(col().w(220.0).gap(4.0).children(tabs))))
                .child(
                    col()
                        .key(format!("set/scroll/{}", eff_tab.as_usize()))
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .pt(if above { 0.0 } else { 20.0 })
                        .scroll(ScrollSpec::default())
                        .child(body),
                ),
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
        .child(
            text(title)
                .font(theme.ui_font(10.5, 700.0).tracking(0.8))
                .color(theme.text_muted()),
        )
        .child(inner)
}

fn setting_toggle_row<F>(key: &str, label: &str, hint: &str, checked: bool, theme: &Theme, on_toggle: F) -> El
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
                .child(
                    text(hint)
                        .font(theme.ui_font(10.0, 400.0))
                        .color(theme.text_muted())
                        .wrap()
                        .w_full(),
                ),
        )
        .child(toggle_switch(key, theme, checked, true, on_toggle))
}

// ── Tab 0: General ─────────────────────────────────────────────────────────────

fn build_general_tab(s: &AppState, theme: &Theme) -> El {
    let info = &s.client.ext.app_info;
    let oauth = &s.client.ext.t3k_oauth;
    let auto_upd = s.client.ext.setting_bool(
        app_config::APP_UPDATE_CHECK_ENABLED,
        app_config::APP_UPDATE_CHECK_ENABLED_DEFAULT,
    );
    let active_idx = s.client.ext.setting_bool(
        app_config::RESOURCES_FOLDER_BROWSER_ACTIVE_INDEXING,
        app_config::RESOURCES_FOLDER_BROWSER_ACTIVE_INDEXING_DEFAULT,
    );

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("common.general"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .child(section_card(
            tr_upper("settings.softwareUpdates"),
            theme,
            col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .child(
                            text(tr_args(
                                "settings.soundshedGuitar",
                                &[("version", &info.version), ("info", &info.os), ("cpu", &info.cpu)],
                            ))
                            .font(theme.ui_font(12.0, 600.0))
                            .color(theme.text())
                            .w(0.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                        )
                        .child(skinned_button(
                            "set/check-upd",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(if info.update_checking {
                                tr("settings.checking")
                            } else {
                                tr("settings.checkForUpdates")
                            }),
                            None,
                            26.0,
                            10.5,
                            info.update_checking,
                            |s| {
                                s.client.ext.app_info.update_checking = true;
                                s.proto.check_for_updates(true);
                                s.client.set_toast(tr("settings.checkingForUpdates").to_string());
                            },
                        )),
                )
                .child(setting_toggle_row(
                    "set/auto-upd",
                    tr("settings.checkForUpdatesOnStartup"),
                    tr("settings.automaticallyCheckForNewSoundshed"),
                    auto_upd,
                    theme,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::APP_UPDATE_CHECK_ENABLED, json!(!auto_upd));

                        // Turning it on checks now (non-forced, so avoid sticking `update_checking`
                        // if the engine throttles or skips a background check).
                        if !auto_upd && !s.client.ext.app_info.update_checking && !s.client.ext.app_info.update_checked
                        {
                            s.proto.check_for_updates(false);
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
                                    .w(0.0)
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text(if oauth.status == "connected" {
                                            tr_args("settings.connectedAs", &[("username", &oauth.username)])
                                        } else if oauth.status == "pending" {
                                            tr("settings.waitingForBrowserAuthorization").to_string()
                                        } else {
                                            tr("settings.notConnectedToTone3000").to_string()
                                        })
                                        .font(theme.ui_font(12.0, 600.0))
                                        .color(theme.text()),
                                    )
                                    .child(
                                        text(if !oauth.error.is_empty() {
                                            oauth.error.as_str()
                                        } else {
                                            tr("settings.signInToSyncYour")
                                        })
                                        .font(theme.ui_font(10.0, 400.0))
                                        .color(if !oauth.error.is_empty() {
                                            theme.error()
                                        } else {
                                            theme.text_muted()
                                        })
                                        .w_full()
                                        .wrap(),
                                    ),
                            )
                            .child(if oauth.status == "connected" {
                                row()
                                    .gap(6.0)
                                    .center_y()
                                    .child(skinned_button(
                                        "set/t3k-ref",
                                        theme,
                                        &s.assets,
                                        ButtonLook::Edged,
                                        Some("ui-refresh"),
                                        Some(tr("common.refresh")),
                                        None,
                                        28.0,
                                        10.5,
                                        false,
                                        |s| {
                                            s.proto.refresh_tone3000_oauth();
                                        },
                                    ))
                                    .child(skinned_button(
                                        "set/t3k-out",
                                        theme,
                                        &s.assets,
                                        ButtonLook::Edged,
                                        None,
                                        Some(tr("settings.disconnect")),
                                        None,
                                        28.0,
                                        11.0,
                                        false,
                                        |s| {
                                            s.proto.disconnect_tone3000_oauth();
                                        },
                                    ))
                            } else if oauth.status == "pending" {
                                skinned_button(
                                    "set/t3k-cancel",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Edged,
                                    None,
                                    Some(tr("common.cancel")),
                                    None,
                                    28.0,
                                    11.0,
                                    false,
                                    |s| {
                                        s.proto.cancel_tone3000_oauth();
                                    },
                                )
                            } else {
                                skinned_button(
                                    "set/t3k-in",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Primary,
                                    None,
                                    Some(tr("common.signInWithTone3000")),
                                    None,
                                    28.0,
                                    11.0,
                                    false,
                                    |s| {
                                        s.proto.start_tone3000_oauth();
                                    },
                                )
                            }),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .child(skinned_button(
                                "set/t3k-health",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some(tr("settings.checkApiHealth")),
                                None,
                                24.0,
                                10.0,
                                false,
                                |s| {
                                    s.proto.check_tone3000_health();
                                },
                            ))
                            .child(
                                text(s.client.ext.t3k_health_status.as_str())
                                    .font(theme.ui_font(10.5, 500.0))
                                    .color(theme.text_secondary()),
                            ),
                    ),
            )
        } else {
            el()
        })
        .child(section_card(
            tr("settings.libraryStorage"),
            theme,
            col()
                .w_full()
                .gap(10.0)
                .child(fit_row(s, "set/data", || {
                    row()
                        .gap(8.0)
                        .child(skinned_button(
                            "set/open-data",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-folder"),
                            Some(tr("settings.openDataFolder")),
                            None,
                            28.0,
                            11.0,
                            false,
                            |s| {
                                s.proto.send("openDataFolder", json!({}));
                            },
                        ))
                        .child(if s.client.ext.feature_enabled("resourceLibrary") {
                            row()
                                .gap(6.0)
                                .child(skinned_button(
                                    "set/backup-lib",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Edged,
                                    Some("ui-save"),
                                    Some(tr("settings.exportUsedLibrary")),
                                    None,
                                    28.0,
                                    10.5,
                                    false,
                                    |s| {
                                        s.proto.send("exportLibraryArchive", json!({ "resources": "used" }));
                                    },
                                ))
                                .child(skinned_button(
                                    "set/backup-all",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Edged,
                                    icon_or_narrow("ui-save", "ui-save-as"),
                                    Some(tr("settings.exportFullLibrary")),
                                    None,
                                    28.0,
                                    10.5,
                                    false,
                                    |s| {
                                        s.proto.send("exportLibraryArchive", json!({ "resources": "all" }));
                                    },
                                ))
                        } else {
                            el()
                        })
                        .child(skinned_button(
                            "set/import-arc",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            narrow_icon("ui-download"),
                            Some(tr("settings.importArchive")),
                            None,
                            28.0,
                            11.0,
                            false,
                            |s| {
                                s.proto.import_preset_archive();
                            },
                        ))
                }))
                .child(setting_toggle_row(
                    "set/active-idx",
                    tr("settings.activeLocalFolderIndexing"),
                    tr("settings.continuouslyMonitorAddedWatchFolders"),
                    active_idx,
                    theme,
                    move |s| {
                        s.proto.set_app_setting(
                            &mut s.client,
                            app_config::RESOURCES_FOLDER_BROWSER_ACTIVE_INDEXING,
                            json!(!active_idx),
                        )
                    },
                ))
                .child(el().w_full().h(1.0).fill(theme.border()))
                .child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            text(tr("settings.riffLibraryStorage"))
                                .font(theme.ui_font(12.0, 600.0))
                                .color(theme.text()),
                        )
                        .child(
                            text(if s.client.ext.riffs.storage_path.is_empty() {
                                tr("settings.defaultSoundshedDataDirectory").to_string()
                            } else {
                                tr_args("settings.current", &[("storagePath", &s.client.ext.riffs.storage_path)])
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
                                                .single_line()
                                                .label(tr("settings.enterCustomRiffLibraryFolder"))
                                                .color(theme.text())
                                                .grow(1.0)
                                                .min_w(0.0)
                                                .on_edit(|s: &mut AppState| &mut s.riff_library_path_edit)
                                                .on_submit(|s: &mut AppState, _tx| {
                                                    let p = s.riff_library_path_edit.text.trim().to_string();
                                                    s.proto.set_riff_library_path(&p);
                                                    s.client
                                                        .set_toast(tr("settings.updatedRiffLibraryFolder").to_string());
                                                }),
                                        ),
                                )
                                .child(skinned_button(
                                    "set/riff-path-save",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Primary,
                                    None,
                                    Some(tr("common.setPath")),
                                    None,
                                    28.0,
                                    10.5,
                                    false,
                                    |s| {
                                        let p = s.riff_library_path_edit.text.trim().to_string();
                                        s.proto.set_riff_library_path(&p);
                                        s.client.set_toast(tr("settings.updatedRiffLibraryFolder").to_string());
                                    },
                                ))
                                .child(skinned_button(
                                    "set/riff-path-ref",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Edged,
                                    None,
                                    Some(tr("common.refresh")),
                                    None,
                                    28.0,
                                    10.5,
                                    false,
                                    |s| {
                                        s.proto.get_riff_library();
                                    },
                                )),
                        ),
                ),
        ))
}

// ── Tab 1: Audio & MIDI (Full Standalone Device Selector + MIDI Devices) ───────

fn build_audio_midi_tab(s: &AppState, theme: &Theme) -> El {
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

fn build_dsp_performance_tab(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::PerfSubTab;
    // Only subscribe to live DSP telemetry ticks while on the Diagnostics subtab; the static
    // Processing and Levels subtabs still display the latest snapshot in the summary tiles above
    // without rebuilding on every meter tick.
    let dp = if s.settings_perf_subtab == PerfSubTab::Diagnostics {
        s.dsp_perf()
    } else {
        &s.client.ext.dsp_perf
    };
    let lat_ms = if dp.sample_rate > 0.0 {
        (dp.total_latency_samples as f64 / dp.sample_rate) * 1000.0
    } else {
        0.0
    };

    let sub_btn = |tab: PerfSubTab, lbl: &'static str| {
        pill_tab(
            &format!("set/perf/{}", tab.as_usize()),
            theme,
            lbl,
            s.settings_perf_subtab == tab,
            move |s: &mut AppState| s.settings_perf_subtab = tab,
        )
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
            .child(
                text(lbl)
                    .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                    .color(theme.text_muted()),
            )
            .child(
                text(val)
                    .font(theme.title_font(if s.is_narrow() { 14.0 } else { 18.0 }))
                    .color(accent)
                    .w_full()
                    .wrap(),
            )
    };

    let sub_body = match s.settings_perf_subtab {
        PerfSubTab::Diagnostics => {
            let pw = s
                .dynamic_widths
                .get("set_dsp_plot")
                .copied()
                .unwrap_or(760.0)
                .max(280.0);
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
                sh = sh.line(
                    [0.0, y100],
                    [pw, y100],
                    1.0,
                    LineCap::Butt,
                    set_alpha(theme.error(), 0.7),
                );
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

                    if i == 0 {
                        p = p.move_to([x, y]);
                    } else {
                        p = p.line_to([x, y]);
                    }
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
                    .child(
                        text(tr_upper("common.node"))
                            .font(theme.ui_font(9.0, 700.0))
                            .color(theme.text_muted())
                            .grow(1.0),
                    )
                    .child(
                        text(tr_upper("common.ch"))
                            .font(theme.ui_font(9.0, 700.0))
                            .color(theme.text_muted())
                            .w(30.0),
                    )
                    .child(
                        text(tr("settings.peak10s"))
                            .font(theme.ui_font(9.0, 700.0))
                            .color(theme.text_muted())
                            .w(118.0),
                    )
                    .child(
                        text(tr("settings.time"))
                            .font(theme.ui_font(9.0, 700.0))
                            .color(theme.text_muted())
                            .w(62.0),
                    )
                    .child(
                        text("%")
                            .font(theme.ui_font(9.0, 700.0))
                            .color(theme.text_muted())
                            .w(44.0),
                    )
                    .child(
                        text(tr_upper("common.latency"))
                            .font(theme.ui_font(9.0, 700.0))
                            .color(theme.text_muted())
                            .w(96.0),
                    )
                    .child(
                        text(tr("settings.clips"))
                            .font(theme.ui_font(9.0, 700.0))
                            .color(theme.text_muted())
                            .w(56.0),
                    ),
            );

            let make_perf_row =
                |label: String, ch: &str, peak_db: f64, peak10_db: Option<f64>, us: f64, lat: i32, clips: u32| {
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
                        .child(
                            text(label)
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text())
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(
                            text(ch)
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.text_muted())
                                .w(30.0),
                        )
                        .child(
                            text(pk_txt)
                                .font(theme.ui_font(10.0, 600.0))
                                .color(if peak_db > -0.5 {
                                    theme.error()
                                } else {
                                    theme.text_secondary()
                                })
                                .w(118.0),
                        )
                        .child(
                            text(format!("{us:.0} µs"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.accent())
                                .w(62.0),
                        )
                        .child(
                            text(format!("{pct:.1}%"))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(if pct > 25.0 {
                                    theme.warning()
                                } else {
                                    theme.text_secondary()
                                })
                                .w(44.0),
                        )
                        .child(
                            text(if lat > 0 {
                                tr_args(
                                    "settings.ms",
                                    &[("lat", &lat), ("latNodeMs", &format!("{:.1}", lat_node_ms))],
                                )
                            } else {
                                "0 smp".to_string()
                            })
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text_muted())
                            .w(96.0),
                        )
                        .child(if clips > 0 {
                            row()
                                .w(56.0)
                                .gap(4.0)
                                .center_y()
                                .child(el().size(7.0, 7.0).radius(4.0).fill(theme.error()))
                                .child(
                                    text(format!("{clips}"))
                                        .font(theme.ui_font(10.0, 700.0))
                                        .color(theme.error()),
                                )
                        } else {
                            text("—")
                                .font(theme.ui_font(10.0, 500.0))
                                .color(theme.text_muted())
                                .w(56.0)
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

                    if let Some(n) = preset.graph.find_node(u)
                        && u != crate::model::INPUT_NODE_ID
                        && u != crate::model::OUTPUT_NODE_ID
                    {
                        ordered.push((n, branch_lbl.get(u).cloned().unwrap_or_default()));
                    }

                    if let Some(outs) = adj.get(u) {
                        let parent_b = branch_lbl.get(u).cloned().unwrap_or_default();
                        let split = outs.len() > 1;

                        for (oi, &v) in outs.iter().enumerate() {
                            if split {
                                branch_lbl.entry(v).or_insert_with(|| {
                                    tr_args("settings.branch", &[("char", &((b'A' + (oi as u8).min(25)) as char))])
                                });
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
                    if !visited.contains(n.id.as_str())
                        && n.id != crate::model::INPUT_NODE_ID
                        && n.id != crate::model::OUTPUT_NODE_ID
                    {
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
                    let owner = if scope == "pre" || scope == "post" {
                        scope.as_str()
                    } else {
                        preset_id.as_str()
                    };
                    let scoped = format!("{owner}::{node_id}");
                    let us = dp
                        .node_times_us
                        .get(&scoped)
                        .or_else(|| dp.node_times_us.get(node_id))
                        .copied()
                        .unwrap_or(0.0);
                    let lat = dp
                        .node_latency_samples
                        .get(&scoped)
                        .or_else(|| dp.node_latency_samples.get(node_id))
                        .copied()
                        .unwrap_or(0);
                    let clips = dp
                        .clip_counts
                        .get(&scoped)
                        .or_else(|| dp.clip_counts.get(node_id))
                        .copied()
                        .unwrap_or(0);
                    let lvl = s
                        .levels()
                        .nodes
                        .get(&scoped)
                        .or_else(|| s.levels().nodes.get(node_id))
                        .copied()
                        .unwrap_or_default();
                    let pk10 = dp.node_peak_10s.get(&scoped).map(|(p, _)| *p);
                    let friendly_global_node = |raw: &str| -> String {
                        match raw {
                            "__input__" => tr("common.input").to_string(),
                            "__output__" => tr("common.output").to_string(),
                            "global_gate" => tr("common.noiseGate").to_string(),
                            "global_pickup" => tr("common.pickupMatch").to_string(),
                            "global_transpose" => tr("common.transpose").to_string(),
                            "global_eq" => tr("common.globalEq").to_string(),
                            "global_doubler" => tr("common.doubler").to_string(),
                            "global_limiter" => tr("settings.outputLimiter").to_string(),
                            other => other.to_string(),
                        }
                    };
                    let (label, ch) = if scope == "pre" {
                        let nice = friendly_global_node(node_id);
                        (tr_args("settings.globalPre", &[("nodeId", &nice)]), "M")
                    } else if scope == "post" {
                        let nice = friendly_global_node(node_id);
                        (tr_args("settings.globalPost", &[("nodeId", &nice)]), "ST")
                    } else if let Some(preset) = s.client.active_preset.as_ref().filter(|p| p.id == *preset_id) {
                        let node_opt = preset.graph.find_node(node_id);
                        let base = node_opt
                            .map(|n| s.client.node_display_name(n))
                            .unwrap_or_else(|| node_id.clone());
                        let br = branch_by_node
                            .get(node_id)
                            .map(|b| format!(" [{b}]"))
                            .unwrap_or_default();
                        let ch_m = ch_badge(node_opt.map(|n| n.channel_mode.as_str()).filter(|m| !m.is_empty()));
                        (format!("{base}{br}"), ch_m)
                    } else {
                        let pname = s
                            .client
                            .preset_list
                            .iter()
                            .find(|p| p.id == *preset_id)
                            .map(|p| p.name.as_str())
                            .unwrap_or(preset_id.as_str());
                        (format!("[{pname}] {node_id}"), "ST")
                    };
                    table = table.child(make_perf_row(label, ch, lvl.peak_db, pk10, us, lat, clips));
                }
            } else {
                let pre_us = dp
                    .node_times_us
                    .get("globalPre")
                    .or_else(|| dp.node_times_us.get("global::pre"))
                    .copied()
                    .unwrap_or(0.0);
                let pre_lat = dp
                    .node_latency_samples
                    .get("globalPre")
                    .or_else(|| dp.node_latency_samples.get("global::pre"))
                    .copied()
                    .unwrap_or(0);
                let post_us = dp
                    .node_times_us
                    .get("globalPost")
                    .or_else(|| dp.node_times_us.get("global::post"))
                    .copied()
                    .unwrap_or(0.0);
                let post_lat = dp
                    .node_latency_samples
                    .get("globalPost")
                    .or_else(|| dp.node_latency_samples.get("global::post"))
                    .copied()
                    .unwrap_or(0);

                if pre_us > 0.0 || pre_lat > 0 {
                    table = table.child(make_perf_row(
                        tr("settings.globalPreGateTransposePickup").to_string(),
                        "M",
                        s.levels().input.peak_db,
                        Some(dp.input_raw_peak_10s),
                        pre_us,
                        pre_lat,
                        0,
                    ));
                }

                if let Some(preset) = &s.client.active_preset {
                    for (node, br) in topo_nodes(preset) {
                        let scoped = format!("{}::{}", preset.id, node.id);
                        let us = dp
                            .node_times_us
                            .get(&scoped)
                            .or_else(|| dp.node_times_us.get(&node.id))
                            .copied()
                            .unwrap_or(0.0);
                        let lat = dp
                            .node_latency_samples
                            .get(&scoped)
                            .or_else(|| dp.node_latency_samples.get(&node.id))
                            .copied()
                            .unwrap_or(0);
                        let clips = dp
                            .clip_counts
                            .get(&scoped)
                            .or_else(|| dp.clip_counts.get(&node.id))
                            .copied()
                            .unwrap_or(0);
                        let lvl = s
                            .levels()
                            .nodes
                            .get(&scoped)
                            .or_else(|| s.levels().nodes.get(&node.id))
                            .copied()
                            .unwrap_or_default();
                        let pk10 = dp.node_peak_10s.get(&scoped).map(|(p, _)| *p);
                        let base = s.client.node_display_name(node);
                        let lbl = if br.is_empty() { base } else { format!("{base} [{br}]") };
                        let ch_m = ch_badge((!node.channel_mode.is_empty()).then_some(node.channel_mode.as_str()));
                        table = table.child(make_perf_row(lbl, ch_m, lvl.peak_db, pk10, us, lat, clips));
                    }
                }

                if s.client.ext.mixer.active_preset_ids.len() > 1 {
                    for pid in &s.client.ext.mixer.active_preset_ids {
                        let rname = s
                            .client
                            .preset_list
                            .iter()
                            .find(|p| p.id == *pid)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| pid.clone());
                        let rig_us: f64 = dp
                            .node_times_us
                            .iter()
                            .filter(|(k, _)| k.starts_with(&format!("{pid}::")))
                            .map(|(_, v)| *v)
                            .sum();
                        let rig_lat: i32 = dp
                            .node_latency_samples
                            .iter()
                            .filter(|(k, _)| k.starts_with(&format!("{pid}::")))
                            .map(|(_, v)| *v)
                            .sum();
                        table = table.child(make_perf_row(
                            tr_args("settings.multiRig", &[("rname", &rname)]),
                            "ST",
                            -120.0,
                            None,
                            rig_us,
                            rig_lat,
                            0,
                        ));
                    }
                }

                if post_us > 0.0 || post_lat > 0 {
                    table = table.child(make_perf_row(
                        tr("settings.globalPostEqDoublerLimiter").to_string(),
                        "ST",
                        s.levels().output.peak_db,
                        None,
                        post_us,
                        post_lat,
                        0,
                    ));
                }
            }

            // Visual DSP real-time budget bar (responsive width)
            let budget_w = s
                .dynamic_widths
                .get("set_dsp_budget")
                .copied()
                .unwrap_or(720.0)
                .max(160.0);
            let budget_frac = (dp.dsp_load_percent / 100.0).clamp(0.0, 1.0) as f32;
            let budget_col = if dp.dsp_load_percent > 80.0 {
                theme.error()
            } else if dp.dsp_load_percent > 50.0 {
                theme.warning()
            } else {
                theme.success()
            };
            let rt_label = if dp.real_time_us > 0.0 {
                tr_args(
                    "settings.sSRealTimeBudget",
                    &[
                        ("totalProcessingUs", &format!("{:.0}", dp.total_processing_us)),
                        ("realTimeUs", &format!("{:.0}", dp.real_time_us)),
                        ("dspLoadPercent", &format!("{:.1}", dp.dsp_load_percent)),
                    ],
                )
            } else {
                tr_args(
                    "settings.dspLoad2",
                    &[("dspLoadPercent", &format!("{:.1}", dp.dsp_load_percent))],
                )
            };

            let designed_pk = s.client.active_preset.as_ref().and_then(|p| p.designed_peak_input_dbfs);
            let in_headroom = (-s.levels().input.peak_db).clamp(0.0, 120.0);
            let out_headroom = (-s.levels().output.peak_db).clamp(0.0, 120.0);
            let in_clipped = s.levels().input.clipped || dp.clip_counts.get("__input__").copied().unwrap_or(0) > 0;
            let out_clipped = s.levels().output.clipped || dp.clip_counts.get("__output__").copied().unwrap_or(0) > 0;
            let sig_diag = row()
                .w_full()
                .gap(10.0)
                .flex_wrap()
                .center_y()
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(el().size(7.0, 7.0).radius(4.0).fill(if in_clipped {
                            theme.error()
                        } else {
                            theme.success()
                        }))
                        .child(
                            text(tr_args(
                                "settings.inDbfsHrDbRms",
                                &[
                                    ("peakDb", &format!("{:.1}", s.levels().input.peak_db)),
                                    ("inHeadroom", &format!("{:.1}", in_headroom)),
                                    ("rmsDb", &format!("{:.1}", s.levels().input.rms_db)),
                                ],
                            ))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.text_secondary()),
                        ),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(el().size(7.0, 7.0).radius(4.0).fill(if out_clipped {
                            theme.error()
                        } else {
                            theme.success()
                        }))
                        .child(
                            text(tr_args(
                                "settings.outDbfsHrDb",
                                &[
                                    ("peakDb", &format!("{:.1}", s.levels().output.peak_db)),
                                    ("outHeadroom", &format!("{:.1}", out_headroom)),
                                ],
                            ))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.text_secondary()),
                        ),
                )
                .child(
                    text(tr_args(
                        "settings.10sRawInPeakDbfs",
                        &[("peak", &format!("{:.1}", dp.input_raw_peak_10s))],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.text_muted()),
                )
                .child(if let Some(dpk) = designed_pk {
                    text(tr_args(
                        "settings.presetTargetInDbfs",
                        &[("dpk", &format!("{:.1}", dpk))],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.accent())
                } else {
                    el()
                })
                .child(
                    text(tr_args("settings.totalClips", &[("totalClips", &total_clips)]))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(if total_clips > 0 {
                            theme.error()
                        } else {
                            theme.success()
                        }),
                );

            section_card(
                tr("settings.liveDspDiagnostics"),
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
                                    .flex_wrap()
                                    .child(
                                        text(tr("settings.realTimeBudget"))
                                            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                                            .color(theme.text_muted()),
                                    )
                                    .child(spacer())
                                    .child(text(rt_label).font(theme.ui_font(10.5, 600.0)).color(budget_col)),
                            )
                            .child(
                                el().w_full()
                                    .h(10.0)
                                    .radius(5.0)
                                    .fill(theme.input())
                                    .on_layout_tx(|s: &mut AppState, r, tx| {
                                        if (s.dynamic_widths.get("set_dsp_budget").copied().unwrap_or(0.0) - r[2]).abs()
                                            > 1.0
                                        {
                                            s.dynamic_widths.insert("set_dsp_budget".to_string(), r[2]);
                                        } else {
                                            tx.live_only();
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
                            .on_layout_tx(|s: &mut AppState, r, tx| {
                                if (s.dynamic_widths.get("set_dsp_plot").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                                    s.dynamic_widths.insert("set_dsp_plot".to_string(), r[2]);
                                } else {
                                    tx.live_only();
                                }
                            })
                            .child(canvas(sh).w_full().h(ph))
                            .child(
                                el().absolute(6.0, 3.0).child(
                                    text(format!("0 – {y_max:.0}%"))
                                        .font(theme.ui_font(9.0, 600.0))
                                        .color(theme.text_muted()),
                                ),
                            ),
                    )
                    .child(
                        text(tr("settings.perNodeProcessingLatency"))
                            .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                            .color(theme.text_muted()),
                    )
                    .child(if s.viewport[0] < 760.0 {
                        // Its columns keep their widths, so a small window scrolls it sideways.
                        row()
                            .key("set/perf-table")
                            .w_full()
                            .min_w(0.0)
                            .scroll_x()
                            .child(table.w(640.0))
                    } else {
                        table
                    }),
            )
        }
        PerfSubTab::Processing => {
            let mc_key = if s.client.ext.environment.standalone {
                app_config::AUDIO_PROCESSING_MULTI_CORE_STANDALONE
            } else {
                app_config::AUDIO_PROCESSING_MULTI_CORE_PLUGIN
            };
            let multicore = s.client.ext.setting_bool(mc_key, s.client.ext.environment.standalone);
            let fast_nam = s.client.ext.setting_bool(
                app_config::AUDIO_NAM_FUSED_ENGINE,
                app_config::AUDIO_NAM_FUSED_ENGINE_DEFAULT,
            );
            let os_idx = s
                .client
                .ext
                .setting_f64(
                    app_config::AUDIO_NAM_OVERSAMPLING,
                    app_config::AUDIO_NAM_OVERSAMPLING_DEFAULT as f64,
                )
                .round() as i32;
            let aa_idx = s
                .client
                .ext
                .setting_f64(
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE,
                    app_config::AUDIO_NAM_ANTI_ALIAS_PHASE_DEFAULT as f64,
                )
                .round() as i32;
            let slim = s.client.ext.setting_f64(
                app_config::AUDIO_NAM_SLIMMABLE_SIZE,
                app_config::AUDIO_NAM_SLIMMABLE_SIZE_DEFAULT,
            );

            let mut os_row = row().gap(6.0).center_y();

            for (idx, lbl) in [
                (0, tr("common.off")),
                (1, "2x"),
                (2, "4x"),
                (3, "8x"),
                (4, "16x"),
                (5, "32x"),
            ] {
                os_row = os_row.child(skinned_button(
                    &format!("set/os/{idx}"),
                    theme,
                    &s.assets,
                    if os_idx == idx {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(lbl),
                    None,
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_OVERSAMPLING, json!(idx));
                    },
                ));
            }

            let mut aa_row = row().gap(6.0).center_y();

            for (idx, lbl) in [
                (0, tr("settings.minimumPhase")),
                (1, tr("settings.linearShort")),
                (2, tr("settings.linearLong")),
            ] {
                aa_row = aa_row.child(skinned_button(
                    &format!("set/aa/{idx}"),
                    theme,
                    &s.assets,
                    if aa_idx == idx {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(lbl),
                    None,
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_ANTI_ALIAS_PHASE, json!(idx));
                    },
                ));
            }

            let mut qual_row = row().gap(8.0).center_y();
            qual_row = qual_row
                .child(h_slider(
                    "set/slim-slider",
                    theme,
                    160.0,
                    slim.clamp(0.0, 1.0) as f32,
                    1.0,
                    |s, n| {
                        let v = ((n as f64) * 100.0).round() / 100.0;
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_SLIMMABLE_SIZE, json!(v));
                    },
                ))
                .child(
                    text(format!("{:.0}%", slim * 100.0))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.text())
                        .w(38.0),
                );

            for (q, lbl) in [(0.25, "25%"), (0.5, "50%"), (0.75, "75%"), (1.0, "100%")] {
                qual_row = qual_row.child(skinned_button(
                    &format!("set/slim/{lbl}"),
                    theme,
                    &s.assets,
                    if (slim - q).abs() < 0.03 {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(lbl),
                    None,
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_NAM_SLIMMABLE_SIZE, json!(q));
                    },
                ));
            }

            section_card(
                tr("settings.dspProcessing"),
                theme,
                col()
                    .w_full()
                    .gap(12.0)
                    .child(setting_toggle_row(
                        "set/mc",
                        tr("settings.useMultipleCpuCores"),
                        tr("settings.spreadsHeavyChainsStereoNam"),
                        multicore,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(&mut s.client, mc_key, json!(!multicore));
                        },
                    ))
                    .child(setting_toggle_row(
                        "set/fast-nam",
                        tr("settings.fastNamEngine"),
                        tr("settings.useOptimizedFusedWavenetLstm"),
                        fast_nam,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::AUDIO_NAM_FUSED_ENGINE,
                                json!(!fast_nam),
                            );
                        },
                    ))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(tr("settings.namOversampling"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(spacer())
                            .child(os_row),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(tr("settings.antiAliasingFilter"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(spacer())
                            .child(aa_row),
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(tr("settings.namProcessingQuality"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(spacer())
                            .child(qual_row),
                    ),
            )
        }
        PerfSubTab::LevelsSwitching => {
            let limiter = s.client.ext.setting_bool(
                app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED,
                app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED_DEFAULT,
            );
            let mono_full = s.client.ext.setting_bool(
                app_config::AUDIO_DSP_MONO_OUTPUT_UNITY,
                app_config::AUDIO_DSP_MONO_OUTPUT_UNITY_DEFAULT,
            );
            let nam_cal = s.client.ext.setting_bool(
                app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION,
                app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION_DEFAULT,
            );
            let tail_bars = s
                .client
                .ext
                .setting_f64(
                    app_config::AUDIO_PRESET_SWITCH_TAIL_BARS,
                    app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_DEFAULT as f64,
                )
                .round() as i32;
            let ceil_db = s.client.ext.setting_f64(
                app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_DEFAULT,
            );
            let iface_dbu = s.client.ext.setting_f64(
                app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_DEFAULT,
            );

            let tail_opts: Vec<i32> = (app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_MIN
                ..=app_config::AUDIO_PRESET_SWITCH_TAIL_BARS_MAX)
                .collect();
            let tail_label = |b: i32| -> String {
                if b == 0 {
                    tr("common.off").to_string()
                } else {
                    tr_args("looper.bars", &[("count", &b)])
                }
            };
            let cur_tail_lbl = tail_label(tail_bars);
            let tail_items: Vec<DropdownItem> = tail_opts
                .iter()
                .map(|&b| DropdownItem::new(tail_label(b), tail_bars == b))
                .collect();
            let tails_dd = dropdown(
                "set/tail-dd",
                s,
                theme,
                &cur_tail_lbl,
                Some(140.0),
                28.0,
                tail_items,
                move |s, idx| {
                    if let Some(&b) = tail_opts.get(idx) {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::AUDIO_PRESET_SWITCH_TAIL_BARS, json!(b));
                    }
                },
            );

            section_card(
                tr_upper("settings.levelsSwitching"),
                theme,
                col()
                    .w_full()
                    .gap(12.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .child(
                                text(tr("settings.carryDelayReverbTails"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(spacer())
                            .child(tails_dd),
                    )
                    .child(setting_toggle_row(
                        "set/lim",
                        tr("settings.outputLimiter"),
                        tr("settings.preventHarshDigitalClippingAt"),
                        limiter,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::AUDIO_DSP_OUTPUT_LIMITER_ENABLED,
                                json!(!limiter),
                            );
                        },
                    ))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(
                                        text(tr("settings.outputProtectionCeiling"))
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.text()),
                                    )
                                    .child(
                                        text(tr("settings.theLevelTheOutputLimiter"))
                                            .font(theme.ui_font(10.0, 400.0))
                                            .color(theme.text_muted())
                                            .w_full()
                                            .wrap(),
                                    ),
                            )
                            .child(skinned_button(
                                "set/ceil-dn5",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("-0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db - 0.5).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(skinned_button(
                                "set/ceil-dn1",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("-0.1"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db - 0.1).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(
                                text(format!("{ceil_db:.1} dBFS"))
                                    .font(theme.ui_font(11.0, 600.0))
                                    .color(theme.text())
                                    .w(62.0),
                            )
                            .child(skinned_button(
                                "set/ceil-up1",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("+0.1"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db + 0.1).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(skinned_button(
                                "set/ceil-up5",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("+0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = ((ceil_db + 0.5).clamp(
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MIN,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS_MAX,
                                    ) * 10.0)
                                        .round()
                                        / 10.0;
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_DSP_OUTPUT_PROTECTION_CEILING_DBFS,
                                        json!(v),
                                    );
                                },
                            )),
                    )
                    .child(setting_toggle_row(
                        "set/mono-full",
                        tr("settings.fullLevelOnMonoOutputs"),
                        tr("settings.aCentredRigSits3"),
                        mono_full,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::AUDIO_DSP_MONO_OUTPUT_UNITY,
                                json!(!mono_full),
                            );
                        },
                    ))
                    .child(setting_toggle_row(
                        "set/nam-cal",
                        tr("settings.namAutoInputCalibration"),
                        tr("settings.automaticallyAlignCalibratedNamCaptures"),
                        nam_cal,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::AUDIO_NAM_AUTO_INPUT_CALIBRATION,
                                json!(!nam_cal),
                            );
                        },
                    ))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                text(tr("settings.interfaceCalibrationLevel"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(spacer())
                            .child(skinned_button(
                                "set/cal-dn",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("-0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = (iface_dbu - 0.5).clamp(
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
                                    );
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                                        json!(v),
                                    );
                                },
                            ))
                            .child(
                                text(format!("{iface_dbu:.1} dBu"))
                                    .font(theme.ui_font(11.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(skinned_button(
                                "set/cal-up",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some("+0.5"),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    let v = (iface_dbu + 0.5).clamp(
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MIN,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU_MAX,
                                    );
                                    s.proto.set_app_setting(
                                        &mut s.client,
                                        app_config::AUDIO_NAM_INTERFACE_CALIBRATION_LEVEL_DBU,
                                        json!(v),
                                    );
                                },
                            )),
                    ),
            )
        }
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w_full()
                .max_w(1080.0)
                .gap(4.0)
                .child(
                    text(tr("settings.dspPerformance"))
                        .font(theme.title_font(16.0))
                        .color(theme.text()),
                )
                .child(
                    text(tr("settings.dspLoadIsTheShare"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted())
                        .w_full()
                        .wrap(),
                ),
        )
        .child(
            row()
                .w_full()
                .max_w(1080.0)
                .gap(10.0)
                .child(summary_tile(
                    tr("settings.dspLoadCaps"),
                    format!("{:.1}%", dp.dsp_load_percent),
                    theme.accent(),
                ))
                .child(summary_tile(
                    tr("settings.peakLoadCaps"),
                    format!("{:.1}%", dp.peak_dsp_load_percent),
                    theme.warning(),
                ))
                .child(summary_tile(
                    tr("settings.iOLatencyCaps"),
                    tr_args(
                        "common.msSmp",
                        &[
                            ("latMs", &format!("{:.2}", lat_ms)),
                            ("latSamp", &dp.total_latency_samples),
                        ],
                    ),
                    theme.info_col(),
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .flex_wrap()
                .child(sub_btn(PerfSubTab::Diagnostics, tr("common.diagnostics")))
                .child(sub_btn(PerfSubTab::Processing, tr("settings.processing")))
                .child(sub_btn(PerfSubTab::LevelsSwitching, tr("settings.levelsSwitching"))),
        )
        .child(sub_body)
}

// ── Tab 3: User Interface (Interface / 21 Canonical Feature Flags) ─────────────

fn build_ui_tab(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::UiSubTab;
    let sub_btn = |tab: UiSubTab, lbl: &'static str| {
        pill_tab(
            &format!("set/ui/{}", tab.as_usize()),
            theme,
            lbl,
            s.settings_ui_subtab == tab,
            move |s: &mut AppState| s.settings_ui_subtab = tab,
        )
    };

    let body = if s.settings_ui_subtab == UiSubTab::Interface {
        let wheel_adj = s.client.ext.setting_bool(
            app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS,
            app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS_DEFAULT,
        );
        let transitions = s.transition_animations();
        let native_ui = s.client.ext.setting_bool(app_config::UI_NATIVE_EDITOR, false);
        // Unset means off, as the host reads it (PluginProcessorAdapter::wantsRuneNativeEditor).
        let rune_ui = s.client.ext.setting_bool(
            app_config::UI_RUNE_NATIVE_EDITOR,
            app_config::UI_RUNE_NATIVE_EDITOR_DEFAULT,
        );
        // Nothing to switch to where native is the only UI, as on Linux.
        let show_native_opt = s.client.ext.environment.native_editor && !s.client.ext.environment.native_editor_only;
        let show_rune_opt = s.client.ext.environment.rune_native_editor;
        let compare_uis = s
            .client
            .ext
            .setting_bool(app_config::UI_COMPARE_EDITORS, app_config::UI_COMPARE_EDITORS_DEFAULT);
        let show_compare_opt = s.client.ext.environment.compare_editors;
        let bg_img = if !s.client.ext.visualizer_bg_image.is_empty() {
            s.client.ext.visualizer_bg_image.clone()
        } else {
            s.client
                .ext
                .setting_str(app_config::UI_VISUALIZER_BACKGROUND_IMAGE, "")
                .to_string()
        };
        let bg_fade = s.client.ext.visualizer_bg_fade.clamp(0.0, 0.9);

        let dens_opts = [
            (DensityMode::Auto, "auto", tr("common.autoLayout")),
            (DensityMode::Full, "full", tr("common.full")),
            (DensityMode::Compact, "compact", tr("common.compact")),
        ];

        let dens_idx = match s.client.density {
            DensityMode::Auto => 0,
            DensityMode::Full => 1,
            DensityMode::Compact => 2,
        };

        let dens_lbl = dens_opts[dens_idx].2;

        let languages = &s.client.ext.environment.languages;
        let mut layout_inner = col().w_full().gap(10.0);

        if languages.len() > 1 {
            let chosen = s
                .client
                .ext
                .setting_str(app_config::UI_LANGUAGE, app_config::UI_LANGUAGE_DEFAULT)
                .to_string();
            let current = languages.iter().position(|(code, _)| *code == chosen).unwrap_or(0);
            let codes: Vec<String> = languages.iter().map(|(code, _)| code.clone()).collect();
            layout_inner = layout_inner.child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(tr("settings.language"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(
                                text(tr("settings.languageTakesEffect"))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted()),
                            ),
                    )
                    .child(dropdown(
                        "set/ui-language",
                        s,
                        theme,
                        &languages[current].1,
                        Some(140.0),
                        28.0,
                        languages
                            .iter()
                            .enumerate()
                            .map(|(i, (_, name))| DropdownItem::new(name.clone(), i == current))
                            .collect(),
                        move |s, i| {
                            if let Some(code) = codes.get(i) {
                                s.proto
                                    .set_app_setting(&mut s.client, app_config::UI_LANGUAGE, json!(code));
                            }
                        },
                    )),
            );
        }

        let layout_inner = layout_inner
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(tr("settings.layoutDensity"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(
                                text(tr("settings.autoAdaptsTheInterfaceTo"))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted())
                                    .w_full()
                                    .wrap(),
                            ),
                    )
                    .child(dropdown(
                        "set/dens",
                        s,
                        theme,
                        dens_lbl,
                        Some(150.0),
                        28.0,
                        dens_opts
                            .iter()
                            .enumerate()
                            .map(|(i, (_, _, lbl))| DropdownItem::new(*lbl, i == dens_idx))
                            .collect(),
                        |s, idx| {
                            let (mode, wire) = match idx {
                                1 => (DensityMode::Full, "full"),
                                2 => (DensityMode::Compact, "compact"),
                                _ => (DensityMode::Auto, "auto"),
                            };

                            s.client.density = mode;
                            s.proto
                                .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!(wire));
                        },
                    )),
            )
            .child(setting_toggle_row(
                "set/transitions",
                tr("settings.transitionAnimations"),
                tr("settings.transitionAnimationsHint"),
                transitions,
                theme,
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_TRANSITION_ANIMATIONS, json!(!transitions));
                },
            ))
            .child(setting_toggle_row(
                "set/wheel",
                tr("settings.mouseWheelAdjustsControls"),
                tr("settings.allowScrollingOverKnobsAnd"),
                wheel_adj,
                theme,
                move |s| {
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::UI_MOUSE_WHEEL_ADJUSTS_CONTROLS,
                        json!(!wheel_adj),
                    );
                },
            ))
            .child(
                col()
                    .w_full()
                    .gap(8.0)
                    .child(fit_row(s, "set/bg", || {
                        row()
                            .center_y()
                            .gap(8.0)
                            .child(
                                text(tr("settings.effectPanelBackground"))
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text()),
                            )
                            .child(if !bg_img.is_empty() {
                                if let Some(px) = s.assets.ui_background_image(
                                    &bg_img,
                                    &s.client.ext.app_info.data_folder,
                                    &s.proto,
                                    96.0,
                                ) {
                                    el().size(48.0, 26.0)
                                        .radius(4.0)
                                        .border(1.0, theme.border())
                                        .clip_rounded(4.0)
                                        .pixels_fit(&px, SurfaceFit::Fill)
                                } else {
                                    text(tr("settings.customImageSet"))
                                        .font(theme.ui_font(10.0, 500.0))
                                        .color(theme.accent())
                                }
                            } else {
                                el()
                            })
                            .child(spacer())
                            .child(skinned_button(
                                "set/bg-pick",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                narrow_icon("ui-folder"),
                                Some(tr("common.chooseImage")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto.send("browseUiBackgroundImage", json!({}));
                                },
                            ))
                            .child(skinned_button(
                                "set/bg-clear",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                narrow_icon("ui-trash"),
                                Some(tr("common.remove")),
                                None,
                                26.0,
                                10.5,
                                bg_img.is_empty(),
                                |s| {
                                    s.proto.clear_ui_background_image(&mut s.client);
                                },
                            ))
                    }))
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(10.0)
                            .child(
                                text(tr("settings.backgroundFade"))
                                    .font(theme.ui_font(11.0, 500.0))
                                    .color(theme.text_secondary()),
                            )
                            .child(spacer())
                            .child(if bg_img.is_empty() {
                                h_slider(
                                    "set/bg-fade",
                                    theme,
                                    160.0,
                                    (bg_fade / 0.9).clamp(0.0, 1.0) as f32,
                                    0.30 / 0.9,
                                    |_, _| {},
                                )
                                .opacity(0.4)
                            } else {
                                h_slider(
                                    "set/bg-fade",
                                    theme,
                                    160.0,
                                    (bg_fade / 0.9).clamp(0.0, 1.0) as f32,
                                    0.30 / 0.9,
                                    |s, n| {
                                        // Whole percent 0-90, the scale the WebView and Nano Q share.
                                        let pct = (n as f64 * 90.0).round().clamp(0.0, 90.0);
                                        s.client.ext.visualizer_bg_fade = pct / 100.0;
                                        s.proto.set_app_setting(
                                            &mut s.client,
                                            app_config::UI_VISUALIZER_BACKGROUND_FADE,
                                            json!(pct as i64),
                                        );
                                    },
                                )
                            })
                            .child(
                                text(format!("{:.0}%", bg_fade * 100.0))
                                    .font(theme.ui_font(10.5, 600.0))
                                    .color(theme.text())
                                    .w(36.0),
                            ),
                    ),
            );

        let mut stack =
            col()
                .w_full()
                .gap(12.0)
                .child(section_card(tr("settings.layoutControls"), theme, layout_inner));

        if show_native_opt || show_rune_opt {
            let mut native_col = col().w_full().gap(10.0);

            if show_native_opt {
                native_col = native_col.child(setting_toggle_row(
                    "set/native-ui",
                    tr("settings.useNativeNanoEditor"),
                    tr("settings.switchBetweenTheLightweightNative"),
                    native_ui,
                    theme,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_NATIVE_EDITOR, json!(!native_ui))
                    },
                ));
            }

            if show_rune_opt {
                native_col = native_col.child(setting_toggle_row(
                    "set/rune-native-ui",
                    tr("settings.useRustRuneForNano"),
                    tr("settings.whenNativeNanoUiIsSelected"),
                    rune_ui,
                    theme,
                    move |s| {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::UI_RUNE_NATIVE_EDITOR, json!(!rune_ui))
                    },
                ));
            }

            stack = stack.child(section_card(tr_upper("settings.nativeUi"), theme, native_col));
        }

        // For comparing the UIs: the host puts all of them in tabs (UiCompareEditor).
        if show_compare_opt {
            let compare_col = col().w_full().gap(10.0).child(setting_toggle_row(
                "set/compare-uis",
                tr("settings.showAllUisInTabs"),
                tr("settings.showAllUisInTabsHint"),
                compare_uis,
                theme,
                move |s| {
                    s.proto
                        .set_app_setting(&mut s.client, app_config::UI_COMPARE_EDITORS, json!(!compare_uis))
                },
            ));
            stack = stack.child(section_card(tr_upper("settings.compareUisDebug"), theme, compare_col));
        }

        stack
    } else {
        let mut core_col = col().w_full().gap(10.0);
        let blends_on = s.client.ext.feature_enabled("blendTools");

        for f in app_config::FEATURES.iter().filter(|f| f.core) {
            let (k, fid, lbl, hint) = (f.key, f.id, tr_text(f.label), tr_text(f.description));
            // What the app actually does with the flag, including the Advanced Options fallback.
            let on = s.client.ext.feature_enabled(fid);
            let eff_hint = if fid == "resourceLibrary" && blends_on {
                tr("settings.showsTheLocalModelAnd")
            } else {
                hint
            };
            core_col = core_col.child(setting_toggle_row(
                &format!("set/flag/{k}"),
                lbl,
                eff_hint,
                on,
                theme,
                move |s| {
                    let next = !on;

                    if fid == "resourceLibrary" && !next && s.client.ext.feature_enabled("blendTools") {
                        s.proto
                            .set_app_setting(&mut s.client, app_config::FEATURES_BLEND_TOOLS_ENABLED, json!(false));
                    }

                    if fid == "blendTools" && next && !s.client.ext.feature_enabled("resourceLibrary") {
                        s.proto.set_app_setting(
                            &mut s.client,
                            app_config::FEATURES_RESOURCE_LIBRARY_ENABLED,
                            json!(true),
                        );
                    }

                    s.proto.set_app_setting(&mut s.client, k, json!(next));
                },
            ));
        }

        let mut power_col = col().w_full().gap(10.0);

        for f in app_config::FEATURES.iter().filter(|f| !f.core && f.id != "toneBuilder") {
            let (k, lbl, hint) = (f.key, tr_text(f.label), tr_text(f.description));
            // What the app actually does with the flag, including the Advanced Options fallback.
            let on = s.client.ext.feature_enabled(f.id);
            power_col = power_col.child(setting_toggle_row(
                &format!("set/flag/{k}"),
                lbl,
                hint,
                on,
                theme,
                move |s| {
                    s.proto.set_app_setting(&mut s.client, k, json!(!on));
                },
            ));
        }

        let mut wrap = col()
            .w_full()
            .gap(12.0)
            .child(section_card(tr("settings.coreFeatures"), theme, core_col))
            .child(section_card(tr("settings.powerFeatures"), theme, power_col));

        if s.client.ext.feature_enabled("factoryPresetArchives") {
            let arch_load = s.client.ext.setting_bool(
                app_config::FACTORY_PRESETS_ARCHIVE_LOADING_ENABLED,
                app_config::FACTORY_PRESETS_ARCHIVE_LOADING_ENABLED_DEFAULT,
            );
            let exp_fx = s.client.ext.setting_bool(
                app_config::FACTORY_PRESETS_EXPORT_INCLUDES_EFFECT_PRESETS,
                app_config::FACTORY_PRESETS_EXPORT_INCLUDES_EFFECT_PRESETS_DEFAULT,
            );
            wrap = wrap.child(section_card(
                tr_upper("settings.factoryPresetArchives"),
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(setting_toggle_row(
                        "set/arch-load",
                        tr("settings.loadFactoryPresetArchivesOn"),
                        tr("settings.automaticallyLoadBundledFactoryPreset"),
                        arch_load,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::FACTORY_PRESETS_ARCHIVE_LOADING_ENABLED,
                                json!(!arch_load),
                            );
                        },
                    ))
                    .child(setting_toggle_row(
                        "set/exp-fx",
                        tr("settings.includeMyEffectPresetsIn"),
                        tr("settings.bundleUserEffectPresetsWhen"),
                        exp_fx,
                        theme,
                        move |s| {
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::FACTORY_PRESETS_EXPORT_INCLUDES_EFFECT_PRESETS,
                                json!(!exp_fx),
                            );
                        },
                    )),
            ));
        }

        wrap
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("settings.userInterface"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .child(
            row()
                .gap(6.0)
                .child(sub_btn(UiSubTab::Interface, tr("settings.interface")))
                .child(sub_btn(UiSubTab::Features, tr("settings.features"))),
        )
        .child(body)
}

// ── Tab 4: Collections (Composites, Blends, Effect Layouts, Custom WASM) ───────

fn build_collections_tab(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::{CollectionsSubTab, TonesTab};
    let show_comp = s.client.ext.feature_enabled("compositeEffects");
    let show_blends = s.client.ext.feature_enabled("blendTools");
    let show_layouts = s.client.ext.feature_enabled("effectLayouts");
    let show_wasm = s.client.ext.feature_enabled("customEffects");

    let eff_sub = match s.settings_col_subtab {
        CollectionsSubTab::Composites if show_comp => CollectionsSubTab::Composites,
        CollectionsSubTab::Blends if show_blends => CollectionsSubTab::Blends,
        CollectionsSubTab::Layouts if show_layouts => CollectionsSubTab::Layouts,
        CollectionsSubTab::CustomEffects if show_wasm => CollectionsSubTab::CustomEffects,
        _ => {
            if show_comp {
                CollectionsSubTab::Composites
            } else if show_blends {
                CollectionsSubTab::Blends
            } else if show_layouts {
                CollectionsSubTab::Layouts
            } else {
                CollectionsSubTab::CustomEffects
            }
        }
    };

    let sub_btn = |sub: CollectionsSubTab, lbl: &'static str, count: usize| {
        skinned_button(
            &format!("set/col-sub/{}", sub.as_usize()),
            theme,
            &s.assets,
            if eff_sub == sub {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(&format!("{lbl} ({count})")),
            None,
            26.0,
            10.5,
            false,
            move |s| {
                s.settings_col_subtab = sub;

                match sub {
                    CollectionsSubTab::Composites => s.proto.send("requestCompositeLibrary", json!({})),
                    CollectionsSubTab::Layouts => s.proto.request_layout_images(),
                    CollectionsSubTab::CustomEffects => s.proto.send("requestCustomEffectLibrary", json!({})),
                    CollectionsSubTab::Blends => {}
                }
            },
        )
    };

    let layout_count: usize = s
        .client
        .ext
        .layout_library
        .by_effect_type
        .values()
        .map(|v| v.len())
        .sum();

    let library_banner = row()
        .w_full()
        .max_w(1080.0)
        .px(12.0)
        .py(9.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            text(format!(
                "{} {}.",
                tr("library.modelsIrsTheirTagsAnd"),
                tr("library.tonesLibrary")
            ))
            .font(theme.ui_font(11.0, 500.0))
            .color(theme.text_secondary())
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .wrap(),
        )
        .child(skinned_button(
            "set/col-lib",
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr("common.openLibrary")),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.page = Page::Tones;
                s.tones_tab = TonesTab::Library;
            },
        ));

    let mut sub_tabs = row().w_full().gap(6.0).center_y().flex_wrap();

    if show_comp {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::Composites,
            tr("common.compositeEffects"),
            s.client.ext.composites.len(),
        ));
    }

    if show_blends {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::Blends,
            tr("settings.namBlends"),
            s.client.ext.blends.len(),
        ));
    }

    if show_layouts {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::Layouts,
            tr("common.effectLayouts"),
            layout_count,
        ));
    }

    if show_wasm {
        sub_tabs = sub_tabs.child(sub_btn(
            CollectionsSubTab::CustomEffects,
            tr("settings.customWasmEffects"),
            s.client.ext.custom_effects.len(),
        ));
    }

    let col_q = s.settings_col_search.text.trim().to_lowercase();
    let tools_bar = fit_row(s, "set/col-tools", || {
        row()
            .max_w(1080.0)
            .gap(8.0)
            .center_y()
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
                            .single_line()
                            .label(tr("settings.filterCollections"))
                            .placeholder(tr("settings.filterCollections2"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.settings_col_search),
                    ),
            )
            .child(spacer())
            .child(skinned_button(
                "set/col-usage",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-refresh"),
                Some(tr("settings.checkUsage")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.proto.get_collection_usage();
                },
            ))
            .child(skinned_button(
                "set/col-namz",
                theme,
                &s.assets,
                if s.settings_col_namz_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                icon_or_narrow("ui-folder", "ui-sliders"),
                Some(tr("settings.importNamzBlend")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.settings_col_namz_open = !s.settings_col_namz_open;
                },
            ))
            .child(if s.client.ext.feature_enabled("resourceCleanup") {
                skinned_button(
                    "set/col-cleanup",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-trash"),
                    Some(tr("settings.removeUnusedResources")),
                    None,
                    26.0,
                    10.5,
                    false,
                    |s| {
                        s.ask_cleanup_unused_resources();
                    },
                )
            } else {
                el()
            })
    });

    let body = match eff_sub {
        CollectionsSubTab::Composites => {
            let mut list = col().w_full().gap(6.0);
            let mut shown_comps = 0usize;

            for comp in &s.client.ext.composites {
                if !col_q.is_empty()
                    && !comp.name.to_lowercase().contains(&col_q)
                    && !comp.category.to_lowercase().contains(&col_q)
                {
                    continue;
                }

                shown_comps += 1;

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
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(comp.name.as_str())
                                        .font(theme.ui_font(12.0, 600.0))
                                        .color(theme.text())
                                        .truncate(),
                                )
                                .child(
                                    text(tr_args(
                                        "settings.nodesExposedParams",
                                        &[
                                            ("category", &comp.category),
                                            ("nodeCount", &comp.node_count),
                                            ("count", &comp.exposed_params.len()),
                                        ],
                                    ))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted()),
                                ),
                        )
                        .child(if in_use {
                            el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                                text(tr_args("settings.inUse", &[("inUseCnt", &in_use_cnt)]))
                                    .font(theme.ui_font(9.0, 700.0))
                                    .color(theme.accent()),
                            )
                        } else if s.client.ext.collection_usage_checked {
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(set_alpha(theme.text(), 0.08))
                                .child(
                                    text(tr("common.unused"))
                                        .font(theme.ui_font(9.0, 600.0))
                                        .color(theme.text_muted()),
                                )
                        } else {
                            el()
                        })
                        .child(skinned_button(
                            &format!("col/cedit/{}", comp.id),
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-edit"),
                            Some(tr("common.edit")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                s.pending_composite_edit_id = Some(cid1.clone());
                                s.proto.open_composite_for_edit(&cid1);
                                s.page = Page::Chain;
                            },
                        ))
                        .child(skinned_button(
                            &format!("col/cclone/{}", comp.id),
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-copy"),
                            Some(tr("common.clone")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                s.proto.clone_composite(&cid2);
                                s.page = Page::Chain;
                            },
                        ))
                        .child({
                            let cname = comp.name.clone();
                            skinned_button(
                                &format!("col/cdel/{}", comp.id),
                                theme,
                                &s.assets,
                                ButtonLook::Danger,
                                Some("ui-trash"),
                                None,
                                Some(24.0),
                                24.0,
                                10.0,
                                in_use,
                                move |s| {
                                    s.ask_confirm(
                                        tr("settings.deleteCompositeEffect"),
                                        tr_args("composites.deleteCompositeThisCannotBe", &[("name", &cname)]),
                                        tr("common.delete"),
                                        crate::app_state::ConfirmAction::DeleteComposite(cid3.clone()),
                                    );
                                },
                            )
                        }),
                );
            }

            if shown_comps == 0 {
                list = list.child(
                    text(if s.client.ext.composites.is_empty() {
                        tr("settings.noCompositeEffectsSavedYet")
                    } else {
                        tr("app.noMatchWasFound")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_muted()),
                );
            }

            section_card(
                tr_upper("common.compositeEffects"),
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row()
                            .gap(8.0)
                            .child(skinned_button(
                                "col/c-new",
                                theme,
                                &s.assets,
                                ButtonLook::Primary,
                                Some("ui-plus"),
                                Some(tr("settings.newComposite")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto.new_composite(tr("settings.newComposite"), "channel");
                                    s.page = Page::Chain;
                                },
                            ))
                            .child(skinned_button(
                                "col/c-from-active",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                Some("ui-save"),
                                Some(tr("settings.saveActiveChainAsComposite")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    crate::ui::designers::open_composite_editor_for_active(s, "");
                                },
                            )),
                    )
                    .child(list),
            )
        }
        CollectionsSubTab::Blends => {
            let mut list = col().w_full().gap(6.0);
            let mut shown_blends = 0usize;

            for b in &s.client.ext.blends {
                if !col_q.is_empty() && !b.name.to_lowercase().contains(&col_q) {
                    continue;
                }

                shown_blends += 1;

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
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(b.name.as_str())
                                        .font(theme.ui_font(12.0, 600.0))
                                        .color(theme.text())
                                        .truncate(),
                                )
                                .child(
                                    text(tr_args(
                                        "settings.modelsMode",
                                        &[
                                            ("count", &b.model_mappings.len()),
                                            ("mode", &b.mode),
                                            ("factory", &(if b.factory { tr("common.factory3") } else { "" })),
                                        ],
                                    ))
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.text_muted()),
                                ),
                        )
                        .child(if in_use {
                            el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                                text(tr_args("settings.inUse", &[("inUseCnt", &in_use_cnt)]))
                                    .font(theme.ui_font(9.0, 700.0))
                                    .color(theme.accent()),
                            )
                        } else if s.client.ext.collection_usage_checked {
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(set_alpha(theme.text(), 0.08))
                                .child(
                                    text(tr("common.unused"))
                                        .font(theme.ui_font(9.0, 600.0))
                                        .color(theme.text_muted()),
                                )
                        } else {
                            el()
                        })
                        .child(skinned_button(
                            &format!("col/bedit/{}", b.id),
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-edit"),
                            Some(tr("common.edit")),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                crate::ui::designers::open_blend_editor(s, b_edit.clone());
                            },
                        ))
                        .child(if !b.factory {
                            let bname = b.name.clone();
                            skinned_button(
                                &format!("col/bdel/{}", b.id),
                                theme,
                                &s.assets,
                                ButtonLook::Danger,
                                Some("ui-trash"),
                                None,
                                Some(24.0),
                                24.0,
                                10.0,
                                in_use,
                                move |s| {
                                    s.ask_confirm(
                                        tr("app.deleteNamBlend"),
                                        tr_args("settings.deleteNamBlendThisCannot", &[("bname", &bname)]),
                                        tr("common.delete"),
                                        crate::app_state::ConfirmAction::DeleteBlend(bid_del.clone()),
                                    );
                                },
                            )
                        } else {
                            el()
                        }),
                );
            }

            if shown_blends == 0 {
                list = list.child(
                    text(if s.client.ext.blends.is_empty() {
                        tr("settings.noNamBlendsCreatedYet")
                    } else {
                        tr("app.noMatchWasFound")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_muted())
                    .w_full()
                    .wrap(),
                );
            }

            section_card(
                tr_upper("settings.namBlends"),
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(row().gap(8.0).child(skinned_button(
                        "col/b-new",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(tr("common.newNamBlend")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            let ts = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_millis())
                                .unwrap_or(1);
                            crate::ui::designers::open_blend_editor(
                                s,
                                crate::model_ext::BlendDefinition {
                                    id: format!("blend-{ts}"),
                                    name: tr("common.newNamBlend").to_string(),
                                    mode: "interpolate".to_string(),
                                    axis: "params".to_string(),
                                    ..Default::default()
                                },
                            );
                        },
                    )))
                    .child(list),
            )
        }
        CollectionsSubTab::Layouts => {
            let mut list = col().w_full().gap(6.0);

            for (lk, entries) in &s.client.ext.layout_library.by_effect_type {
                for entry in entries {
                    if !col_q.is_empty()
                        && !entry.layout.name.to_lowercase().contains(&col_q)
                        && !lk.to_lowercase().contains(&col_q)
                    {
                        continue;
                    }

                    let et = entry.layout.effect_type.clone();
                    let bid = entry.layout.blend_id.clone();
                    let lid = entry.layout.layout_id.clone();
                    let lid_del = lid.clone();
                    let et_del = et.clone();
                    let nm = entry.layout.name.clone();
                    let is_fac = entry.is_factory;
                    let is_def =
                        entry.is_default || s.client.ext.layout_library.defaults.get(lk).is_some_and(|d| d == &lid);
                    let effect_label = if let Some(blend_id) = lk.strip_prefix("blend:") {
                        s.client
                            .ext
                            .blends
                            .iter()
                            .find(|b| b.id == blend_id)
                            .map(|b| b.name.as_str())
                            .unwrap_or(blend_id)
                            .to_string()
                    } else if !bid.is_empty() {
                        s.client
                            .ext
                            .blends
                            .iter()
                            .find(|b| b.id == bid)
                            .map(|b| b.name.as_str())
                            .unwrap_or(bid.as_str())
                            .to_string()
                    } else {
                        s.client
                            .find_effect_type(lk)
                            .or_else(|| s.client.find_effect_type(&et))
                            .map(|e| e.name.clone())
                            .unwrap_or_else(|| lk.clone())
                    };
                    let ctrl_cnt = entry.layout.controls.len();
                    let thumb_px = entry
                        .layout
                        .backgrounds
                        .iter()
                        .find(|b| b.bg_type == "image" && !b.value.is_empty())
                        .and_then(|b| s.proto.resolve_layout_image(&b.value))
                        .and_then(|abs| s.assets.image_abs_sized(&abs, 96.0));
                    let thumb = if let Some(px) = thumb_px {
                        el().size(44.0, 28.0)
                            .min_w(44.0)
                            .radius(4.0)
                            .clip_rounded(4.0)
                            .border(1.0, theme.border())
                            .pixels_fit(&px, rune::SurfaceFit::Fill)
                    } else {
                        el().size(44.0, 28.0)
                            .min_w(44.0)
                            .radius(4.0)
                            .center()
                            .fill(theme.elevated())
                            .border(1.0, theme.border())
                            .child(crate::ui::widgets::icon_el(
                                &s.assets,
                                "ui-effect",
                                14.0,
                                theme.text_muted(),
                            ))
                    };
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
                            .child(thumb)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .child(
                                        row()
                                            .center_y()
                                            .gap(6.0)
                                            .child(
                                                text(nm.as_str())
                                                    .font(theme.ui_font(12.0, 600.0))
                                                    .color(theme.text())
                                                    .truncate(),
                                            )
                                            .child(if is_def {
                                                el().px(5.0).py(1.0).radius(3.0).fill(theme.accent_tint()).child(
                                                    text(tr("common.default"))
                                                        .font(theme.ui_font(8.5, 700.0))
                                                        .color(theme.accent()),
                                                )
                                            } else {
                                                el()
                                            }),
                                    )
                                    .child(
                                        text(format!(
                                            "{} · {} {} · {:.0}×{:.0} · {}",
                                            effect_label,
                                            ctrl_cnt,
                                            tr("common.controls").to_lowercase(),
                                            entry.layout.width,
                                            entry.layout.height,
                                            if is_fac {
                                                tr("common.factory")
                                            } else {
                                                tr("common.user")
                                            }
                                        ))
                                        .font(theme.ui_font(10.0, 400.0))
                                        .color(theme.text_muted())
                                        .truncate(),
                                    ),
                            )
                            .child(if in_use {
                                el().px(6.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                                    text(tr_args("settings.inUse", &[("inUseCnt", &in_use_cnt)]))
                                        .font(theme.ui_font(9.0, 700.0))
                                        .color(theme.accent()),
                                )
                            } else if s.client.ext.collection_usage_checked {
                                el().px(6.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .fill(set_alpha(theme.text(), 0.08))
                                    .child(
                                        text(tr("common.unused"))
                                            .font(theme.ui_font(9.0, 600.0))
                                            .color(theme.text_muted()),
                                    )
                            } else {
                                el()
                            })
                            .child(skinned_button(
                                &format!("col/ledit/{lk}/{lid}"),
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                Some("ui-edit"),
                                Some(if is_fac {
                                    tr("settings.cloneEdit")
                                } else {
                                    tr("common.edit")
                                }),
                                None,
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    crate::ui::designers::open_layout_designer_for(s, &et, &bid, &lid, &nm);
                                },
                            ))
                            .child(if !is_fac {
                                let bid_del = entry.layout.blend_id.clone();
                                let nm_del = entry.layout.name.clone();
                                skinned_button(
                                    &format!("col/ldel/{lk}/{lid_del}"),
                                    theme,
                                    &s.assets,
                                    ButtonLook::Danger,
                                    Some("ui-trash"),
                                    None,
                                    Some(24.0),
                                    24.0,
                                    10.0,
                                    in_use,
                                    move |s| {
                                        s.ask_confirm(
                                            tr("settings.deleteLayout"),
                                            tr_args("common.deleteLayoutThisCannotBe", &[("name", &nm_del)]),
                                            tr("common.delete"),
                                            crate::app_state::ConfirmAction::DeleteLayout(
                                                et_del.clone(),
                                                lid_del.clone(),
                                                bid_del.clone(),
                                            ),
                                        );
                                    },
                                )
                            } else {
                                el()
                            }),
                    );
                }
            }

            section_card(
                tr_upper("common.effectLayouts"),
                theme,
                col()
                    .w_full()
                    .gap(10.0)
                    .child(
                        row()
                            .gap(8.0)
                            .child(skinned_button(
                                "col/l-new",
                                theme,
                                &s.assets,
                                ButtonLook::Primary,
                                Some("ui-plus"),
                                Some(tr("settings.designNewLayout")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    let (et, bid, nm) = s
                                        .client
                                        .active_preset
                                        .as_ref()
                                        .and_then(|p| p.graph.find_node(&s.selected_node_id))
                                        .map(|n| {
                                            (
                                                n.node_type.clone(),
                                                n.config.get("blendId").cloned().unwrap_or_default(),
                                                tr_args("common.layout2", &[("name", &s.client.node_display_name(n))]),
                                            )
                                        })
                                        .unwrap_or_else(|| {
                                            (
                                                crate::model::GUID_PARAMETRIC_EQ.to_string(),
                                                String::new(),
                                                tr("common.customLayout").to_string(),
                                            )
                                        });
                                    crate::ui::designers::open_layout_designer_for(s, &et, &bid, "", &nm);
                                },
                            ))
                            .child(skinned_button(
                                "col/l-imp",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                Some("ui-folder"),
                                Some(tr("settings.importLayout")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto.import_effect_layout("import-col-layout");
                                },
                            )),
                    )
                    .child(list),
            )
        }
        CollectionsSubTab::CustomEffects => {
            let mut list = col().w_full().gap(6.0);
            let mut shown_wasm = 0usize;

            for ce in &s.client.ext.custom_effects {
                if !col_q.is_empty()
                    && !ce.name.to_lowercase().contains(&col_q)
                    && !ce.category.to_lowercase().contains(&col_q)
                {
                    continue;
                }

                shown_wasm += 1;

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
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(ce.name.as_str())
                                        .font(theme.ui_font(12.0, 600.0))
                                        .color(theme.text())
                                        .truncate(),
                                )
                                .child(
                                    text(format!("{} · {}", ce.category, ce.description))
                                        .font(theme.ui_font(10.0, 400.0))
                                        .color(theme.text_muted())
                                        .truncate(),
                                ),
                        )
                        .child({
                            let cname = ce.name.clone();
                            skinned_button(
                                &format!("col/wdel/{}", ce.id),
                                theme,
                                &s.assets,
                                ButtonLook::Danger,
                                Some("ui-trash"),
                                None,
                                Some(24.0),
                                24.0,
                                10.0,
                                false,
                                move |s| {
                                    s.ask_confirm(
                                        tr("settings.deleteCustomWasmEffect"),
                                        tr_args("settings.deleteCustomEffectThisCannot", &[("cname", &cname)]),
                                        tr("common.delete"),
                                        crate::app_state::ConfirmAction::DeleteCustomEffect(id_del.clone()),
                                    );
                                },
                            )
                        }),
                );
            }

            if shown_wasm == 0 {
                list = list.child(
                    text(if s.client.ext.custom_effects.is_empty() {
                        tr("settings.noCustomWasmEffectsSaved")
                    } else {
                        tr("app.noMatchWasFound")
                    })
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_muted()),
                );
            }

            section_card(tr_upper("settings.customWasmEffects"), theme, list)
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
                            .single_line()
                            .label(tr("settings.pathToNamzBlendArchive"))
                            .placeholder(tr("settings.pastePathToNamzFile"), theme.text_muted())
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
            .child(skinned_button(
                "set/col-namz-go",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.import2")),
                None,
                26.0,
                10.5,
                s.settings_col_namz_path.text.trim().is_empty(),
                |s| {
                    let p = s.settings_col_namz_path.text.trim().trim_matches('"').to_string();

                    if !p.is_empty() {
                        s.import_blend_archive_path(&p);
                        s.settings_col_namz_open = false;
                    }
                },
            ))
    } else {
        el()
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("settings.collections"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .child(library_banner)
        .child(sub_tabs)
        .child(tools_bar)
        .child(namz_bar)
        .child(body)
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
            .child(
                text(tr("common.open3"))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.accent()),
            )
    };
    let guide_card = |title: &str, body: &str| {
        col()
            .w_full()
            .padding(12.0)
            .gap(5.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(text(title).font(theme.ui_font(12.5, 700.0)).color(theme.text()))
            .child(
                text(body)
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_secondary())
                    .w_full()
                    .wrap(),
            )
    };

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("settings.help"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .child(section_card(
            tr_upper("settings.about"),
            theme,
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_args(
                        "settings.soundshedGuitar",
                        &[("version", &info.version), ("info", &info.os), ("cpu", &info.cpu)],
                    ))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.text()),
                )
                .child(
                    text(tr("settings.interfaceNativeGpuEditorRust"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_secondary()),
                ),
        ))
        .child({
            let mut topics_col = col().w_full().gap(8.0);

            for topic in ui_shared::HELP_TOPICS {
                let mut card = guide_card(tr_text(topic.title), tr_text(topic.body));

                if !topic.link_url.is_empty() {
                    let url = topic.link_url;
                    let lbl = tr_args("common.open2", &[("folderPath", &topic.link_label)]);
                    card = card.child(row().pt(4.0).child(skinned_button(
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
                        move |s| s.proto.open_url(url),
                    )));
                }

                topics_col = topics_col.child(card);
            }

            section_card(tr("settings.helpTopics"), theme, topics_col)
        })
        .child(section_card(
            tr("settings.helpResources"),
            theme,
            col()
                .w_full()
                .gap(6.0)
                .child(link_row(
                    "help/site",
                    tr("settings.soundshedGuitarWebsite"),
                    app_config::LINK_WEBSITE,
                ))
                .child(link_row(
                    "help/t3k",
                    tr("settings.tone3000NeuralCaptureCommunity"),
                    app_config::LINK_TONE3000,
                ))
                .child(link_row(
                    "help/issues",
                    tr("settings.reportAnIssueOnGithub"),
                    app_config::LINK_ISSUES,
                )),
        ))
        .child(section_card(
            tr("settings.keyboardShortcuts"),
            theme,
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr("settings.ctrlKOpenCommandPalette"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(
                    text(tr("settings.ctrlSCtrlOCtrl"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(
                    text(tr("settings.ctrlZCtrlShiftZ"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(
                    text(tr("settings.spaceBypassEnableSelectedEffect"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(
                    text(tr("settings.ctrlCtrlCtrl0Ui"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(
                    text(tr("settings.doubleClickKnobFaderReset"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(
                    text(tr("settings.rightClickEffectCardBypass"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.text_secondary()),
                ),
        ))
}

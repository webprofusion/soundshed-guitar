use super::*;

pub(super) fn build_general_tab(s: &AppState, theme: &Theme) -> El {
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
                            .child(
                                text(tr("settings.soundshedApiHealth"))
                                    .font(theme.ui_font(11.5, 600.0))
                                    .color(theme.text()),
                            )
                            .child(spacer())
                            .child(
                                text(if s.client.ext.t3k_health_status.is_empty() {
                                    tr("settings.apiHealthNotChecked")
                                } else {
                                    s.client.ext.t3k_health_status.as_str()
                                })
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_secondary()),
                            )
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
                            )),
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
                    tr("settings.checksYourModelAndIr"),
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
                            text(tr("settings.setsWhereRiffTakesAnd"))
                                .font(theme.ui_font(10.0, 400.0))
                                .color(theme.text_muted())
                                .w_full()
                                .wrap(),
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

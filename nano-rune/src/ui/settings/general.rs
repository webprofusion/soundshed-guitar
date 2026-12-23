use super::*;

pub(super) fn build_general_tab(s: &AppState, theme: &Theme) -> El {
    let features = &s.client.ext;
    col()
        .w_full()
        .gap(12.0)
        .child(tab_heading(tr("settings.softwareUpdates"), theme))
        .child(version_card(s, theme))
        .child(updates_card(s, theme))
        .children(
            features
                .feature_enabled("tone3000")
                .then(|| tab_heading(tr("common.tone30002"), theme)),
        )
        .children(features.feature_enabled("tone3000").then(|| tone3000_card(s, theme)))
        // Library Indexing is under this heading whatever is switched off.
        .child(tab_heading(tr("common.library"), theme))
        .children(
            features
                .feature_enabled("resourceLibrary")
                .then(|| export_card(s, theme)),
        )
        .child(indexing_card(s, theme))
        .children(
            features
                .feature_enabled("riffLibrary")
                .then(|| riff_storage_card(s, theme)),
        )
        .child(row().gap(8.0).flex_wrap().children([
            button(
                s,
                theme,
                "set/open-data",
                ButtonLook::Edged,
                tr("settings.openDataFolder"),
                |s| s.proto.send("openDataFolder", json!({})),
            ),
            button(
                s,
                theme,
                "set/import-arc",
                ButtonLook::Edged,
                tr("settings.importArchive"),
                |s| s.proto.import_preset_archive(),
            ),
        ]))
}

fn button(
    s: &AppState,
    theme: &Theme,
    key: &str,
    look: ButtonLook,
    label: &str,
    on: impl Fn(&mut AppState) + 'static,
) -> El {
    skinned_button(
        key,
        theme,
        &s.assets,
        look,
        None,
        Some(label),
        None,
        28.0,
        11.0,
        false,
        on,
    )
}

fn version_card(s: &AppState, theme: &Theme) -> El {
    let info = &s.client.ext.app_info;
    let mut version = info.version.clone();

    if !info.os.is_empty() {
        version.push_str(&format!(" ({} · {})", info.os, info.cpu));
    }

    section_card(
        tr_upper("settings.currentVersion"),
        theme,
        setting_row(
            tr("common.soundshedGuitar"),
            theme,
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(
                    text(version)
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
                    28.0,
                    11.0,
                    info.update_checking,
                    |s| {
                        s.client.ext.app_info.update_checking = true;
                        s.proto.check_for_updates(true);
                        s.client.set_toast(tr("settings.checkingForUpdates").to_string());
                    },
                )),
        ),
    )
}

fn updates_card(s: &AppState, theme: &Theme) -> El {
    let auto_upd = s.client.ext.setting_bool(
        app_config::APP_UPDATE_CHECK_ENABLED,
        app_config::APP_UPDATE_CHECK_ENABLED_DEFAULT,
    );
    section_card(
        tr_upper("settings.appUpdates"),
        theme,
        setting_toggle_row(
            "set/auto-upd",
            tr("settings.checkForUpdatesOnStartup"),
            tr("settings.automaticallyChecksIfANew"),
            auto_upd,
            theme,
            move |s| {
                s.proto
                    .set_app_setting(&mut s.client, app_config::APP_UPDATE_CHECK_ENABLED, json!(!auto_upd));

                // Turning it on checks now (non-forced, so avoid sticking `update_checking`
                // if the engine throttles or skips a background check).
                if !auto_upd && !s.client.ext.app_info.update_checking && !s.client.ext.app_info.update_checked {
                    s.proto.check_for_updates(false);
                }
            },
        ),
    )
}

fn tone3000_card(s: &AppState, theme: &Theme) -> El {
    let oauth = &s.client.ext.t3k_oauth;
    let signed_in = oauth.status == "connected";
    let pending = oauth.status == "pending";
    let status = if !oauth.error.is_empty() {
        oauth.error.clone()
    } else if pending {
        tr("tone3000.completeSignInInYour").to_string()
    } else if signed_in && oauth.username.is_empty() {
        tr("tone3000.signedInToTone3000Favourites").to_string()
    } else if signed_in {
        tr_args("tone3000.signedInAsFavouritesEnabled", &[("username", &oauth.username)])
    } else {
        tr("settings.notSignedInSignIn").to_string()
    };
    let account = if signed_in {
        row()
            .gap(6.0)
            .child(button(
                s,
                theme,
                "set/t3k-out",
                ButtonLook::Edged,
                tr("common.signOut2"),
                |s| {
                    s.proto.disconnect_tone3000_oauth();
                },
            ))
            .child(button(
                s,
                theme,
                "set/t3k-ref",
                ButtonLook::Edged,
                tr("common.refresh"),
                |s| {
                    s.proto.refresh_tone3000_oauth();
                },
            ))
    } else if pending {
        row()
            .gap(8.0)
            .center_y()
            .child(
                text(tr("tone3000.waitingForBrowser"))
                    .font(theme.ui_font(11.5, 500.0))
                    .color(theme.text_secondary()),
            )
            .child(button(
                s,
                theme,
                "set/t3k-cancel",
                ButtonLook::Edged,
                tr("common.cancel"),
                |s| {
                    s.proto.cancel_tone3000_oauth();
                },
            ))
    } else {
        button(
            s,
            theme,
            "set/t3k-in",
            ButtonLook::Primary,
            tr("common.signInWithTone3000"),
            |s| {
                s.proto.start_tone3000_oauth();
            },
        )
    };
    let health = s.client.ext.t3k_health_status.as_str();
    section_card(
        tr_upper("settings.tone3000Account"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_row(tr("common.account"), theme, account))
            .child(
                text(status)
                    .font(theme.ui_font(10.5, 400.0))
                    .color(if oauth.error.is_empty() {
                        theme.text_muted()
                    } else {
                        theme.error()
                    })
                    .w_full()
                    .wrap()
                    .pb(6.0),
            )
            .child(setting_row(
                tr("settings.soundshedApiHealth"),
                theme,
                button(
                    s,
                    theme,
                    "set/t3k-health",
                    ButtonLook::Edged,
                    tr("settings.checkApiHealth"),
                    |s| {
                        s.client.ext.t3k_health_status = tr("tone3000.apiHealthChecking").to_string();
                        s.proto.check_tone3000_health(&s.client);
                    },
                ),
            ))
            .children(setting_hint(
                if health.is_empty() {
                    tr("settings.apiHealthNotChecked")
                } else {
                    health
                },
                theme,
            )),
    )
}

fn export_card(s: &AppState, theme: &Theme) -> El {
    let all = s.library_export_all;
    let labels = [
        tr("settings.onlyResourcesUsedByPresets"),
        tr("settings.allResourcesInLibrary"),
    ];
    let scope = dropdown(
        "set/export-scope",
        s,
        theme,
        labels[usize::from(all)],
        None,
        30.0,
        labels
            .iter()
            .enumerate()
            .map(|(i, l)| DropdownItem::new(*l, all == (i == 1)))
            .collect(),
        |s, i| s.library_export_all = i == 1,
    );
    let export = row()
        .gap(8.0)
        .center_y()
        .child(button(
            s,
            theme,
            "set/export-lib",
            ButtonLook::Primary,
            tr("settings.exportLibrary"),
            |s| {
                let resources = if s.library_export_all { "all" } else { "used" };
                s.proto.send("exportLibraryArchive", json!({ "resources": resources }));
            },
        ))
        .child(
            text(".soundshed-library.zip")
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.text_secondary()),
        );
    let control = if s.is_narrow() {
        col().w_full().gap(6.0).child(scope.w_full()).child(export)
    } else {
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(scope.w(0.0).grow(1.0).min_w(0.0).max_w(420.0))
            .child(export)
    };
    section_card(
        tr_upper("settings.exportPresetsBlends"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_row(tr("settings.resources"), theme, control))
            .children(setting_hint(tr("settings.exportsYourPresetsAndEvery"), theme)),
    )
}

fn indexing_card(s: &AppState, theme: &Theme) -> El {
    let on = s.client.ext.setting_bool(
        app_config::RESOURCES_FOLDER_BROWSER_ACTIVE_INDEXING,
        app_config::RESOURCES_FOLDER_BROWSER_ACTIVE_INDEXING_DEFAULT,
    );
    section_card(
        tr_upper("settings.libraryIndexing"),
        theme,
        setting_toggle_row(
            "set/active-idx",
            tr("settings.activeIndexing"),
            tr("settings.checksYourModelAndIr"),
            on,
            theme,
            move |s| {
                s.proto.set_app_setting(
                    &mut s.client,
                    app_config::RESOURCES_FOLDER_BROWSER_ACTIVE_INDEXING,
                    json!(!on),
                )
            },
        ),
    )
}

fn save_riff_path(s: &mut AppState) {
    let p = s.riff_library_path_edit.text.trim().to_string();
    s.proto.set_riff_library_path(&p);
    s.client.set_toast(tr("settings.updatedRiffLibraryFolder").to_string());
}

fn riff_storage_card(s: &AppState, theme: &Theme) -> El {
    let field = row().h(30.0).px(8.0).center_y().radius(6.0).fill(theme.input());
    let field = field.border(1.0, theme.border()).child(
        text_input(&s.riff_library_path_edit, theme.ui_font(11.0, 500.0))
            .single_line()
            .label(tr("settings.libraryPath"))
            .color(theme.text())
            .grow(1.0)
            .min_w(0.0)
            .on_edit(|s: &mut AppState| &mut s.riff_library_path_edit)
            .on_submit(|s: &mut AppState, _tx| save_riff_path(s)),
    );
    let buttons = row()
        .gap(6.0)
        .child(button(
            s,
            theme,
            "set/riff-path-save",
            ButtonLook::Primary,
            tr("common.setPath"),
            save_riff_path,
        ))
        .child(button(
            s,
            theme,
            "set/riff-path-ref",
            ButtonLook::Edged,
            tr("common.refresh"),
            |s| s.proto.get_riff_library(),
        ));
    let control = if s.is_narrow() {
        col().w_full().gap(6.0).child(field.w_full()).child(buttons)
    } else {
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(field.w(0.0).grow(1.0).min_w(0.0))
            .child(buttons)
    };
    section_card(
        tr_upper("settings.riffLibraryStorage"),
        theme,
        col()
            .w_full()
            .gap(6.0)
            .child(setting_row(tr("settings.libraryPath"), theme, control))
            .children(setting_hint(tr("settings.setsWhereRiffTakesAnd"), theme)),
    )
}

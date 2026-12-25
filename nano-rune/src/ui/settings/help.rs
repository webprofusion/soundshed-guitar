use super::general::button;
use super::*;

pub(super) fn build_help_tab(s: &AppState, theme: &Theme) -> El {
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
    let topics = ui_shared::HELP_TOPICS.iter().map(|topic| {
        let url = topic.link_url;
        let link = (!url.is_empty()).then(|| {
            text(topic.link_label)
                .key(format!("help/topic-link/{}", topic.id))
                .role("link")
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.proto.open_url(url))
        });
        section_card(
            &tr_text(topic.title).to_uppercase(),
            theme,
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text(tr_text(topic.body))
                        .font(theme.ui_font(12.0, 400.0))
                        .color(theme.text_secondary())
                        .w_full()
                        .wrap(),
                )
                .children(link),
        )
    });

    col()
        .w_full()
        .gap(12.0)
        .child(
            text(tr("settings.help"))
                .font(theme.title_font(16.0))
                .color(theme.text()),
        )
        .children(topics)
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
        .child(section_card(tr_upper("settings.about"), theme, about(s, theme)))
}

/// The version, and whether there is a newer one or the online tones can be reached.
fn about(s: &AppState, theme: &Theme) -> El {
    let info = &s.client.ext.app_info;
    let mut version = if info.version.is_empty() {
        tr("common.unknown")
    } else {
        &info.version
    }
    .to_string();

    if !info.os.is_empty() {
        version.push_str(&format!(" ({} · {})", info.os, info.cpu));
    }

    let update_label = if info.update_checking {
        tr("settings.checking")
    } else {
        tr("settings.checkForUpdates")
    };
    let version = row()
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
            Some(update_label),
            None,
            28.0,
            11.0,
            info.update_checking,
            |s| {
                s.client.ext.app_info.update_checking = true;
                s.proto.check_for_updates(true);
                s.client.set_toast(tr("settings.checkingForUpdates").to_string());
            },
        ));
    let health = s.client.ext.t3k_health_status.as_str();
    let check = button(
        s,
        theme,
        "set/t3k-health",
        ButtonLook::Edged,
        tr("settings.checkApiHealth"),
        |s| {
            s.client.ext.t3k_health_status = tr("tone3000.apiHealthChecking").to_string();
            s.proto.check_tone3000_health(&s.client);
        },
    );
    let card = col()
        .w_full()
        .gap(6.0)
        .child(setting_row(tr("settings.currentVersion"), theme, version));

    if !s.client.ext.feature_enabled("onlineTones") {
        return card;
    }

    card.child(setting_row(tr("settings.soundshedApiHealth"), theme, check))
        .children(setting_hint(
            if health.is_empty() {
                tr("settings.apiHealthNotChecked")
            } else {
                health
            },
            theme,
        ))
}

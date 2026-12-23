use super::*;

pub(super) fn build_help_tab(s: &AppState, theme: &Theme) -> El {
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

use super::*;

pub(super) fn build_practice_tablature_tab(
    s: &AppState,
    theme: &Theme,
    pt: &crate::model_ext::PracticeToolState,
) -> El {
    let staves = pt.tab_staves.as_str();
    let has_tab = !pt.tab_data_base64.is_empty();
    let mut toolbar = row().w_full().center_y().gap(8.0).flex_wrap().child(skinned_button(
        "pt/open-tab",
        theme,
        &s.assets,
        ButtonLook::Primary,
        Some("ui-folder"),
        Some(tr("common.openTab")),
        None,
        26.0,
        11.0,
        false,
        |s| {
            s.proto.practice_cmd("browsePracticeToolTab", json!({}));
        },
    ));

    if has_tab && pt.tab_tracks.len() > 1 {
        let track_label = pt
            .tab_tracks
            .get(pt.tab_track_idx)
            .cloned()
            .unwrap_or_else(|| tr("practice.track1").to_string());
        let items: Vec<DropdownItem> = pt
            .tab_tracks
            .iter()
            .enumerate()
            .map(|(i, name)| DropdownItem::new(name.clone(), i == pt.tab_track_idx))
            .collect();
        toolbar = toolbar.child(dropdown(
            "pt/tab-track",
            s,
            theme,
            &track_label,
            Some(170.0),
            26.0,
            items,
            |s, idx| {
                s.client.ext.practice.tab_track_idx = idx;
            },
        ));
    }

    let stave_btn = |key: &str, mode: &'static str, lbl: &'static str| {
        skinned_button(
            key,
            theme,
            &s.assets,
            if staves == mode {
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
                s.client.ext.practice.tab_staves = mode.to_string();
                s.proto
                    .set_app_setting(&mut s.client, app_config::PRACTICE_TOOL_TAB_STAVES, json!(mode));
            },
        )
    };
    toolbar = toolbar
        .child(stave_btn("pt/st-tab", "tab", tr("common.tab")))
        .child(stave_btn("pt/st-both", "scoretab", tr("jam.scoreTab")))
        .child(stave_btn("pt/st-score", "score", tr("jam.score")));

    if has_tab {
        toolbar = toolbar
            .child(
                text(pt.tab_file_name.as_str())
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_secondary())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                skinned_button(
                    "pt/close-tab",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    10.5,
                    false,
                    |s| {
                        let p = &mut s.client.ext.practice;
                        p.tab_id.clear();
                        p.tab_file_name.clear();
                        p.tab_data_base64.clear();
                        p.tab_data_len = 0;
                        p.tab_tracks.clear();
                        p.tab_track_idx = 0;
                        p.tab_error.clear();
                        s.practice_tab_sync.viewport = None;
                        s.sync_practice_tab_bounds();
                    },
                )
                .help(tr("practice.closeTablature")),
            );
    }

    let mut tab_col = col().w_full().gap(10.0).child(toolbar);

    if !pt.tab_error.is_empty() {
        tab_col = tab_col.child(
            text(pt.tab_error.as_str())
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.error())
                .w_full()
                .wrap(),
        );
    }

    if has_tab {
        let tab_h = (s.viewport[1] - 430.0).clamp(340.0, 540.0);
        let fallback_msg = if pt.tab_webview_unavailable {
            tr("jam.theScoreItsPlaybackCursor").to_string()
        } else {
            tr_args("practice.loading", &[("fileName", &pt.tab_file_name)])
        };
        let slot = el()
            .key("pt/tab-viewport")
            .w_full()
            .h(tab_h)
            .center()
            .radius(8.0)
            .fill(argb(0xFFFDFDFB))
            .border(1.0, theme.border())
            .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
                s.practice_tab_sync.viewport = Some(r);
                s.sync_practice_tab_bounds();
                tx.live_only();
            })
            .child(
                text(fallback_msg)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(argb(0xFF505864))
                    .wrap(),
            );
        tab_col = tab_col.child(slot);
    } else {
        tab_col = tab_col.child(
            row()
                .w_full()
                .padding(12.0)
                .radius(8.0)
                .fill(set_alpha(theme.text(), 0.04))
                .child(
                    text(tr("practice.openAGuitarProGp"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted())
                        .w_full()
                        .wrap(),
                ),
        );
    }

    tab_col
}

pub(super) fn build_practice_links_tab(s: &AppState, theme: &Theme) -> El {
    // Per-project Practice Links stored inside `practiceTool.projects[].links` (synced with WebView/Nano Q)
    let proj_links = crate::practice_projects::selected_project_links(s);
    let has_proj = !s.pt_project_sel.is_empty();
    let mut lcol = col().w_full().gap(8.0).child(
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(
                row()
                    .w(180.0)
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.jam_practice_link_title, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("jam.linkTitle"))
                            .placeholder(tr("jam.titleEGLessonTab"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.jam_practice_link_title),
                    ),
            )
            .child(
                row()
                    .grow(1.0)
                    .h(26.0)
                    .px(8.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.jam_practice_link_url, theme.ui_font(11.0, 400.0))
                            .single_line()
                            .label(tr("jam.linkUrl"))
                            .placeholder("https://…", theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.jam_practice_link_url),
                    ),
            )
            .child(skinned_button(
                "pt/lnk-add",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-plus"),
                Some(tr("common.addLink")),
                None,
                26.0,
                10.0,
                !has_proj || s.jam_practice_link_url.text.trim().is_empty(),
                |s| {
                    let raw_url = s.jam_practice_link_url.text.trim().to_string();

                    if !raw_url.is_empty() {
                        let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
                            raw_url
                        } else {
                            format!("https://{raw_url}")
                        };
                        let title = s.jam_practice_link_title.text.trim().to_string();
                        let title = if title.is_empty() { url.clone() } else { title };
                        s.add_practice_project_link(title, url);
                        s.jam_practice_link_title = crate::text_field::TextEdit::new("");
                        s.jam_practice_link_url = crate::text_field::TextEdit::new("");
                    }
                },
            )),
    );

    for (i, (lid, t, u)) in proj_links.iter().enumerate() {
        let u_open = u.clone();
        let t_rm = t.clone();
        let lid_rm = lid.clone();
        lcol = lcol.child(
            row()
                .key(format!("pt/lnk/{i}"))
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(t.as_str())
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text())
                                .truncate(),
                        )
                        .child(
                            text(u.as_str())
                                .font(theme.ui_font(9.5, 400.0))
                                .color(theme.text_muted())
                                .truncate(),
                        ),
                )
                .child(skinned_button(
                    &format!("pt/lnk-open/{i}"),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.open3")),
                    None,
                    22.0,
                    10.0,
                    false,
                    move |s| s.proto.open_url(&u_open),
                ))
                .child(skinned_button(
                    &format!("pt/lnk-rm/{i}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-trash"),
                    None,
                    Some(22.0),
                    22.0,
                    10.0,
                    false,
                    move |s| {
                        s.ask_confirm(
                            tr("practice.removeLink"),
                            tr_args("practice.removeTheLinkFromThis", &[("link", &t_rm)]),
                            tr("common.delete"),
                            ConfirmAction::DeletePracticeLink(lid_rm.clone()),
                        );
                    },
                )),
        );
    }

    if !has_proj || proj_links.is_empty() {
        lcol = lcol.child(
            row()
                .w_full()
                .padding(12.0)
                .radius(8.0)
                .fill(set_alpha(theme.text(), 0.04))
                .child(
                    text(if !has_proj {
                        tr("jam.saveOrSelectAPractice")
                    } else {
                        tr("practice.noLinksForThisProject")
                    })
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_muted())
                    .w_full()
                    .wrap(),
                ),
        );
    }

    lcol
}

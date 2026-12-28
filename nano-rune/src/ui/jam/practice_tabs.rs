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
        toolbar = toolbar.child(
            dropdown(
                "pt/tab-track",
                s,
                theme,
                &track_label,
                Some(170.0),
                26.0,
                items,
                AppState::choose_practice_tab_track,
            )
            .help(tr("common.track")),
        );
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
                    AppState::close_practice_tab,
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
            // Linux has no web UI to open it in either.
            if cfg!(target_os = "linux") {
                tr("jam.scoresNotOnLinuxYet").to_string()
            } else {
                tr("jam.theScoreItsPlaybackCursor").to_string()
            }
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

/// Links kept with the picked project (`practiceTool/projectLinksPanel.ts`).
pub(super) fn build_practice_links_tab(s: &AppState, theme: &Theme) -> El {
    use crate::practice_projects::{MAX_LINKS, selected_project_links, selected_project_name};

    let project = selected_project_name(s);
    let links = selected_project_links(s);
    let off = project.is_none();

    let hint = match &project {
        Some(name) => tr_args("practice.linksAreKeptWithAs", &[("name", name)]),
        None => tr("practice.saveTheTrackAsA").to_string(),
    };

    let field = |w: f32, grow: f32, edit: &crate::text_field::TextEdit, label: &str, placeholder: &str, url: bool| {
        let frame = row()
            .w(w)
            .grow(grow)
            .min_w(140.0)
            .h(28.0)
            .px(8.0)
            .center_y()
            .radius(5.0)
            .fill(theme.input())
            .border(1.0, theme.border_medium());

        if off {
            return frame.opacity(0.5).child(
                text(placeholder)
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.text_muted())
                    .truncate(),
            );
        }

        frame.child(
            text_input(edit, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(label)
                .help(label)
                .placeholder(placeholder, theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(move |s: &mut AppState| {
                    if url {
                        &mut *s.jam_practice_link_url
                    } else {
                        &mut *s.jam_practice_link_title
                    }
                })
                .on_submit(|s: &mut AppState, _tx| s.add_practice_project_link()),
        )
    };
    let mut list = col()
        .w_full()
        .gap(8.0)
        .child(
            text(hint)
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .flex_wrap()
                .child(field(
                    180.0,
                    0.0,
                    &s.jam_practice_link_title,
                    tr("jam.linkTitle"),
                    tr("common.titleOptional"),
                    false,
                ))
                .child(field(
                    200.0,
                    1.0,
                    &s.jam_practice_link_url,
                    tr("jam.linkUrl"),
                    tr("jam.httpsEGTheTablature"),
                    true,
                ))
                .child(skinned_button(
                    "pt/lnk-add",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.addLink")),
                    None,
                    28.0,
                    11.0,
                    off || s.jam_practice_link_url.text.trim().is_empty() || links.len() >= MAX_LINKS,
                    AppState::add_practice_project_link,
                )),
        );

    if links.is_empty() && !off {
        list = list.child(
            text(tr("practice.noLinksForThisProject"))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap()
                .py(8.0),
        );
    }

    for (i, link) in links.into_iter().enumerate() {
        let (url, id, label) = (link.url.clone(), link.id, link.label.clone());
        list = list.child(
            row()
                .key(format!("pt/lnk/{i}"))
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(10.0)
                .center_y()
                .radius(6.0)
                .fill(set_alpha(theme.text(), 0.04))
                .border(1.0, theme.border())
                .child(
                    text(link.label)
                        .font(theme.ui_font(12.0, 600.0))
                        .color(theme.accent())
                        .truncate()
                        .key(format!("pt/lnk-open/{i}"))
                        .role("link")
                        .focusable(true)
                        .cursor(Cursor::Pointer)
                        .help(link.url.as_str())
                        .on_press(move |s: &mut AppState| s.proto.open_url(&url)),
                )
                .child(
                    text(link.url)
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted())
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    skinned_button(
                        &format!("pt/lnk-rm/{i}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(22.0),
                        22.0,
                        9.0,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("practice.removeLink"),
                                tr_args("practice.removeTheLinkFromThis", &[("link", &label)]),
                                tr("common.remove"),
                                ConfirmAction::DeletePracticeLink(id.clone()),
                            );
                        },
                    )
                    .help(tr("practice.removeLink")),
                ),
        );
    }

    list
}

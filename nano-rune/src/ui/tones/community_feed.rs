use super::*;

pub(super) fn append_community_feed(
    s: &AppState,
    theme: &Theme,
    above: bool,
    show_search_toolbar: bool,
    is_searching: bool,
    mut feed: El,
) -> El {
    if s.client.ext.community_loading && s.client.ext.community_items.is_empty() {
        feed = feed.child(
            el().w_full().py(40.0).center().child(
                text(tr("tones.loadingCommunityTones"))
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_muted()),
            ),
        );
    } else if !s.client.ext.community_error.is_empty() {
        feed = feed.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.error())
                .child(
                    text(tr_args(
                        "tones.couldNotReachToneSharing",
                        &[("communityError", &s.client.ext.community_error)],
                    ))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.error()),
                )
                .child(
                    text(tr("tones.checkYourInternetConnectionOr"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted())
                        .w_full()
                        .wrap(),
                )
                .child(row().pt(4.0).child(skinned_button(
                    "com/retry",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-refresh"),
                    Some(tr("common.retry")),
                    None,
                    28.0,
                    11.0,
                    false,
                    community::refetch_community,
                ))),
        );
    } else if s.client.ext.community_items.is_empty() {
        let signed_in = s.client.ext.community_user.is_some()
            || !s
                .client
                .ext
                .setting_str(app_config::TONE_SHARING_SESSION_ID, "")
                .is_empty();
        let q_trim = s.tones_community_search_executed.trim();
        let tag_trim = s.client.ext.community_tag_filter.trim();
        let is_unfiltered_browse = matches!(
            s.tones_community_section,
            CommunitySection::Presets | CommunitySection::Packs
        ) && q_trim.is_empty()
            && tag_trim.is_empty();
        let empty_msg = if s.tones_community_section == CommunitySection::MyContent && !signed_in {
            tr("toneSharing.signInToViewYour").to_string()
        } else if s.tones_community_section == CommunitySection::Installed {
            tr("toneSharing.noInstalledPacksYetImport").to_string()
        } else if is_unfiltered_browse {
            tr("tones.browseCommunityGuitarPresetsPacks").to_string()
        } else if s.tones_community_section == CommunitySection::Presets && (!q_trim.is_empty() || !tag_trim.is_empty())
        {
            let q_part = if q_trim.is_empty() {
                String::new()
            } else {
                format!(" \"{q_trim}\"")
            };
            let t_part = if tag_trim.is_empty() {
                String::new()
            } else {
                format!(" ({tag_trim})")
            };
            tr_args(
                "toneSharing.noCommunityPresetsMatch",
                &[("searchQuery", &q_part), ("tagFilter", &t_part)],
            )
        } else {
            tr("app.noMatchWasFound").to_string()
        };
        let mut empty_col = col().w_full().py(40.0).items_center().gap(10.0).child(
            text(empty_msg)
                .font(theme.ui_font(12.5, 500.0))
                .color(theme.text_secondary())
                .wrap(),
        );

        if is_unfiltered_browse {
            empty_col = empty_col.child(skinned_button(
                "com/load-now",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("tones.loadCommunityFeed")),
                None,
                30.0,
                11.5,
                false,
                |s| {
                    s.proto.fetch_community(&mut s.client, "items", "");
                },
            ));
        }

        feed = feed.child(empty_col);
    } else {
        let cols = if s.tones_community_list_view {
            1
        } else {
            let avail_w = s.viewport[0] - if above { 40.0 } else { 260.0 };
            (avail_w / 220.0).floor().clamp(1.0, 5.0) as usize
        };
        let installed_lookup = InstalledToneSharing::build(
            s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS),
            &s.client.preset_list,
        );

        let build_item_card = |item: &crate::model_ext::CommunityItem| -> El {
            community_card::build_community_item_card(s, theme, &installed_lookup, item)
        };
        let emit_grid = |mut acc: El, items: &[&crate::model_ext::CommunityItem]| -> El {
            let cards: Vec<El> = items.iter().map(|it| build_item_card(it)).collect();
            let mut iter = cards.into_iter();

            loop {
                let mut r = row().w_full().gap(10.0);
                let mut n = 0;

                for _ in 0..cols {
                    if let Some(c) = iter.next() {
                        r = r.child(c);
                        n += 1;
                    }
                }

                if n == 0 {
                    break;
                }

                for _ in n..cols {
                    r = r.child(el().grow(1.0).min_w(0.0));
                }

                acc = acc.child(r);
            }

            acc
        };

        let section_header = |heading: &str, with_refresh: bool| -> El {
            let mut hdr = row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(heading)
                        .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                )
                .child(spacer());

            if with_refresh && !show_search_toolbar {
                hdr = hdr.child(
                    skinned_button(
                        "com/sec-refresh",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-refresh"),
                        None,
                        Some(26.0),
                        26.0,
                        10.5,
                        s.client.ext.community_loading,
                        move |s| {
                            refetch_community(s);
                        },
                    )
                    .help(tr("tones.refreshCommunityFeed")),
                );
            }

            hdr
        };

        if s.tones_community_section == CommunitySection::MyContent {
            // My Content: split Presets vs Packs into distinct sections like WebView
            let my_presets: Vec<&crate::model_ext::CommunityItem> = s
                .client
                .ext
                .community_items
                .iter()
                .filter(|i| !i.kind.eq_ignore_ascii_case("pack"))
                .collect();
            let my_packs: Vec<&crate::model_ext::CommunityItem> = s
                .client
                .ext
                .community_items
                .iter()
                .filter(|i| i.kind.eq_ignore_ascii_case("pack"))
                .collect();

            if !my_presets.is_empty() {
                feed = feed.child(section_header(tr_upper("toneSharing.myPresetsOnToneSharing"), true));
                feed = emit_grid(feed, &my_presets);
            }

            if !my_packs.is_empty() {
                feed = feed.child(section_header(
                    tr_upper("toneSharing.myPacksOnToneSharing"),
                    my_presets.is_empty(),
                ));
                feed = emit_grid(feed, &my_packs);
            }
        } else {
            let heading = match s.tones_community_section {
                CommunitySection::Packs => tr_upper("common.latestPacks"),
                CommunitySection::Installed => tr_upper("common.installedPacks"),
                _ if is_searching => tr_upper("common.searchResults"),
                _ => tr_upper("common.communityPresets"),
            };

            let all_items: Vec<&crate::model_ext::CommunityItem> = s.client.ext.community_items.iter().collect();
            feed = feed.child(section_header(heading, true));
            feed = emit_grid(feed, &all_items);
        }
    }

    feed
}

/// Pinned Community Load More footer (always visible under the scroll area, matching WebView `A4-05`).
pub(super) fn build_community_load_more_footer(s: &AppState, theme: &Theme) -> Option<El> {
    if s.client.ext.community_items.is_empty() || s.tones_community_section == CommunitySection::Installed {
        return None;
    }

    let loaded_cnt = s.client.ext.community_items.len();
    let has_more = s.client.ext.community_has_more;
    let loading = s.client.ext.community_loading;
    Some(
        row()
            .w_full()
            .pt(6.0)
            .justify_center()
            .center_y()
            .gap(10.0)
            .children(has_more.then(|| {
                skinned_button(
                    "com/next-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(if loading {
                        tr("common.loading")
                    } else {
                        tr("common.loadMore")
                    }),
                    None,
                    28.0,
                    11.0,
                    loading,
                    |s| {
                        s.client.ext.community_page += 1;
                        let sec = s.tones_community_section.wire_key();
                        let q = s.tones_community_search.text.clone();
                        s.proto.fetch_community(&mut s.client, sec, &q);
                    },
                )
            }))
            .child(
                text(format!("{} {}", loaded_cnt, tr("common.loaded").to_ascii_lowercase()))
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_muted()),
            ),
    )
}

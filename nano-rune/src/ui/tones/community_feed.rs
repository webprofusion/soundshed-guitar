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
            el().w_full().py(8.0).child(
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
        let signed_in = s.is_signed_in_to_sharing();
        let q_trim = s.tones_community_search_executed.trim();
        let tag_trim = s.client.ext.community_tag_filter.trim();
        let is_unfiltered_browse = matches!(
            s.tones_community_section,
            CommunitySection::Presets | CommunitySection::Packs
        ) && q_trim.is_empty()
            && tag_trim.is_empty();
        let empty_msg = if s.tones_community_section == CommunitySection::MyContent && !signed_in {
            tr("toneSharing.signInToViewYour").to_string()
        } else if matches!(
            s.tones_community_section,
            CommunitySection::MyContent | CommunitySection::Review
        ) {
            tr("library.noContentYetPublishThe").to_string()
        } else if s.tones_community_section == CommunitySection::Installed {
            tr("toneSharing.noInstalledPacksYetImport").to_string()
        } else if is_unfiltered_browse {
            tr("library.noContentYetPublishThe").to_string()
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
                tr_args("toneSharing.withTheTag", &[("tagFilter", &tag_trim)])
            };
            tr_args(
                "toneSharing.noCommunityPresetsMatch",
                &[("searchQuery", &q_part), ("tagFilter", &t_part)],
            )
        } else {
            tr("app.noMatchWasFound").to_string()
        };
        feed = feed.child(
            text(empty_msg)
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.text_secondary())
                .w_full()
                .wrap(),
        );
    } else {
        let cols = if s.tones_community_list_view {
            1
        } else {
            // The page's padding, and the menu beside it.
            community_card::card_columns(s.viewport[0] - if above { 28.0 } else { 248.0 })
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

            if with_refresh && !show_search_toolbar && !s.is_phone() {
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

        let review = s.tones_community_section == CommunitySection::Review;

        if review || s.tones_community_section == CommunitySection::MyContent {
            let (packs, presets): (Vec<_>, Vec<_>) = s.client.ext.community_items.iter().partition(|i| i.is_pack());
            let headings = if review {
                [
                    "toneSharing.presetsAwaitingApproval",
                    "toneSharing.packsAwaitingApproval",
                ]
            } else {
                ["toneSharing.myPresetsOnToneSharing", "toneSharing.myPacksOnToneSharing"]
            };
            let mut first = true;

            for (heading, items) in headings.into_iter().zip([presets, packs]) {
                if !items.is_empty() {
                    feed = feed.child(section_header(tr_upper(heading), first));
                    feed = emit_grid(feed, &items);
                    first = false;
                }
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

/// The bar under the feed: more presets to add to the list, or the packs a page at a time.
pub(super) fn build_community_load_more_footer(s: &AppState, theme: &Theme) -> Option<El> {
    let section = s.tones_community_section;
    let ext = &s.client.ext;

    if ext.community_items.is_empty() || !matches!(section, CommunitySection::Presets | CommunitySection::Packs) {
        return None;
    }

    let (loading, more, page) = (ext.community_loading, ext.community_has_more, ext.community_page.max(1));
    let button = |key: &str, label: &'static str, disabled: bool, step: i32| {
        skinned_button(
            key,
            theme,
            &s.assets,
            ButtonLook::Edged,
            None,
            Some(tr(if loading { "common.loading2" } else { label })),
            None,
            28.0,
            11.0,
            loading || disabled,
            move |s| {
                s.client.ext.community_page = (s.client.ext.community_page + step).max(1);
                let section = s.tones_community_section.wire_key();
                let query = s.tones_community_search.text.clone();
                s.proto.fetch_community(&mut s.client, section, &query);
            },
        )
    };
    let mut bar = row().w_full().pt(6.0).justify_center().center_y().gap(10.0);
    let count = ext.community_items.len();
    let label = if section == CommunitySection::Packs {
        bar = bar
            .child(button("com/prev-p", "common.previous", page <= 1, -1))
            .child(button("com/next-p", "common.next", !more, 1));
        let end = if more { "" } else { " · end of results" };
        tr_args("common.page2", &[("page", &page), ("totalPages", &end)])
    } else {
        bar = bar.child(button("com/next-p", "common.loadMore", !more, 1));

        if more {
            tr_args("toneSharing.loaded", &[("count", &count)])
        } else {
            tr_args("toneSharing.loadedEndOfResults", &[("loadedCount", &count)])
        }
    };
    Some(bar.child(text(label).font(theme.ui_font(11.0, 500.0)).color(theme.text_muted())))
}

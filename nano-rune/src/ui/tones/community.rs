use super::*;

pub(super) fn refetch_community(s: &mut AppState) {
    s.client.ext.community_page = 1;
    let sec = s.tones_community_section.wire_key();
    let q = s.tones_community_search.text.clone();
    s.tones_community_search_executed = q.clone();
    s.tones_community_search_last_seen = q.clone();
    s.tones_community_search_changed_at = None;
    s.proto.fetch_community(&mut s.client, sec, &q);
}

pub(super) fn build_community_tab(s: &AppState, theme: &Theme) -> El {
    let above = !s.is_wide();
    let nav_item = |sec: CommunitySection, label: &'static str| {
        let active = s.tones_community_section == sec;
        let tab = row()
            .key(format!("com/nav/{}", sec.as_usize()))
            .h(34.0)
            .px(12.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_community_section = sec;
                s.client.ext.community_page = 1;
                let q = s.tones_community_search.text.clone();
                s.proto.fetch_community(&mut s.client, sec.wire_key(), &q);
            })
            .child(
                text(label)
                    .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.text() }),
            );

        if above { tab } else { tab.w_full() }
    };

    let signed_in = s.client.ext.community_user.is_some()
        || !s
            .client
            .ext
            .setting_str(app_config::TONE_SHARING_SESSION_ID, "")
            .is_empty();
    let acct_label = if !s.client.ext.community_account_name.is_empty() {
        s.client.ext.community_account_name.as_str()
    } else if signed_in {
        tr("common.signedIn")
    } else {
        tr("tones.browseAsGuest")
    };

    // sharing-panel.html: account chip, section nav, + Create Pack, Cards | List, share hint.
    let build_account = || {
        if signed_in {
            let parts = if above {
                row().min_w(0.0).gap(6.0).center_y()
            } else {
                col().w_full().gap(6.0)
            };
            let part = |part: El| if above { part } else { part.w_full() };
            let acct_chip = part(row())
                .key("com/profile")
                .role("button")
                .focusable(true)
                .max_w(if above { 160.0 } else { f32::INFINITY })
                .h(30.0)
                .px(12.0)
                .gap(6.0)
                .center()
                .radius(15.0)
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.45))
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .help(tr("common.profile"))
                .on_press(|s: &mut AppState| {
                    let (dn, bio) = s
                        .client
                        .ext
                        .community_user
                        .as_ref()
                        .map(|u| (u.display_name.clone(), u.bio.clone()))
                        .unwrap_or_else(|| (s.client.ext.community_account_name.clone(), String::new()));
                    s.ts_profile_name = crate::text_field::TextEdit::new(&dn);
                    s.ts_profile_bio = crate::text_field::TextEdit::new(&bio);
                    s.ts_profile_modal_open = true;
                })
                .child(
                    text(acct_label)
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.accent())
                        .truncate(),
                );
            let pub_btn = skinned_button(
                "com/publish-open",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-share"),
                Some(tr("common.publish")),
                None,
                28.0,
                10.5,
                false,
                |s| {
                    open_publish_modal(s);
                },
            );
            parts
                .child(acct_chip)
                .child(if above { pub_btn } else { pub_btn.w_full() })
        } else {
            let button = row()
                .key("com/signin-open")
                .role("button")
                .focusable(true)
                .px(18.0)
                .h(30.0)
                .center()
                .radius(15.0)
                .fill(theme.tab_bg())
                .border(1.0, theme.border_medium())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    s.ts_auth_modal_open = true;
                    s.client.ext.community_auth_step = "email".to_string();
                    s.client.ext.community_auth_error.clear();
                })
                .child(
                    text(tr("common.signIn"))
                        .font(theme.ui_font(11.5, 600.0))
                        .color(theme.text()),
                );

            if above { button } else { button.w_full() }
        }
    };
    let account = if above {
        as_icons(build_account)
    } else {
        build_account()
    };
    let create_pack_btn = skinned_button(
        "com/new-pack",
        theme,
        &s.assets,
        ButtonLook::Edged,
        None,
        Some(tr("common.createPack2")),
        None,
        30.0,
        11.0,
        !signed_in,
        |s| {
            s.ts_pack_edit_id.clear();
            s.ts_pack_title = crate::text_field::TextEdit::new("");
            s.ts_pack_desc = crate::text_field::TextEdit::new("");
            s.ts_pack_modal_open = true;
        },
    )
    .help(if signed_in {
        tr("common.createPack")
    } else {
        tr("toneSharing.signInToCreatePacks")
    });
    let layout_btn = |key: &'static str, icon: &'static str, label: &'static str, list: bool| {
        let active = s.tones_community_list_view == list;
        let button = row()
            .key(key)
            .role("button")
            .focusable(true)
            .h(28.0)
            .gap(6.0)
            .center()
            .radius(7.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    set_alpha(theme.accent(), 0.45)
                } else {
                    Color::TRANSPARENT
                },
            )
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_community_list_view = list;
                s.proto.set_app_setting(
                    &mut s.client,
                    app_config::TONE_SHARING_FEED_LAYOUT,
                    json!(if list { "list" } else { "cards" }),
                );
            })
            .child(icon_el(
                &s.assets,
                icon,
                12.0,
                if active { theme.accent() } else { theme.text_secondary() },
            ));

        if above {
            button.w(30.0).label(label).help(label)
        } else {
            button
                .grow(1.0)
                .child(text(label).font(theme.ui_font(11.0, 600.0)).color(if active {
                    theme.accent()
                } else {
                    theme.text_secondary()
                }))
        }
    };
    let layouts = row()
        .padding(3.0)
        .gap(3.0)
        .radius(9.0)
        .fill(set_alpha(theme.text(), 0.04))
        .border(1.0, theme.border())
        .child(layout_btn("com/view-cards", "ui-grid", tr("common.cards"), false))
        .child(layout_btn("com/view-list", "ui-list", tr("common.list"), true));
    let tabs = vec![
        nav_item(CommunitySection::Presets, tr("common.presets")),
        nav_item(CommunitySection::Packs, tr("common.packs")),
        nav_item(CommunitySection::Installed, tr("common.installed")),
        nav_item(CommunitySection::MyContent, tr("common.myContent")),
    ];
    let sidebar = if above {
        let strip = tab_strip(
            "com/tabs",
            format!("com/nav/{}", s.tones_community_section.as_usize()),
            tabs,
        );
        let menu = col().w_full().px(10.0).py(6.0).gap(6.0);

        if s.is_narrow() {
            menu.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(account)
                    .child(spacer())
                    .child(layouts),
            )
            .child(strip)
        } else {
            let strip = col().w(0.0).grow(1.0).min_w(0.0).child(strip);
            menu.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(account)
                    .child(strip)
                    .child(create_pack_btn)
                    .child(layouts),
            )
        }
    } else {
        col()
            .w(220.0)
            .h_full()
            .px(24.0)
            .pr(12.0)
            .pt(14.0)
            .gap(6.0)
            .child(account)
            .child(el().h(4.0))
            .children(tabs)
            .child(el().h(4.0))
            .child(create_pack_btn.w_full())
            .child(el().h(2.0))
            .child(layouts.w_full())
            .child(
                col()
                    .w_full()
                    .mt(6.0)
                    .padding(10.0)
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(
                        text(tr("common.shareAPresetIn3"))
                            .font(theme.ui_font(11.0, 400.0))
                            .color(theme.text_secondary())
                            .w_full()
                            .wrap(),
                    ),
            )
    };

    let refetch = refetch_community;
    let mut tags_sorted: Vec<String> = ui_shared::STANDARD_PRESET_TAGS.iter().map(|t| t.to_string()).collect();
    tags_sorted.sort();
    let cur_tag = s.client.ext.community_tag_filter.clone();
    let tag_cur = tags_sorted.iter().position(|t| t.eq_ignore_ascii_case(&cur_tag));
    let mut tag_items = vec![DropdownItem::new(tr("common.allTags"), tag_cur.is_none())];
    tag_items.extend(
        tags_sorted
            .iter()
            .enumerate()
            .map(|(i, t)| DropdownItem::new(t.clone(), tag_cur == Some(i))),
    );
    let cur_tag_lbl = tag_cur
        .map(|i| tags_sorted[i].clone())
        .unwrap_or_else(|| tr("common.allTags").to_string());
    let tags_pick = tags_sorted;
    let tags_dd = dropdown(
        "com/tags",
        s,
        theme,
        &cur_tag_lbl,
        Some(130.0),
        30.0,
        tag_items,
        move |s, i| {
            s.client.ext.community_tag_filter = if i == 0 {
                String::new()
            } else {
                tags_pick[i - 1].clone()
            };
            refetch(s);
        },
    );
    let show_search_toolbar =
        s.tones_community_section == CommunitySection::Presets && s.client.ext.community_deep_link_filter.is_empty();
    let is_searching = !s.tones_community_search_executed.trim().is_empty() || !cur_tag.is_empty();
    let toolbar = if show_search_toolbar {
        row()
            .w_full()
            .gap(10.0)
            .center_y()
            .flex_wrap()
            .child(
                text(tr_upper("tones.searchCommunityPresets"))
                    .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                    .color(theme.text_secondary()),
            )
            .child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(160.0)
                    .h(30.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.tones_community_search, theme.ui_font(11.5, 400.0))
                            .single_line()
                            .label(tr("tones.searchCommunityPresets"))
                            .placeholder(tr("common.nameDescriptionCreatorOrTag"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.tones_community_search)
                            .on_submit(move |s: &mut AppState, _tx| refetch(s)),
                    ),
            )
            .child(tags_dd)
            .child(skinned_button(
                "com/search-clear",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("common.clear")),
                None,
                30.0,
                11.0,
                s.tones_community_search.text.is_empty() && cur_tag.is_empty(),
                move |s| {
                    s.tones_community_search = crate::text_field::TextEdit::new("");
                    s.client.ext.community_tag_filter.clear();
                    refetch(s);
                },
            ))
            .child(
                skinned_button(
                    "com/refresh",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-refresh"),
                    None,
                    Some(30.0),
                    30.0,
                    11.0,
                    s.client.ext.community_loading,
                    move |s| {
                        refetch(s);
                    },
                )
                .help(tr("tones.refreshCommunityFeed")),
            )
    } else {
        el()
    };
    let tag_bar = el();

    let mut feed = col().w_full().gap(10.0);

    // Deep Link active filter banner
    if !s.client.ext.community_deep_link_filter.is_empty() {
        let dl = s.client.ext.community_deep_link_filter.clone();
        feed = feed.child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.55))
                .child(
                    text(tr_args("tones.openedSharedLink", &[("value", &dl)]))
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.accent())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    "com/dl-clear",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-close"),
                    Some(tr("tones.showAll")),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        s.client.ext.community_deep_link_filter.clear();
                        s.tones_community_search = crate::text_field::TextEdit::new("");
                        s.proto.fetch_community(&mut s.client, "items", "");
                    },
                )),
        );
    }

    // Latest Packs horizontal carousel on Presets feed when not actively searching/filtering (feed.ts)
    if s.tones_community_section == CommunitySection::Presets && !is_searching {
        let latest_packs: Vec<&crate::model_ext::CommunityItem> = if !s.client.ext.community_latest_packs.is_empty() {
            s.client.ext.community_latest_packs.iter().take(10).collect()
        } else {
            s.client
                .ext
                .community_items
                .iter()
                .filter(|i| i.kind.eq_ignore_ascii_case("pack"))
                .take(10)
                .collect()
        };

        if !latest_packs.is_empty() {
            let total_packs = latest_packs.len();
            let offset = s.community_packs_offset.min(total_packs.saturating_sub(1));
            let max_off = total_packs.saturating_sub(1);
            let mut fstrip = row().w_full().gap(10.0).scroll_x();

            for pk in latest_packs.into_iter().skip(offset) {
                let pk_item = pk.clone();
                let pk_bg = (!pk.thumbnail_url.is_empty())
                    .then(|| s.assets.remote_image(&pk.thumbnail_url, 320.0))
                    .flatten();
                let is_hero = pk_bg.is_some();
                let mut tile = col()
                    .key(format!("com/latest-pk/{}", pk.id))
                    .w(240.0)
                    .h(106.0)
                    .radius(8.0)
                    .clip_rounded(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.proto.ts_fetch_pack_detail(&mut s.client, &pk_item);
                    });

                let inner = col()
                    .w_full()
                    .h_full()
                    .padding(10.0)
                    .gap(4.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                el().px(5.0)
                                    .py(1.0)
                                    .radius(3.0)
                                    .fill(set_alpha(argb(0xFF8F77FF), if is_hero { 0.4 } else { 0.2 }))
                                    .child(
                                        text(tr_upper("common.pack"))
                                            .font(theme.ui_font(8.0, 700.0))
                                            .color(if is_hero { argb(0xFFE6E0FF) } else { argb(0xFF8F77FF) }),
                                    ),
                            )
                            .child(spacer())
                            .child(if pk.preset_count > 0 {
                                text(tr_args("mixer.presets", &[("count", &pk.preset_count)]))
                                    .font(theme.ui_font(9.5, 500.0))
                                    .color(if is_hero { argb(0xDDD6D8E4) } else { theme.text_muted() })
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(pk.title.as_str())
                            .font(theme.title_font(12.5))
                            .color(if is_hero { argb(0xFFF6F7FB) } else { theme.text() })
                            .truncate(),
                    )
                    .child(spacer())
                    .child(
                        text(tr_args("common.by", &[("author", &pk.creator_name)]))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(if is_hero { argb(0xBBAFB4C6) } else { theme.text_muted() })
                            .truncate(),
                    );

                if let Some(bg) = pk_bg {
                    tile = tile
                        .child(
                            el().absolute(0.0, 0.0)
                                .w(240.0)
                                .h(106.0)
                                .pixels_fit(&bg, SurfaceFit::Fill),
                        )
                        .child(el().absolute(0.0, 0.0).w(240.0).h(106.0).fill(argb(0x990D0E12)))
                        .child(inner);
                } else {
                    tile = tile.child(inner);
                }

                fstrip = fstrip.child(tile);
            }

            feed = feed.child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(6.0)
                            .child(
                                text(tr_upper("common.latestPacks"))
                                    .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                                    .color(theme.text_muted()),
                            )
                            .child(spacer())
                            .children((total_packs > 1).then(|| {
                                row()
                                    .gap(4.0)
                                    .center_y()
                                    .child(
                                        skinned_button(
                                            "com/packs-prev",
                                            theme,
                                            &s.assets,
                                            ButtonLook::Tool,
                                            Some("ui-prev"),
                                            None,
                                            Some(22.0),
                                            22.0,
                                            11.0,
                                            offset == 0,
                                            |s| {
                                                s.community_packs_offset = s.community_packs_offset.saturating_sub(1);
                                            },
                                        )
                                        .help(tr("common.prev")),
                                    )
                                    .child(
                                        skinned_button(
                                            "com/packs-next",
                                            theme,
                                            &s.assets,
                                            ButtonLook::Tool,
                                            Some("ui-next"),
                                            None,
                                            Some(22.0),
                                            22.0,
                                            11.0,
                                            offset >= max_off,
                                            move |s| {
                                                s.community_packs_offset = (s.community_packs_offset + 1).min(max_off);
                                            },
                                        )
                                        .help(tr("common.next")),
                                    )
                            })),
                    )
                    .child(fstrip),
            );
        }
    }

    feed = community_feed::append_community_feed(s, theme, above, show_search_toolbar, is_searching, feed);
    let load_more_bar = community_feed::build_community_load_more_footer(s, theme);
    let page = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .child(toolbar)
        .child(tag_bar)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(feed),
        )
        .children(load_more_bar);
    with_menu(theme, above, sidebar, page)
}

// ── Tab 1: Your Presets + Folder Tree + Setlist Builder ────────────────────────

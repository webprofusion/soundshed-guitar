use super::*;
use crate::ui::library::Surface;
use crate::ui::library::chrome::{Ink, icon_button};
use crate::ui::scroll_bar::{SCROLL_BAR_W, ScrollBar};
use crate::ui::tag_filter::{self, TagList};

pub(crate) fn refetch_community(s: &mut AppState) {
    s.client.ext.community_page = 1;
    let sec = s.tones_community_section.wire_key();
    let q = s.tones_community_search.text.clone();
    s.tones_community_search_executed = q.clone();
    s.tones_community_search_last_seen = q.clone();
    s.tones_community_search_changed_at = None;
    s.proto.fetch_community(&mut s.client, sec, &q);
}

/// The sections there are, with their names: the review queue only for a moderator.
pub(super) fn sections(s: &AppState) -> Vec<(CommunitySection, &'static str)> {
    let mut all = vec![
        (CommunitySection::Presets, tr("common.presets")),
        (CommunitySection::Packs, tr("common.packs")),
    ];

    if s.is_sharing_moderator() {
        all.push((CommunitySection::Review, tr("app.reviewQueue")));
    }

    all.extend([
        (CommunitySection::Installed, tr("common.installed")),
        (CommunitySection::MyContent, tr("common.myContent")),
    ]);
    all
}

pub(super) fn show_section(s: &mut AppState, sec: CommunitySection) {
    s.tones_community_section = sec;
    s.client.ext.community_page = 1;
    let q = s.tones_community_search.text.clone();
    s.proto.fetch_community(&mut s.client, sec.wire_key(), &q);
}

/// Shows the presets as cards or as a list.
pub(super) fn lay_out(s: &mut AppState, as_list: bool) {
    s.tones_community_list_view = as_list;
    s.proto.set_app_setting(
        &mut s.client,
        app_config::TONE_SHARING_FEED_LAYOUT,
        json!(if as_list { "list" } else { "cards" }),
    );
}

/// The search over the community's presets.
pub(super) fn search_field(s: &AppState, theme: &Theme, height: f32, placeholder: &str) -> El {
    row()
        .w(0.0)
        .grow(1.0)
        .min_w(if s.is_phone() { 90.0 } else { 160.0 })
        .h(height)
        .px(10.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .child(
            text_input(&s.tones_community_search, theme.ui_font(11.5, 400.0))
                .single_line()
                .label(tr("tones.searchCommunityPresets"))
                .help(tr("tones.searchCommunityPresets"))
                .placeholder(placeholder, theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.tones_community_search)
                .on_submit(move |s: &mut AppState, _tx| refetch_community(s)),
        )
        // The toolbar has Clear beside the field; a phone's bar has no room for it.
        .children((s.is_phone() && !s.tones_community_search.text.is_empty()).then(|| {
            let ink = Ink::on(theme, Surface::Page);
            let clear = tr("common.clear");
            icon_button(
                s,
                "com/search-clear",
                "ui-close",
                11.0,
                ink.muted,
                ink.hover(),
                clear,
                |s| {
                    s.tones_community_search = crate::text_field::TextEdit::new("");
                    refetch_community(s);
                },
            )
            .size(26.0, 26.0)
        }))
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
            .on_press(move |s: &mut AppState| show_section(s, sec))
            .child(
                text(label)
                    .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.text() }),
            );

        if above { tab } else { tab.w_full() }
    };

    let signed_in = s.is_signed_in_to_sharing();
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
                .on_press(|s: &mut AppState| s.open_sharing_account())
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
                .on_press(|s: &mut AppState| s.open_sharing_account())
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
        |s| s.open_pack_editor(None, ""),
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
            .on_press(move |s: &mut AppState| lay_out(s, list))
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
    let tabs: Vec<El> = sections(s)
        .into_iter()
        .map(|(sec, label)| nav_item(sec, label))
        .collect();
    let sidebar = if above {
        let strip = tab_strip(
            "com/tabs",
            format!("com/nav/{}", s.tones_community_section.as_usize()),
            tabs,
        );
        let menu = col().w_full().px(10.0).py(6.0).gap(6.0);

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
    let phone = s.is_phone();
    let show_search_toolbar =
        s.tones_community_section == CommunitySection::Presets && s.client.ext.community_deep_link_filter.is_empty();
    let is_searching =
        !s.tones_community_search_executed.trim().is_empty() || !s.client.ext.community_tag_filter.is_empty();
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
            .child(search_field(s, theme, 30.0, tr("common.nameDescriptionCreatorOrTag")))
            .child(tag_filter::button(s, theme, TagList::Community))
            .children(tag_filter::chips(s, theme, TagList::Community))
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
                s.tones_community_search.text.is_empty() && s.client.ext.community_tag_filter.is_empty(),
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
                        s.client.ext.community_featured.clear();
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

    // The featured packs over the community presets; a search replaces both.
    if s.tones_community_section == CommunitySection::Presets
        && !is_searching
        && s.client.ext.community_deep_link_filter.is_empty()
        && !s.client.ext.community_featured.is_empty()
    {
        let installed_lookup = InstalledToneSharing::build(
            s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS),
            &s.client.preset_list,
        );

        for (i, (title, packs)) in s.client.ext.community_featured.iter().enumerate() {
            let mut strip = row()
                .key(format!("com/strip/{i}"))
                .w_full()
                .gap(10.0)
                .pb(if phone { 0.0 } else { 6.0 })
                .scroll_x();

            for pack in packs {
                strip = strip.child(community_card::build_strip_card(s, theme, &installed_lookup, pack));
            }

            let last = packs.len().saturating_sub(1);
            let step = |icon: &str, label: &'static str, forward: bool| {
                el().key(format!("com/strip/{i}/{icon}"))
                    .role("button")
                    .label(label)
                    .help(label)
                    .focusable(true)
                    .size(22.0, 20.0)
                    .center()
                    .radius(5.0)
                    .hover_fill(set_alpha(theme.text(), 0.08))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState, tx: &mut rune::Tx| {
                        let at = s.sharing.strip_at.min(last);
                        s.sharing.strip_at = if forward {
                            (at + 1).min(last)
                        } else {
                            at.saturating_sub(1)
                        };
                        let width = if s.tones_community_list_view {
                            community_card::STRIP_ROW_W
                        } else {
                            community_card::CARD_MIN_W
                        };
                        let left = s.sharing.strip_at as f32 * (width + community_card::CARD_GAP);
                        tx.scroll_to_x(format!("com/strip/{i}"), left);
                    })
                    .child(icon_el(&s.assets, icon, 10.0, theme.text_secondary()))
            };
            feed = feed.child(
                col()
                    .w_full()
                    .gap(6.0)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .gap(4.0)
                            .child(
                                text(title.to_uppercase())
                                    .font(theme.ui_font(10.0, 700.0).tracking(0.8))
                                    .color(theme.text_muted()),
                            )
                            .child(spacer())
                            // A phone's is moved by hand.
                            .children((!phone).then(|| step("ui-prev", tr("common.previous"), false)))
                            .children((!phone).then(|| step("ui-next", tr("common.next"), true))),
                    )
                    .child(strip),
            );
        }
    }

    feed = community_feed::append_community_feed(s, theme, above, show_search_toolbar, is_searching, feed);
    let load_more_bar = community_feed::build_community_load_more_footer(s, theme);

    if phone {
        let scroll = col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(10.0)
            .py(8.0)
            .key("com/scroll")
            .scroll_with_bar(theme)
            .child(feed.children(load_more_bar));
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(phone::community_bar(s, theme, show_search_toolbar))
            .child(scroll);
    }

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
                .pr(SCROLL_BAR_W)
                .key("com/scroll")
                .scroll_with_bar(theme)
                .child(feed),
        )
        .children(load_more_bar);
    with_menu(theme, above, sidebar, page)
}

// ── Tab 1: Your Presets + Folder Tree + Setlist Builder ────────────────────────

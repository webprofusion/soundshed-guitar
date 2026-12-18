#![allow(dead_code)]

use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem, PendingPresetAction, PresetFilter};
use crate::i18n::{tr, tr_args, tr_upper};
use crate::model::Page;
use crate::model_ext::InstalledToneSharing;
use crate::name_order::compare_names;
use crate::saved_filters::{LibraryFilter, SavedFilter, to_setting, with_saved};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{as_icons, fit_row, icons_only, narrow_icon};
use crate::ui::setlist;
use crate::ui::side_menu::{tab_strip, with_menu};
use crate::ui::tones_t3k::{build_tone3000_tab, format_compact_count};
use crate::ui::widgets::{ButtonLook, dropdown, icon_el, pill_tab, pill_tab_with, segmented, skinned_button};
use crate::ui_shared;
use rune::{Align, Color, Cursor, El, GrowthSpec, Key, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Deterministic HSL(hue, 62%, 55%) accent colour matching `core/ui/ts/utils.ts::idAccentColor`.
pub fn id_accent_color(id: &str) -> Color {
    let mut hash: u32 = 5381;

    for ch in id.encode_utf16() {
        hash = hash.wrapping_mul(33) ^ (ch as u32);
    }

    let hue = (hash % 360) as f32;
    let s = 0.62_f32;
    let l = 0.55_f32;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = if hue < 60.0 {
        (c, x, 0.0)
    } else if hue < 120.0 {
        (x, c, 0.0)
    } else if hue < 180.0 {
        (0.0, c, x)
    } else if hue < 240.0 {
        (0.0, x, c)
    } else if hue < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let r = ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    argb(0xFF00_0000 | (r << 16) | (g << 8) | b)
}

/// Full 4-tab WebView Tones Panel (`sharing-panel.html` + `tones-local-presets.html` + `tones-tone3000.html` + `tones-models.html`):
/// 0 = Community Presets, 1 = Your Presets (+ Setlist Builder), 2 = TONE3000, 3 = Library (Models & IRs).
pub fn build_tones_page(s: &AppState, theme: &Theme) -> El {
    let on_tab = |idx: usize| {
        move |s: &mut AppState| {
            s.tones_tab = idx;

            if idx == 0 && s.client.ext.community_items.is_empty() && !s.client.ext.community_loading {
                let sec = match s.tones_community_section {
                    1 => "packs",
                    2 => "installed",
                    3 => "mine",
                    _ => "items",
                };

                let q = s.tones_community_search.text.clone();
                s.proto.fetch_community(&mut s.client, sec, &q);
            } else if idx == 1 && s.client.preset_list.is_empty() {
                s.proto.send("getPresetList", json!({}));
                s.proto.send("getPresetFolders", json!({}));
            } else if idx == 2 {
                if s.tones_t3k_mode == 0 {
                    s.proto.fetch_tone3000_discover(&mut s.client, false);
                } else if s.client.ext.t3k_tones.is_empty() && !s.client.ext.t3k_loading {
                    let q = s.tones_t3k_search.text.clone();
                    let sort = s.tones_t3k_sort.clone();
                    let cat = s.tones_t3k_category.clone();
                    let cr = s
                        .t3k_creator_filter
                        .as_ref()
                        .map(|(u, _)| u.clone())
                        .unwrap_or_default();
                    let mode = if s.tones_t3k_mode == 3 { "favorites" } else { "search" };
                    s.proto
                        .fetch_tone3000_with_creator(&mut s.client, mode, &q, &sort, &cat, &cr);
                }
            } else if idx == 3 {
                s.proto.send("getLocalIndexStatus", json!({}));
                s.client.ext.local_index.last_query_sig.clear();
            }
        }
    };
    let tab_btn = |idx: usize, label: &'static str| {
        pill_tab(
            &format!("tones/tab/{idx}"),
            theme,
            label,
            s.tones_tab == idx,
            on_tab(idx),
        )
    };
    // The TONE3000 tab shows the TONE3000 wordmark, as in the WebView.
    let t3k_tab = || {
        let logo = match s.assets.image_sized("images/icons/tone3000-logo.svg", 90.0, 2.0) {
            Some(px) => el().w(84.0).h(13.0).pixels_fit(&px, SurfaceFit::Fit).label("TONE3000"),
            None => text("TONE3000")
                .font(theme.ui_font(12.5, 700.0))
                .color(theme.text_secondary()),
        };

        pill_tab_with("tones/tab/2", theme, logo, s.tones_tab == 2, on_tab(2))
    };

    let show_community = s.client.ext.feature_enabled("toneSharing");
    let show_t3k = s.client.ext.feature_enabled("tone3000");

    let mut tabs = Vec::new();

    if show_community {
        tabs.push(tab_btn(0, tr("common.communityPresets")));
    }

    tabs.push(tab_btn(1, tr("common.yourPresets")));

    if show_t3k {
        tabs.push(t3k_tab());
    }

    // Always keep Library (Models & IRs) accessible (matching WebView Tones panel)
    tabs.push(tab_btn(3, tr("common.library")));
    let playing = if !s.client.ext.previewing_community_title.is_empty() {
        row()
            .px(10.0)
            .py(4.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(
                text(tr_args(
                    "common.previewing3",
                    &[("title", &s.client.ext.previewing_community_title)],
                ))
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.accent()),
            )
            .child(skinned_button(
                "tones/stop-prev",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(18.0),
                18.0,
                9.0,
                false,
                |s| {
                    s.stop_community_preview();
                },
            ))
    } else if s.client.ext.t3k_preview_active {
        row()
            .px(10.0)
            .py(4.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(theme.accent_tint())
            .border(1.0, theme.accent())
            .child(
                text(tr_args(
                    "tones.auditioning",
                    &[("name", &s.client.ext.t3k_preview_name)],
                ))
                .font(theme.ui_font(10.5, 600.0))
                .color(theme.accent()),
            )
            .child(skinned_button(
                "tones/stop-t3k-prev",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(18.0),
                18.0,
                9.0,
                false,
                |s| {
                    let nid = s.client.ext.t3k_preview_node_id.clone();
                    s.client.ext.t3k_preview_active = false;
                    s.client.ext.t3k_preview_name.clear();
                    s.proto.cancel_preview_resource(&nid, 0);
                },
            ))
    } else {
        el()
    };

    let effective_tab = match s.tones_tab {
        0 if show_community => 0,
        2 if show_t3k => 2,
        3 => 3,
        _ => 1,
    };

    let narrow = s.is_narrow();
    let side = if narrow { 10.0 } else { 24.0 };
    let tab_bar = if narrow {
        let strip = tab_strip("tones/tabs", format!("tones/tab/{effective_tab}"), tabs);
        col().w_full().px(side).pt(6.0).gap(4.0).child(strip).child(playing)
    } else {
        row()
            .w_full()
            .h(46.0)
            .px(side)
            .pt(10.0)
            .gap(6.0)
            .center_y()
            .children(tabs)
            .child(spacer())
            .child(playing)
    };

    let body = match effective_tab {
        0 => build_community_tab(s, theme),
        1 => build_your_presets_tab(s, theme),
        2 => build_tone3000_tab(s, theme),
        _ => build_models_library_tab(s, theme),
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(tab_bar)
        .child(
            row()
                .w_full()
                .px(side)
                .pt(6.0)
                .child(el().w_full().h(1.0).fill(theme.border_medium())),
        )
        .child(body)
}

// ── Tab 0: Community Presets (Tone Sharing) ────────────────────────────────────

fn build_community_tab(s: &AppState, theme: &Theme) -> El {
    let above = !s.is_wide();
    let nav_item = |idx: usize, label: &'static str, sec: &'static str| {
        let active = s.tones_community_section == idx;
        let tab = row()
            .key(format!("com/nav/{idx}"))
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
                s.tones_community_section = idx;
                s.client.ext.community_page = 1;
                let q = s.tones_community_search.text.clone();
                s.proto.fetch_community(&mut s.client, sec, &q);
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

    // sharing-panel.html: account chip, the section list, Cards | List, the share hint.
    let build_account = || {
        if signed_in {
            let parts = if above {
                row().min_w(0.0).gap(4.0).center_y()
            } else {
                col().w_full().gap(6.0)
            };
            let part = |part: El| if above { part } else { part.w_full() };
            parts
                .child(
                    part(row())
                        .max_w(if above { 140.0 } else { f32::INFINITY })
                        .h(30.0)
                        .px(12.0)
                        .center()
                        .radius(15.0)
                        .border(1.0, theme.border_medium())
                        .child(
                            text(acct_label)
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text())
                                .truncate(),
                        ),
                )
                .child(
                    part(row())
                        .gap(4.0)
                        .child(skinned_button(
                            "com/publish-open",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-share"),
                            Some(tr("common.publish")),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                open_publish_modal(s);
                            },
                        ))
                        .child(skinned_button(
                            "com/new-pack",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-plus"),
                            Some(tr("common.pack")),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.ts_pack_edit_id.clear();
                                s.ts_pack_title = crate::text_field::TextEdit::new("");
                                s.ts_pack_desc = crate::text_field::TextEdit::new("");
                                s.ts_pack_modal_open = true;
                            },
                        )),
                )
                .child(
                    part(row())
                        .gap(4.0)
                        .child(skinned_button(
                            "com/profile",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-pencil"),
                            Some(tr("common.profile")),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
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
                            },
                        ))
                        .child(skinned_button(
                            "com/signout",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            narrow_icon("ui-external"),
                            Some(tr("common.signOut")),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.proto.ts_auth_logout(&mut s.client);
                            },
                        )),
                )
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
            .fill(if active { theme.tab_bg() } else { Color::TRANSPARENT })
            .border(
                1.0,
                if active {
                    theme.border_medium()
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
                if active { theme.text() } else { theme.text_secondary() },
            ));

        if above {
            button.w(30.0).label(label).help(label)
        } else {
            button
                .grow(1.0)
                .child(text(label).font(theme.ui_font(11.0, 600.0)).color(if active {
                    theme.text()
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
        nav_item(0, tr("common.presets"), "items"),
        nav_item(1, tr("common.packs"), "packs"),
        nav_item(2, tr("common.installed"), "installed"),
        nav_item(3, tr("common.myContent"), "mine"),
    ];
    let sidebar = if above {
        let strip = tab_strip("com/tabs", format!("com/nav/{}", s.tones_community_section), tabs);
        let menu = col().w_full().px(10.0).py(6.0).gap(6.0);

        if s.is_narrow() {
            menu.child(row().w_full().center_y().child(account).child(spacer()).child(layouts))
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

    let refetch = |s: &mut AppState| {
        s.client.ext.community_page = 1;

        let sec = match s.tones_community_section {
            1 => "packs",
            2 => "installed",
            3 => "mine",
            _ => "items",
        };

        let q = s.tones_community_search.text.clone();
        s.proto.fetch_community(&mut s.client, sec, &q);
    };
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
    let toolbar = row()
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
        );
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

    // Featured Packs strip on Presets feed when packs are present
    if s.tones_community_section == 0 {
        let featured_packs: Vec<&crate::model_ext::CommunityItem> = s
            .client
            .ext
            .community_items
            .iter()
            .filter(|i| i.kind.eq_ignore_ascii_case("pack"))
            .take(4)
            .collect();

        if !featured_packs.is_empty() {
            let mut fstrip = row().w_full().gap(8.0).scroll_x();

            for pk in featured_packs {
                let pk_item = pk.clone();
                fstrip = fstrip.child(
                    row()
                        .key(format!("com/feat-pk/{}", pk.id))
                        .min_w(190.0)
                        .px(10.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(7.0)
                        .fill(theme.card())
                        .border(1.0, set_alpha(argb(0xFF8F77FF), 0.45))
                        .hover_border(theme.accent())
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.proto.ts_fetch_pack_detail(&mut s.client, &pk_item);
                        })
                        .child(
                            el().px(5.0)
                                .py(1.0)
                                .radius(3.0)
                                .fill(set_alpha(argb(0xFF8F77FF), 0.2))
                                .child(
                                    text(tr_upper("common.pack"))
                                        .font(theme.ui_font(8.0, 700.0))
                                        .color(argb(0xFF8F77FF)),
                                ),
                        )
                        .child(
                            text(pk.title.as_str())
                                .font(theme.ui_font(11.0, 600.0))
                                .color(theme.text())
                                .truncate(),
                        ),
                );
            }

            feed = feed.child(
                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(tr("tones.featuredPacks"))
                            .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                            .color(theme.text_muted()),
                    )
                    .child(fstrip),
            );
        }
    }

    if s.client.ext.community_loading {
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
                        .color(theme.text_muted()),
                ),
        );
    } else if s.client.ext.community_items.is_empty() {
        let is_unfiltered_browse = s.tones_community_section <= 1 && s.tones_community_search.text.trim().is_empty();
        let mut empty_col = col().w_full().py(40.0).items_center().gap(10.0).child(
            text(if is_unfiltered_browse {
                tr("tones.browseCommunityGuitarPresetsPacks")
            } else {
                tr("app.noMatchWasFound")
            })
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
            ((s.viewport[0] - 48.0) / 280.0).floor().clamp(1.0, 4.0) as usize
        };
        let mut cards: Vec<El> = Vec::new();
        let installed_lookup = InstalledToneSharing::build(
            s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS),
            &s.client.preset_list,
        );

        for item in &s.client.ext.community_items {
            let is_pack = item.kind.eq_ignore_ascii_case("pack");
            let already_installed = !item.installed && installed_lookup.contains(&item.kind, &item.id);
            let is_previewing = !s.client.ext.previewing_community_item_id.is_empty()
                && s.client.ext.previewing_community_item_id == item.id;
            let accent = if is_pack {
                argb(0xFF8F77FF)
            } else {
                id_accent_color(&item.id)
            };
            let iid = item.id.clone();
            let title = item.title.clone();
            let item_for_click = item.clone();
            let item_for_view = item.clone();

            let type_label = if is_pack {
                "pack".to_string()
            } else if !item.item_type.is_empty() {
                item.item_type.clone()
            } else {
                "preset".to_string()
            };
            // Match feed.ts:120 — hide redundant "preset" chip on normal presets; show only on packs/other types
            let show_type_chip = !type_label.trim().eq_ignore_ascii_case("preset");

            let creator_handle_fmt = if item.creator_handle.trim().is_empty() {
                String::new()
            } else if item.creator_handle.starts_with('@') {
                item.creator_handle.clone()
            } else {
                format!("@{}", item.creator_handle.trim())
            };
            let creator_line = if !item.creator_name.is_empty()
                && !creator_handle_fmt.is_empty()
                && item.creator_name != creator_handle_fmt
            {
                format!("{} ({creator_handle_fmt})", item.creator_name)
            } else if !item.creator_name.is_empty() {
                item.creator_name.clone()
            } else {
                creator_handle_fmt.clone()
            };

            // Filter out literal "preset" tag like getToneSharingDisplayTags()
            let display_tags: Vec<&String> = item
                .tags
                .iter()
                .filter(|t| !t.trim().eq_ignore_ascii_case("preset"))
                .take(4)
                .collect();

            // Compact WebView-style icon action bar (feed.ts:168-199)
            let mut action_btns = row().gap(5.0).center_y();

            if item.installed {
                let id_un = item.id.clone();
                let title_un = title.clone();
                action_btns = action_btns.child(skinned_button(
                    &format!("com/uninst/{}", item.id),
                    theme,
                    &s.assets,
                    ButtonLook::Unsaved,
                    Some("ui-trash"),
                    Some(tr("tones.uninstall")),
                    None,
                    26.0,
                    10.0,
                    false,
                    move |s| {
                        s.proto.send("deleteInstalledPresetArchive", json!({ "id": id_un }));
                        let archive = s
                            .client
                            .ext
                            .app_settings
                            .get(app_config::TONE_SHARING_INSTALLED_PACKS)
                            .and_then(|v| v.as_array())
                            .and_then(|a| {
                                a.iter()
                                    .find(|e| e.get("id").and_then(|x| x.as_str()) == Some(id_un.as_str()))
                            })
                            .and_then(|e| e.get("archivePath").and_then(|x| x.as_str()))
                            .unwrap_or("")
                            .to_string();
                        s.proto.delete_imported_tone_sharing_pack(&archive);
                        s.client
                            .set_toast(tr_args("tones.uninstalling", &[("titleUn", &title_un)]));
                    },
                ));
            } else {
                // View details icon button
                action_btns = action_btns.child(
                    skinned_button(
                        &format!("com/view/{}", item.id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-eye"),
                        None,
                        Some(28.0),
                        26.0,
                        11.0,
                        false,
                        move |s| {
                            if item_for_view.kind.eq_ignore_ascii_case("pack") {
                                s.proto.ts_fetch_pack_detail(&mut s.client, &item_for_view);
                            } else {
                                s.open_community_item_detail(item_for_view.clone());
                            }
                        },
                    )
                    .help(if is_pack {
                        tr("common.openPack")
                    } else {
                        tr("common.viewPresetDetails")
                    }),
                );

                // Preview button (presets only)
                if !is_pack {
                    let id_prev = iid.clone();
                    let title_prev = title.clone();
                    action_btns = action_btns.child(
                        skinned_button(
                            &format!("com/prev/{}", item.id),
                            theme,
                            &s.assets,
                            if is_previewing {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            Some("ui-play"),
                            None,
                            Some(28.0),
                            26.0,
                            11.0,
                            false,
                            move |s| {
                                s.start_community_preview(&id_prev, &title_prev);
                                s.client
                                    .set_toast(tr_args("tones.downloadingPreviewFor", &[("titlePrev", &title_prev)]));
                            },
                        )
                        .help(if is_previewing {
                            tr("common.previewingPreset")
                        } else {
                            tr("common.previewPreset")
                        }),
                    );
                }

                // Download / Installed button
                if already_installed {
                    action_btns = action_btns.child(
                        skinned_button(
                            &format!("com/installed/{}", item.id),
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            Some("ui-check"),
                            None,
                            Some(28.0),
                            26.0,
                            11.0,
                            true,
                            |_s| {},
                        )
                        .help(if is_pack {
                            tr("toneSharing.packAlreadyInstalled")
                        } else {
                            tr("toneSharing.presetAlreadyInstalled")
                        }),
                    );
                } else {
                    let id_inst = iid.clone();
                    let title_inst = title.clone();
                    action_btns = action_btns.child(
                        skinned_button(
                            &format!("com/inst/{}", item.id),
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-download"),
                            None,
                            Some(28.0),
                            26.0,
                            11.0,
                            false,
                            move |s| {
                                if is_pack {
                                    s.proto.send(
                                        "installCommunityPack",
                                        json!({ "packId": id_inst, "title": title_inst }),
                                    );
                                    s.client.set_toast(tr_args(
                                        "tones.downloadingInstallingPack",
                                        &[("titleInst", &title_inst)],
                                    ));
                                } else {
                                    s.proto.send(
                                        "installCommunityItem",
                                        json!({ "itemId": id_inst, "title": title_inst }),
                                    );
                                    s.client
                                        .set_toast(tr_args("tones.installing", &[("titleInst", &title_inst)]));
                                }
                            },
                        )
                        .help(if is_pack {
                            tr("common.downloadPack")
                        } else {
                            tr("common.downloadPreset")
                        }),
                    );
                }

                // Share link button
                let id_open = item.id.clone();
                action_btns = action_btns.child(
                    skinned_button(
                        &format!("com/open/{}", item.id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-share"),
                        None,
                        Some(28.0),
                        26.0,
                        11.0,
                        false,
                        move |s| {
                            let segment = if is_pack { "pack" } else { "item" };
                            s.proto
                                .open_url(&format!("{}{segment}/{id_open}", app_config::LINK_TONE_SHARING_SHARE));
                        },
                    )
                    .help(if is_pack {
                        tr("common.sharePack")
                    } else {
                        tr("common.sharePreset")
                    }),
                );

                if s.tones_community_section == 3 {
                    let id_del = item.id.clone();
                    let title_del = title.clone();
                    action_btns = action_btns.child(
                        skinned_button(
                            &format!("com/del/{}", item.id),
                            theme,
                            &s.assets,
                            ButtonLook::Unsaved,
                            Some("ui-trash"),
                            None,
                            Some(28.0),
                            26.0,
                            11.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("tones.deletePublishedTone"),
                                    tr_args("tones.permanentlyDeleteFromToneSharing", &[("titleDel", &title_del)]),
                                    tr("common.delete"),
                                    ConfirmAction::DeleteCommunityItem(id_del.clone()),
                                );
                            },
                        )
                        .help(tr("common.delete")),
                    );
                }
            }

            let avatar_el = if !item.creator_avatar_url.is_empty() {
                if let Some(px) = s.assets.remote_image(&item.creator_avatar_url, 48.0) {
                    el().size(18.0, 18.0)
                        .radius(9.0)
                        .clip_rounded(9.0)
                        .child(el().size(18.0, 18.0).pixels_fit(&px, SurfaceFit::Fill))
                } else {
                    el()
                }
            } else {
                el()
            };

            let mod_status = item.moderation_status.trim().to_lowercase();
            let show_mod = !mod_status.is_empty() && mod_status != "approved";

            let card = if s.tones_community_list_view {
                // Crisp single-line list mode (matching feed.ts `.tone-sharing-feed--list`)
                row()
                    .key(format!("com/item/{}", item.id))
                    .w_full()
                    .h(46.0)
                    .pr(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(8.0)
                    .clip_rounded(8.0)
                    .fill(theme.card())
                    .border(1.0, if is_previewing { theme.accent() } else { theme.border() })
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if item_for_click.kind.eq_ignore_ascii_case("pack") {
                            s.proto.ts_fetch_pack_detail(&mut s.client, &item_for_click);
                        } else {
                            s.open_community_item_detail(item_for_click.clone());
                        }
                    })
                    .child(el().w(4.0).h_full().fill(accent))
                    .child(
                        text(item.title.as_str())
                            .font(theme.title_font(12.5))
                            .color(theme.text())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(if show_type_chip {
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(accent, 0.18))
                            .child(text(type_label).font(theme.ui_font(9.0, 600.0)).color(accent))
                    } else {
                        el()
                    })
                    .child(if !is_pack {
                        text(tr_args(
                            "common.downloads",
                            &[("count", &format_compact_count(item.downloads))],
                        ))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_muted())
                    } else {
                        text(tr_args("mixer.presets", &[("count", &item.preset_count)]))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text_muted())
                    })
                    .child(
                        row().w(130.0).gap(5.0).center_y().child(avatar_el).child(
                            text(creator_line.as_str())
                                .font(theme.ui_font(10.0, 500.0))
                                .color(theme.text_secondary())
                                .truncate()
                                .grow(1.0)
                                .min_w(0.0),
                        ),
                    )
                    .child(action_btns)
            } else {
                // Card grid mode (matching feed.ts `.tone-sharing-card-item`)
                let mut meta_chips = row().gap(6.0).center_y().flex_wrap();

                if show_type_chip {
                    meta_chips = meta_chips.child(
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(accent, 0.18))
                            .child(text(type_label).font(theme.ui_font(9.0, 600.0)).color(accent)),
                    );
                }

                if !is_pack {
                    meta_chips = meta_chips.child(
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.text(), 0.06))
                            .child(
                                text(tr_args(
                                    "common.downloads",
                                    &[("count", &format_compact_count(item.downloads))],
                                ))
                                .font(theme.ui_font(9.5, 500.0))
                                .color(theme.text_muted()),
                            ),
                    );
                } else {
                    meta_chips = meta_chips.child(
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.text(), 0.06))
                            .child(
                                text(tr_args("mixer.presets", &[("count", &item.preset_count)]))
                                    .font(theme.ui_font(9.5, 500.0))
                                    .color(theme.text_muted()),
                            ),
                    );
                }

                let mut tags_row = row().gap(4.0).flex_wrap();

                for tg in display_tags {
                    let tg_c = tg.clone();
                    tags_row = tags_row.child(
                        el().px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.text(), 0.07))
                            .hover_fill(theme.accent_tint())
                            .cursor(Cursor::Pointer)
                            .on_press(move |s: &mut AppState| {
                                s.client.ext.community_tag_filter = tg_c.clone();
                                s.client.ext.community_page = 1;

                                let sec = match s.tones_community_section {
                                    1 => "packs",
                                    2 => "installed",
                                    3 => "mine",
                                    _ => "items",
                                };

                                let q = s.tones_community_search.text.clone();
                                s.proto.fetch_community(&mut s.client, sec, &q);
                            })
                            .child(
                                text(tg.as_str())
                                    .font(theme.ui_font(9.0, 500.0))
                                    .color(theme.text_secondary()),
                            ),
                    );
                }

                let pack_thumb = if is_pack && !item.thumbnail_url.is_empty() {
                    if let Some(px) = s.assets.remote_image(&item.thumbnail_url, 380.0) {
                        el().w_full()
                            .h(108.0)
                            .clip_rounded(0.0)
                            .child(el().w_full().h(108.0).pixels_fit(&px, SurfaceFit::Fill))
                    } else {
                        el()
                    }
                } else {
                    el()
                };

                col()
                    .key(format!("com/item/{}", item.id))
                    .grow(1.0)
                    .min_w(0.0)
                    .radius(10.0)
                    .clip_rounded(10.0)
                    .fill(theme.card())
                    .border(
                        if is_previewing { 1.5 } else { 1.0 },
                        if is_previewing { theme.accent() } else { theme.border() },
                    )
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if item_for_click.kind.eq_ignore_ascii_case("pack") {
                            s.proto.ts_fetch_pack_detail(&mut s.client, &item_for_click);
                        } else {
                            s.open_community_item_detail(item_for_click.clone());
                        }
                    })
                    // Subtle deterministic top accent bar (--tone-card-accent)
                    .child(el().w_full().h(3.0).fill(accent))
                    .child(pack_thumb)
                    .child(
                        col()
                            .w_full()
                            .grow(1.0)
                            .padding(12.0)
                            .gap(6.0)
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        text(item.title.as_str())
                                            .font(theme.title_font(13.5))
                                            .color(theme.text())
                                            .truncate()
                                            .grow(1.0)
                                            .min_w(0.0),
                                    )
                                    .child(if show_mod {
                                        el().px(6.0)
                                            .py(2.0)
                                            .radius(4.0)
                                            .fill(set_alpha(theme.warning(), 0.2))
                                            .child(
                                                text(mod_status.replace('_', " "))
                                                    .font(theme.ui_font(8.5, 700.0))
                                                    .color(theme.warning()),
                                            )
                                    } else {
                                        el()
                                    }),
                            )
                            .child(meta_chips)
                            .child(if !item.description.trim().is_empty() {
                                el().w_full().max_h(34.0).clip_rounded(0.0).child(
                                    text(item.description.trim())
                                        .font(theme.ui_font(11.0, 400.0))
                                        .color(theme.text_secondary())
                                        .w_full()
                                        .wrap(),
                                )
                            } else {
                                el()
                            })
                            .child(spacer())
                            .child(tags_row)
                            .child(
                                row()
                                    .w_full()
                                    .pt(4.0)
                                    .center_y()
                                    .gap(6.0)
                                    .child(avatar_el)
                                    .child(
                                        text(creator_line.as_str())
                                            .font(theme.ui_font(10.0, 500.0))
                                            .color(theme.text_muted())
                                            .truncate()
                                            .grow(1.0)
                                            .min_w(0.0),
                                    )
                                    .child(action_btns),
                            ),
                    )
            };
            cards.push(card);
        }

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

            feed = feed.child(r);
        }

        // Community Pagination
        if s.client.ext.community_page > 1 || s.client.ext.community_has_more {
            let p = s.client.ext.community_page.max(1);
            let has_more = s.client.ext.community_has_more;
            feed = feed.child(
                row()
                    .w_full()
                    .pt(8.0)
                    .justify_center()
                    .center_y()
                    .gap(10.0)
                    .child(skinned_button(
                        "com/prev-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-prev"),
                        Some(tr("common.prev")),
                        None,
                        26.0,
                        10.5,
                        p <= 1,
                        |s| {
                            s.client.ext.community_page = (s.client.ext.community_page - 1).max(1);

                            let sec = match s.tones_community_section {
                                1 => "packs",
                                2 => "installed",
                                3 => "mine",
                                _ => "items",
                            };

                            let q = s.tones_community_search.text.clone();
                            s.proto.fetch_community(&mut s.client, sec, &q);
                        },
                    ))
                    .child(
                        text(tr_args("common.page", &[("page", &p)]))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text_secondary()),
                    )
                    .child(skinned_button(
                        "com/next-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-next"),
                        Some(tr("common.next")),
                        None,
                        26.0,
                        10.5,
                        !has_more,
                        |s| {
                            s.client.ext.community_page += 1;

                            let sec = match s.tones_community_section {
                                1 => "packs",
                                2 => "installed",
                                3 => "mine",
                                _ => "items",
                            };

                            let q = s.tones_community_search.text.clone();
                            s.proto.fetch_community(&mut s.client, sec, &q);
                        },
                    )),
            );
        }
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
                .scroll(ScrollSpec::default())
                .child(feed),
        );
    with_menu(theme, above, sidebar, page)
}

// ── Tab 1: Your Presets + Folder Tree + Setlist Builder ────────────────────────

fn find_folder_recursive<'a>(
    folders: &'a [crate::model_ext::PresetFolder],
    id: &str,
) -> Option<&'a crate::model_ext::PresetFolder> {
    for f in folders {
        if f.id == id {
            return Some(f);
        }

        if let Some(found) = find_folder_recursive(&f.children, id) {
            return Some(found);
        }
    }

    None
}

fn collect_folder_preset_ids<'a>(f: &'a crate::model_ext::PresetFolder, out: &mut std::collections::HashSet<&'a str>) {
    for pid in &f.preset_ids {
        out.insert(pid.as_str());
    }

    for ch in &f.children {
        collect_folder_preset_ids(ch, out);
    }
}

/// "Pack > Sub-folder" for the deepest folder holding `pid` (the WebView card subtitle).
pub fn folder_path_for(folders: &[crate::model_ext::PresetFolder], pid: &str) -> Option<String> {
    for f in folders {
        if let Some(child) = folder_path_for(&f.children, pid) {
            return Some(format!("{} > {child}", f.name));
        }

        if f.preset_ids.iter().any(|p| p == pid) {
            return Some(f.name.clone());
        }
    }

    None
}

/// One preset of the "Your Presets" grid.
fn preset_card(s: &AppState, theme: &Theme, p: &crate::model::PresetSummary) -> El {
    let active = p.id == s.client.active_preset_id;
    let fav = s.client.favorite_preset_ids.contains(&p.id);
    let rating = s.client.ext.preset_ratings.get(&p.id).copied().unwrap_or(0);
    let pid_load = p.id.clone();
    let pid_fav = p.id.clone();
    let pid_det = p.id.clone();

    let mut stars = row().gap(2.0);

    for st in 1..=5 {
        let pid_r = p.id.clone();
        stars = stars.child(
            text("★")
                .font(theme.ui_font(13.0, 600.0))
                .color(if st <= rating {
                    theme.warning()
                } else {
                    set_alpha(theme.text_muted(), 0.55)
                })
                .size(15.0, 18.0)
                .align(Align::Center)
                .align_y(Align::Center)
                .cursor(Cursor::Pointer)
                .help(tr_args("tones.rateStars", &[("count", &st)]))
                .on_press(move |s: &mut AppState| {
                    s.proto
                        .set_preset_rating(&mut s.client, &pid_r, if rating == st { 0 } else { st });
                }),
        );
    }

    let pid_card = p.id.clone();
    let described = p.description.trim();
    let subtitle = folder_path_for(&s.client.ext.preset_folders, &p.id).unwrap_or_else(|| {
        if p.source == "factory" {
            tr("common.factory").to_string()
        } else {
            tr("common.user").to_string()
        }
    });
    let mut tag_pills = row().gap(4.0).flex_wrap();

    for tg in p.tags.iter().take(4) {
        if !tg.trim().is_empty() {
            tag_pills = tag_pills.child(
                text(tg.trim())
                    .font(theme.ui_font(9.0, 500.0))
                    .color(theme.text_secondary())
                    .px(6.0)
                    .py(1.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.07)),
            );
        }
    }

    col()
        .key(format!("tl/card/{}", p.id))
        .grow(1.0)
        .min_w(0.0)
        .min_h(118.0)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(theme.card())
        .border(
            if active { 1.5 } else { 1.0 },
            if active { theme.accent() } else { theme.border() },
        )
        .hover_border(if active {
            theme.accent()
        } else {
            set_alpha(theme.accent(), 0.55)
        })
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| {
            s.request_preset_action(PendingPresetAction::LoadPreset(pid_card.clone()));
        })
        // Drag the card onto a pad of the setlist builder beside it.
        .drag_payload(crate::app_state::PresetDrag {
            preset_id: p.id.clone(),
            name: p.name.clone(),
        })
        .drag_preview_label(p.name.clone())
        .on_payload_drag_start({
            let d = crate::app_state::PresetDrag {
                preset_id: p.id.clone(),
                name: p.name.clone(),
            };
            move |s: &mut AppState, _p, _tx| s.dragging_preset = Some(d.clone())
        })
        .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
            s.dragging_preset = None;
        })
        .help(if p.description.is_empty() {
            p.name.clone()
        } else {
            p.description.clone()
        })
        .px(12.0)
        .py(10.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text(p.name.as_str())
                        .font(theme.title_font(13.5))
                        .color(theme.text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    el().size(22.0, 22.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .help(if fav {
                            tr("common.removeFromFavourites")
                        } else {
                            tr("common.addToFavourites")
                        })
                        .on_press(move |s: &mut AppState| s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav))
                        .child(icon_el(
                            &s.assets,
                            if fav { "ui-heart-filled" } else { "ui-heart" },
                            13.0,
                            if fav {
                                theme.preset_favorite()
                            } else {
                                theme.text_secondary()
                            },
                        )),
                ),
        )
        .children((!described.is_empty()).then(|| {
            el().w_full().max_h(30.0).clip_rounded(0.0).child(
                text(described)
                    .font(theme.ui_font(10.5, 400.0))
                    .color(theme.text_secondary())
                    .w_full()
                    .wrap(),
            )
        }))
        .child(
            text(subtitle)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .truncate()
                .mt(if described.is_empty() { 4.0 } else { 0.0 }),
        )
        .child(if !p.tags.is_empty() { tag_pills } else { el() })
        .child(spacer())
        .child(fit_row(s, &format!("tl/card-foot/{}", p.id), || {
            row()
                .pt(4.0)
                .center_y()
                .gap(8.0)
                .child(stars)
                .child(spacer())
                .child(skinned_button(
                    &format!("tl/det/{}", p.id),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-list"),
                    Some(tr("common.details")),
                    None,
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.open_preset_details(&pid_det);
                    },
                ))
                .child(skinned_button(
                    &format!("tl/load/{}", p.id),
                    theme,
                    &s.assets,
                    if active { ButtonLook::Edged } else { ButtonLook::Primary },
                    narrow_icon(if active { "ui-check" } else { "ui-next" }),
                    Some(if active { tr("common.loaded") } else { tr("common.load") }),
                    (!icons_only()).then_some(68.0),
                    26.0,
                    10.5,
                    false,
                    move |s| {
                        s.request_preset_action(PendingPresetAction::LoadPreset(pid_load.clone()));
                    },
                ))
        }))
}

fn build_your_presets_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_local_search.text.to_lowercase();
    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let local_filter = s.effective_preset_filter(s.tones_local_filter);

    // Resolve deleted/missing folder IDs back to All Presets (matching localPresets.ts::resolveFolderId)
    let folder = match s.tones_local_folder.as_str() {
        "" | "__recents__" | "__favorites__" => s.tones_local_folder.as_str(),
        fid if find_folder_recursive(&s.client.ext.preset_folders, fid).is_some() => fid,
        _ => "",
    };

    let passes_source = |p: &crate::model::PresetSummary| -> bool {
        if !s.client.preset_passes_source(p)
            && !(local_filter == PresetFilter::Favorites && (factory_on || p.source != "factory"))
        {
            return false;
        }

        match local_filter {
            PresetFilter::All => true,
            PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
            PresetFilter::Factory => p.source == "factory",
            PresetFilter::User => p.source != "factory",
        }
    };

    let source_presets: Vec<&crate::model::PresetSummary> =
        s.client.preset_list.iter().filter(|p| passes_source(p)).collect();

    let count_in_folder = |fid: &str| -> usize {
        if fid == "__recents__" {
            source_presets
                .iter()
                .filter(|p| s.client.ext.preset_recents.iter().any(|r| r == &p.id))
                .count()
        } else if fid == "__favorites__" {
            source_presets
                .iter()
                .filter(|p| s.client.favorite_preset_ids.contains(&p.id))
                .count()
        } else if fid.is_empty() {
            source_presets.len()
        } else if let Some(f) = find_folder_recursive(&s.client.ext.preset_folders, fid) {
            let mut set = std::collections::HashSet::new();
            collect_folder_preset_ids(f, &mut set);
            source_presets.iter().filter(|p| set.contains(p.id.as_str())).count()
        } else {
            0
        }
    };

    let folder_set: Option<std::collections::HashSet<&str>> = if folder == "__recents__" {
        Some(s.client.ext.preset_recents.iter().map(|x| x.as_str()).collect())
    } else if folder == "__favorites__" {
        Some(s.client.favorite_preset_ids.iter().map(|x| x.as_str()).collect())
    } else if !folder.is_empty() {
        find_folder_recursive(&s.client.ext.preset_folders, folder).map(|f| {
            let mut set = std::collections::HashSet::new();
            collect_folder_preset_ids(f, &mut set);
            set
        })
    } else {
        None
    };

    let in_folder: Vec<&crate::model::PresetSummary> = source_presets
        .iter()
        .copied()
        .filter(|p| folder_set.as_ref().is_none_or(|set| set.contains(p.id.as_str())))
        .collect();
    let in_folder_count = in_folder.len();

    // Collect tags present in the current folder (matching localPresets.ts::collectPresetTags)
    let mut folder_tags: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for p in &in_folder {
        for tg in &p.tags {
            let trimmed = tg.trim();

            if !trimmed.is_empty() {
                folder_tags.insert(trimmed.to_string());
            }
        }
    }

    let folder_tags_vec: Vec<String> = folder_tags.into_iter().collect();
    let effective_tag = if !s.tones_local_tag_filter.is_empty()
        && folder_tags_vec
            .iter()
            .any(|t| t.eq_ignore_ascii_case(&s.tones_local_tag_filter))
    {
        s.tones_local_tag_filter.clone()
    } else {
        String::new()
    };
    let tag_filter_lower = effective_tag.to_lowercase();

    let mut filtered: Vec<&crate::model::PresetSummary> = in_folder
        .into_iter()
        .filter(|p| tag_filter_lower.is_empty() || p.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter_lower)))
        .filter(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
                || p.description.to_lowercase().contains(&query)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .collect();

    if folder == "__recents__" {
        filtered.sort_by_key(|p| {
            s.client
                .ext
                .preset_recents
                .iter()
                .position(|id| id == &p.id)
                .unwrap_or(usize::MAX)
        });
    } else if s.tones_local_sort_rating {
        filtered.sort_by(|a, b| {
            let ra = s.client.ext.preset_ratings.get(&a.id).copied().unwrap_or(0);
            let rb = s.client.ext.preset_ratings.get(&b.id).copied().unwrap_or(0);
            rb.cmp(&ra).then_with(|| compare_names(&a.name, &b.name))
        });
    } else {
        filtered.sort_by_cached_key(|p| p.name.to_lowercase());
    }

    let make_fld = |id: String, name: String, count: usize, depth: usize, deletable: bool| {
        let active = folder == id;
        let renaming = s.tones_local_renaming_folder.as_deref() == Some(id.as_str());

        if renaming {
            let id_save = id.clone();
            return row()
                .key(format!("tl/fld-ren/{id}"))
                .w_full()
                .h(28.0)
                .pl(10.0 + (depth as f32) * 12.0)
                .pr(4.0)
                .gap(4.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(24.0)
                        .px(6.0)
                        .center_y()
                        .radius(4.0)
                        .fill(theme.input())
                        .border(1.0, theme.accent())
                        .child(
                            text_input(&s.tones_local_rename_edit, theme.ui_font(11.0, 500.0))
                                .single_line()
                                .label(tr("common.renameFolder"))
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.tones_local_rename_edit)
                                .on_submit(move |s: &mut AppState, _tx| {
                                    let nn = s.tones_local_rename_edit.text.trim().to_string();

                                    if !nn.is_empty() {
                                        s.proto
                                            .send("renamePresetFolder", json!({ "folderId": id_save, "name": nn }));
                                    }

                                    s.tones_local_renaming_folder = None;
                                })
                                .on_key(|s: &mut AppState, ev, _tx| {
                                    if ev.key == Key::Escape {
                                        s.tones_local_renaming_folder = None;
                                        true
                                    } else {
                                        false
                                    }
                                }),
                        ),
                );
        }

        let id_c = id.clone();
        let id_del = id.clone();
        let id_ren = id.clone();
        let name_ren = name.clone();
        let name_del = name.clone();
        let mut r = row()
            .key(format!("tl/fld/{id}"))
            .w_full()
            .h(34.0)
            .pl(12.0 + (depth as f32) * 14.0)
            .pr(10.0)
            .gap(4.0)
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
                    set_alpha(theme.accent(), 0.7)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.06))
            .hover_group()
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_local_folder = id_c.clone();
                s.tones_presets_page = 0;
            })
            .child(
                text(name)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                text(format!("{count}"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted()),
            );

        // Accept preset card drops onto any real folder or All Presets (moves preset into folder)
        if id != "__recents__" && id != "__favorites__" {
            let target_fid = if id.is_empty() {
                "__all__".to_string()
            } else {
                id.clone()
            };
            let target_lbl = if id.is_empty() {
                tr("common.allPresets").to_string()
            } else {
                name_ren.clone()
            };
            r = r
                .accepts_payload(|_s: &AppState, payload| payload.is::<crate::app_state::PresetDrag>())
                .on_payload_drop_as::<AppState, crate::app_state::PresetDrag>(move |s, drag, _pt, _tx| {
                    s.dragging_preset = None;
                    s.proto.move_preset_to_folder(&drag.preset_id, &target_fid);
                    s.client.set_toast(tr_args(
                        "tones.movedTo",
                        &[("name", &drag.name), ("targetLbl", &target_lbl)],
                    ));
                });
        }

        if deletable && depth > 0 {
            let id_up = id.clone();
            r = r.child(
                skinned_button(
                    &format!("tl/fup/{id}"),
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-chevron-left"),
                    None,
                    Some(18.0),
                    18.0,
                    8.5,
                    false,
                    move |s| {
                        s.proto.move_preset_folder(&id_up, "");
                        s.client.set_toast(tr("tones.movedSubfolderToRoot"));
                    },
                )
                .help(tr("tones.moveFolderToRoot"))
                .group_opacity(0.0, 1.0),
            );
        }

        if deletable {
            let id_hover = id.clone();
            r = r.on_hover_change(move |s: &mut AppState, inside, _tx| {
                if inside {
                    s.tones_local_hover_folder = Some(id_hover.clone());
                } else if s.tones_local_hover_folder.as_ref() == Some(&id_hover) {
                    s.tones_local_hover_folder = None;
                }
            });
        }

        // Only one row can show its tools, so the others don't build them.
        if deletable && (active || s.tones_local_hover_folder.as_ref() == Some(&id)) {
            r = r
                .child(
                    skinned_button(
                        &format!("tl/fren/{id}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-pencil"),
                        None,
                        Some(18.0),
                        18.0,
                        8.5,
                        false,
                        move |s| {
                            s.tones_local_renaming_folder = Some(id_ren.clone());
                            s.tones_local_rename_edit = crate::text_field::TextEdit::new(&name_ren);
                        },
                    )
                    .help(tr("common.renameFolder"))
                    .group_opacity(0.0, 1.0),
                )
                .child(
                    skinned_button(
                        &format!("tl/fdel/{id}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        None,
                        Some(18.0),
                        18.0,
                        8.5,
                        false,
                        move |s| {
                            s.ask_confirm(
                                tr("common.deleteFolder2"),
                                tr_args("tones.deleteFolderPresetsInsideWill", &[("nameDel", &name_del)]),
                                tr("common.delete"),
                                ConfirmAction::DeleteFolder(id_del.clone()),
                            );
                        },
                    )
                    .help(tr("common.deleteFolder"))
                    .group_opacity(0.0, 1.0),
                );
        }

        r
    };

    let mut folder_rows: Vec<El> = Vec::new();
    fn push_folders<'a, F, C>(
        folders: &'a [crate::model_ext::PresetFolder],
        depth: usize,
        make: &F,
        count_fn: &C,
        out: &mut Vec<El>,
    ) where
        F: Fn(String, String, usize, usize, bool) -> El,
        C: Fn(&str) -> usize,
    {
        let mut sorted: Vec<&crate::model_ext::PresetFolder> = folders.iter().collect();
        sorted.sort_by(|a, b| compare_names(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)));

        for f in sorted {
            out.push(make(f.id.clone(), f.name.clone(), count_fn(&f.id), depth, true));

            if !f.children.is_empty() {
                push_folders(&f.children, depth + 1, make, count_fn, out);
            }
        }
    }
    push_folders(
        &s.client.ext.preset_folders,
        0,
        &make_fld,
        &count_in_folder,
        &mut folder_rows,
    );

    let narrow = s.is_narrow();
    let mut folder_rail = if narrow {
        col().w_full().h(150.0).px(10.0)
    } else {
        col().w(220.0).h_full().px(24.0).pr(12.0)
    };
    folder_rail = folder_rail
        .py(10.0)
        .gap(5.0)
        .scroll(ScrollSpec::default())
        .child(make_fld(
            "__recents__".into(),
            tr("common.recents").into(),
            count_in_folder("__recents__"),
            0,
            false,
        ))
        .child(make_fld(
            "__favorites__".into(),
            tr("common.favourites").into(),
            count_in_folder("__favorites__"),
            0,
            false,
        ))
        .child(make_fld(
            "".into(),
            tr("common.allPresets").into(),
            count_in_folder(""),
            0,
            false,
        ));

    for fr in folder_rows {
        folder_rail = folder_rail.child(fr);
    }

    folder_rail = folder_rail
        .child(el().w_full().h(1.0).my(6.0).fill(theme.border()))
        .child(
            row()
                .w_full()
                .gap(4.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(24.0)
                        .px(6.0)
                        .center_y()
                        .radius(5.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.tones_local_new_folder, theme.ui_font(10.5, 400.0))
                                .single_line()
                                .label(tr("common.newFolderName"))
                                .placeholder(tr("common.newFolder"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.tones_local_new_folder)
                                .on_submit(|s: &mut AppState, _tx| {
                                    let name = s.tones_local_new_folder.text.trim().to_string();

                                    if !name.is_empty() {
                                        let parent = if s.tones_local_folder.is_empty()
                                            || s.tones_local_folder.starts_with("__")
                                        {
                                            ""
                                        } else {
                                            s.tones_local_folder.as_str()
                                        };
                                        s.proto.create_preset_folder(&name, parent);
                                        s.tones_local_new_folder = crate::text_field::TextEdit::new("");
                                    }
                                }),
                        ),
                )
                .child(skinned_button(
                    "tl/new-fld",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-plus"),
                    None,
                    Some(24.0),
                    24.0,
                    10.0,
                    s.tones_local_new_folder.text.trim().is_empty(),
                    |s| {
                        let name = s.tones_local_new_folder.text.trim().to_string();

                        if !name.is_empty() {
                            let parent = if s.tones_local_folder.is_empty() || s.tones_local_folder.starts_with("__") {
                                ""
                            } else {
                                s.tones_local_folder.as_str()
                            };
                            s.proto.create_preset_folder(&name, parent);
                            s.tones_local_new_folder = crate::text_field::TextEdit::new("");
                        }
                    },
                )),
        );

    let mut filters: Vec<(String, PresetFilter)> = vec![
        (tr("common.all").into(), PresetFilter::All),
        (tr("common.user").into(), PresetFilter::User),
    ];

    if factory_on {
        filters.push((tr("common.factory").into(), PresetFilter::Factory));
    }

    let filter_labels: Vec<String> = filters.iter().map(|(l, _)| l.clone()).collect();
    let filter_vals: Vec<PresetFilter> = filters.iter().map(|(_, f)| *f).collect();
    let filter_seg = segmented(
        "tl/f",
        theme,
        &filter_labels,
        filter_vals.iter().position(|f| *f == local_filter),
        30.0,
        move |s, i| {
            s.tones_local_filter = s.choose_preset_filter(filter_vals[i]);
            s.tones_presets_page = 0;
        },
    );

    let tag_dd = if !folder_tags_vec.is_empty() {
        let tag_cur = folder_tags_vec
            .iter()
            .position(|t| t.eq_ignore_ascii_case(&effective_tag));
        let mut tag_items = vec![DropdownItem::new(tr("common.allTags"), tag_cur.is_none())];
        tag_items.extend(
            folder_tags_vec
                .iter()
                .enumerate()
                .map(|(i, t)| DropdownItem::new(t.clone(), tag_cur == Some(i))),
        );
        let tags_pick = folder_tags_vec.clone();
        dropdown(
            "tl/tag-dd",
            s,
            theme,
            tag_cur
                .map(|i| folder_tags_vec[i].as_str())
                .unwrap_or(tr("common.allTags")),
            Some(124.0),
            30.0,
            tag_items,
            move |s, i| {
                s.tones_local_tag_filter = if i == 0 {
                    String::new()
                } else {
                    tags_pick[i - 1].clone()
                };
                s.tones_presets_page = 0;
            },
        )
    } else {
        el()
    };

    let sort_dd = dropdown(
        "tl/sort",
        s,
        theme,
        if s.tones_local_sort_rating {
            tr("common.topRated")
        } else {
            tr("common.nameAZ2")
        },
        Some(128.0),
        30.0,
        vec![
            DropdownItem::new(tr("common.nameAZ2"), !s.tones_local_sort_rating),
            DropdownItem::new(tr("common.topRated"), s.tones_local_sort_rating),
        ],
        |s, i| s.tones_local_sort_rating = i == 1,
    );

    let count_summary = if filtered.len() != in_folder_count {
        tr_args(
            "tones.ofPresets",
            &[("count", &filtered.len()), ("inFolderCount", &in_folder_count)],
        )
    } else {
        tr_args("mixer.presets", &[("count", &filtered.len())])
    };

    // Single inline toolbar matching WebView tones-local-presets.html (Setlist toggle on right)
    let toolbar = fit_row(s, "tl/toolbar", || {
        row()
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(140.0)
                    .max_w(250.0)
                    .h(30.0)
                    .px(10.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(icon_el(&s.assets, "ui-search", 12.0, theme.text_muted()))
                    .child(
                        text_input(&s.tones_local_search, theme.ui_font(12.0, 400.0))
                            .single_line()
                            .label(tr("presets.searchYourPresets"))
                            .placeholder(tr("common.searchPresets"), theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| {
                                s.tones_presets_page = 0;
                                &mut s.tones_local_search
                            }),
                    ),
            )
            .child(filter_seg)
            .child(tag_dd)
            .child(sort_dd)
            .child(
                text(count_summary)
                    .font(theme.ui_font(11.0, 500.0))
                    .color(theme.text_secondary()),
            )
            .child(spacer())
            // The setlist has no room beside the presets in a narrower window.
            .children((s.viewport[0] >= 900.0).then(|| {
                skinned_button(
                    "tl/sl-toggle",
                    theme,
                    &s.assets,
                    if s.tones_local_setlist_open {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-pads"),
                    Some(tr("common.setlist")),
                    None,
                    30.0,
                    11.0,
                    false,
                    |s| {
                        s.tones_local_setlist_open = !s.tones_local_setlist_open;
                        s.proto.set_app_setting(
                            &mut s.client,
                            app_config::TONES_LOCAL_SETLIST_PANEL,
                            json!(s.tones_local_setlist_open),
                        );
                    },
                )
                .help(tr("tones.showTheSetlistBuilder"))
            }))
    });

    const PRESET_PAGE_SIZE: usize = 48;
    let total_preset_pages = (filtered.len() + PRESET_PAGE_SIZE - 1) / PRESET_PAGE_SIZE;
    let cur_preset_page = if total_preset_pages == 0 {
        0
    } else {
        s.tones_presets_page.min(total_preset_pages - 1)
    };
    let page_start = cur_preset_page * PRESET_PAGE_SIZE;

    // Cards keep Nano Q's least width, so their buttons fit: a small iPad gets fewer columns.
    let wide = s.is_wide();
    let setlist_shown = s.tones_local_setlist_open && s.viewport[0] >= 900.0;
    let beside = if wide || s.is_portrait_stack() { 0.0 } else { 61.0 }
        + if narrow { 0.0 } else { 221.0 }
        + 28.0
        + if setlist_shown { 311.0 } else { 0.0 };
    let fitting = ((s.viewport[0] - beside + 10.0) / (if wide { 230.0 } else { 190.0 } + 10.0)) as usize;
    let cols = fitting.clamp(
        1,
        if s.tones_local_setlist_open && s.viewport[0] < 1300.0 {
            2
        } else {
            3
        },
    );
    // Only the rows in view are built at first, then half a screen either side of them: with every
    // card built, even 21 presets doubled the work of opening Tones.
    let (ahead, edge) = if s.preset_rows_ahead { (0.5, 0.25) } else { (0.06, 0.02) };
    let shown: std::rc::Rc<[usize]> = filtered
        .iter()
        .skip(page_start)
        .take(PRESET_PAGE_SIZE)
        .filter_map(|p| s.client.preset_list.iter().position(|q| std::ptr::eq(q, *p)))
        .collect();
    let mut grid = col().w_full().gap(10.0);

    if !shown.is_empty() {
        let theme = *theme;
        grid = grid.child(
            col()
                .key("tl/rows")
                .w_full()
                .gap(10.0)
                .growth(GrowthSpec::default())
                .virtual_rows(
                    shown.len().div_ceil(cols),
                    136.0,
                    |_: &AppState, i| format!("tl/row/{i}").into(),
                    move |s: &AppState, i| {
                        let mut r = row().w_full().gap(10.0);

                        for n in i * cols..(i + 1) * cols {
                            r = r.child(match shown.get(n).and_then(|&at| s.client.preset_list.get(at)) {
                                Some(p) => preset_card(s, &theme, p),
                                None => el().grow(1.0).min_w(0.0),
                            });
                        }

                        r
                    },
                )
                .virtual_overscan(ahead, edge),
        );
    }

    if total_preset_pages > 1 {
        grid = grid.child(
            row()
                .w_full()
                .pt(8.0)
                .justify_center()
                .center_y()
                .gap(10.0)
                .child(skinned_button(
                    "tl/prev-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-prev"),
                    Some(tr("common.prev")),
                    None,
                    24.0,
                    10.0,
                    cur_preset_page == 0,
                    |s| {
                        s.tones_presets_page = s.tones_presets_page.saturating_sub(1);
                    },
                ))
                .child(
                    text(tr_args(
                        "tones.pagePresets",
                        &[
                            ("curPresetPage", &(cur_preset_page + 1)),
                            ("totalPresetPages", &total_preset_pages),
                            ("count", &filtered.len()),
                        ],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.text_secondary()),
                )
                .child(skinned_button(
                    "tl/next-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-next"),
                    Some(tr("common.next")),
                    None,
                    24.0,
                    10.0,
                    cur_preset_page + 1 >= total_preset_pages,
                    |s| {
                        s.tones_presets_page += 1;
                    },
                )),
        );
    }

    if filtered.is_empty() {
        let empty_msg = if in_folder_count > 0 {
            tr("common.noPresetsMatchThisSearch")
        } else if folder == "__favorites__" {
            tr("common.noFavouritesYetUseThe")
        } else if folder == "__recents__" {
            tr("common.presetsYouLoadWillShow")
        } else if !folder.is_empty() {
            tr("common.thisFolderIsEmpty")
        } else {
            tr("common.noPresetsOnThisMachine")
        };
        grid = grid.child(
            col()
                .w_full()
                .py(36.0)
                .items_center()
                .gap(10.0)
                .child(
                    text(empty_msg)
                        .font(theme.ui_font(12.5, 500.0))
                        .color(theme.text_muted()),
                )
                .child(
                    if folder.is_empty() && in_folder_count == 0 && s.client.ext.feature_enabled("toneSharing") {
                        skinned_button(
                            "tl/browse-com",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            None,
                            Some(tr("common.browseCommunityPresets")),
                            None,
                            28.0,
                            11.0,
                            false,
                            |s| {
                                s.tones_tab = 0;

                                if s.client.ext.community_items.is_empty() {
                                    s.proto.fetch_community(&mut s.client, "items", "");
                                }
                            },
                        )
                    } else {
                        el()
                    },
                ),
        );
    }

    let center_col = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .child(toolbar)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(grid),
        );

    let mut root_row = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(with_menu(theme, narrow, folder_rail, center_col).h_full());

    if s.tones_local_setlist_open && s.viewport[0] >= 900.0 {
        root_row = root_row.child(el().w(1.0).h_full().fill(theme.border())).child(
            col()
                .w(310.0)
                .h_full()
                .min_h(0.0)
                .padding(12.0)
                .fill(theme.surface())
                .child(setlist::build_setlist_bank_view(s, theme, true)),
        );
    }

    root_row
}

// ── Tab 2: TONE3000 Browser (`tones_t3k.rs`) ───────────────────────────────────

// ── Tab 3: Library — Models & IRs (`tones-models.html`) ────────────────────────

/// The node a row loads on. A node whose slot category fits the file comes first (a pedal model
/// on the NAM pedal, a reverb IR on the convolution reverb), the selected one before the rest;
/// failing that, the selected node if it takes the type, else the first that does.
fn library_load_target(s: &AppState, resource_type: &str, category: &str) -> Option<String> {
    let p = s.client.active_preset.as_ref()?;
    let info = |n: &crate::model::GraphNode| s.client.find_effect_type(&n.node_type);
    let takes =
        |n: &crate::model::GraphNode| info(n).is_some_and(|e| e.resource_type.eq_ignore_ascii_case(resource_type));
    let fits = |n: &crate::model::GraphNode| {
        takes(n)
            && !category.is_empty()
            && crate::model_ext::resource_slot_category_hint(
                &p.graph,
                n,
                info(n).map(|e| e.category.as_str()).unwrap_or(""),
                resource_type,
            )
            .is_some_and(|h| crate::model_ext::category_matches_hint(category, h))
    };
    let selected = p.graph.find_node(&s.selected_node_id);
    selected
        .filter(|n| fits(n))
        .or_else(|| p.graph.nodes.iter().find(|n| fits(n)))
        .or_else(|| selected.filter(|n| takes(n)))
        .or_else(|| p.graph.nodes.iter().find(|n| takes(n)))
        .map(|n| n.id.clone())
}

/// The floating chain strip shown while a Models & IRs row is dragged: every node that takes the
/// file is a drop target, the one ▶ and Load on Node would use marked first (as Nano Q's strip).
pub fn build_library_drop_strip(s: &AppState, theme: &Theme) -> El {
    let Some(d) = s.dragging_library.as_ref() else {
        return el();
    };
    let Some(p) = s.client.active_preset.as_ref() else {
        return el();
    };
    let best = library_load_target(s, &d.resource_type, &d.category);
    let mut chips = row().gap(8.0).center_y().flex_wrap();
    let mut any = false;

    for n in &p.graph.nodes {
        let Some(info) = s.client.find_effect_type(&n.node_type) else {
            continue;
        };

        if !info.resource_type.eq_ignore_ascii_case(&d.resource_type) {
            continue;
        }

        any = true;
        let label = if n.title.is_empty() {
            info.name.clone()
        } else {
            n.title.clone()
        };
        let current = n
            .resource_at(0)
            .and_then(|r| {
                s.client
                    .find_library_resource(&r.resource_type, &r.resource_id)
                    .map(|l| l.name.clone())
            })
            .unwrap_or_default();
        let hover = s.library_drop_hover.as_deref() == Some(n.id.as_str());
        let is_best = best.as_deref() == Some(n.id.as_str());
        let (nid_h, nid_drop, rtype) = (n.id.clone(), n.id.clone(), d.resource_type.clone());
        let label_drop = label.clone();
        chips = chips.child(
            col()
                .key(format!("tlib/drop/{}", n.id))
                .min_w(150.0)
                .px(12.0)
                .py(8.0)
                .gap(2.0)
                .radius(8.0)
                .fill(if hover { theme.accent() } else { theme.card() })
                .border(
                    if is_best || hover { 2.0 } else { 1.0 },
                    if is_best || hover {
                        theme.accent()
                    } else {
                        theme.border()
                    },
                )
                .accepts_payload(move |_s: &AppState, payload| {
                    payload
                        .downcast_ref::<crate::app_state::LibraryResourceDrag>()
                        .is_some_and(|x| x.resource_type.eq_ignore_ascii_case(&rtype))
                })
                .on_payload_hover(move |s: &mut AppState, h, _tx| {
                    if h.left() {
                        if s.library_drop_hover.as_deref() == Some(nid_h.as_str()) {
                            s.library_drop_hover = None;
                        }
                    } else {
                        s.library_drop_hover = Some(nid_h.clone());
                    }
                })
                .on_payload_drop_as::<AppState, crate::app_state::LibraryResourceDrag>(move |s, x, _pt, _tx| {
                    s.dragging_library = None;
                    s.library_drop_hover = None;

                    if x.indexed_only {
                        s.proto.set_node_resource_with_path(
                            &mut s.client,
                            &nid_drop,
                            &x.resource_type,
                            "",
                            &x.file_path,
                            0,
                        );
                    } else {
                        s.proto
                            .set_node_resource(&mut s.client, &nid_drop, &x.resource_type, &x.library_id, 0);
                    }

                    s.request_response_if_needed();
                    s.client.set_toast(tr_args(
                        "tones.loadedOn",
                        &[("name", &x.name), ("labelDrop", &label_drop)],
                    ));
                })
                .child(
                    text(label)
                        .font(theme.ui_font(11.5, 700.0))
                        .color(if hover { theme.on_accent() } else { theme.text() })
                        .truncate(),
                )
                .child(
                    text(if current.is_empty() {
                        tr("common.empty").to_string()
                    } else {
                        current
                    })
                    .font(theme.ui_font(9.5, 500.0))
                    .color(if hover { theme.on_accent() } else { theme.text_muted() })
                    .truncate(),
                ),
        );
    }

    let body = if any {
        chips
    } else {
        row().child(
            text(tr("tones.noEffectInThisChain"))
                .font(theme.ui_font(11.0, 500.0))
                .color(theme.text_muted()),
        )
    };
    el().absolute(0.0, 0.0).w_full().h_full().child(
        col()
            .key("tlib/drop-strip")
            .absolute(16.0, (s.viewport[1] - 150.0).max(80.0))
            .w((s.viewport[0] - 32.0).max(200.0))
            .padding(12.0)
            .gap(8.0)
            .radius(12.0)
            .fill(theme.modal_bg())
            .border(1.0, theme.accent())
            .shadow(12.0, 28.0, crate::theme::argb(0x99000000))
            .child(
                text(tr_args("tones.dropOnAnEffect", &[("name", &d.name)]))
                    .font(theme.ui_font(10.0, 700.0).tracking(0.6))
                    .color(theme.text_muted())
                    .truncate(),
            )
            .child(body),
    )
}

/// Loads a row for a listen, remembering what its node held the first time.
fn audition_row(s: &mut AppState, row: &UnifiedLibRow) {
    let Some(nid) = library_load_target(s, &row.resource_type, &row.category) else {
        s.client.set_toast(tr("tones.noEffectInTheChain"));
        return;
    };
    let same_session = s
        .audition
        .as_ref()
        .is_some_and(|a| a.node_id == nid && a.preset_id == s.client.active_preset_id);

    if !same_session {
        let (orig_id, orig_path, label) = s
            .client
            .active_preset
            .as_ref()
            .and_then(|p| p.graph.find_node(&nid))
            .map(|n| {
                let r = n.resource_at(0);
                (
                    r.map(|r| r.resource_id.clone()).unwrap_or_default(),
                    r.map(|r| r.file_path.clone()).unwrap_or_default(),
                    if n.title.is_empty() {
                        s.client
                            .find_effect_type(&n.node_type)
                            .map(|e| e.name.clone())
                            .unwrap_or_default()
                    } else {
                        n.title.clone()
                    },
                )
            })
            .unwrap_or_default();
        s.audition = Some(crate::app_state::AuditionState {
            preset_id: s.client.active_preset_id.clone(),
            node_id: nid.clone(),
            node_label: label,
            resource_type: row.resource_type.clone(),
            original_id: orig_id,
            original_path: orig_path,
            current_key: String::new(),
            current_name: String::new(),
        });
    }

    if row.is_indexed_only {
        s.proto
            .set_node_resource_with_path(&mut s.client, &nid, &row.resource_type, "", &row.file_path, 0);
    } else {
        s.proto
            .set_node_resource(&mut s.client, &nid, &row.resource_type, &row.library_id, 0);
    }

    s.request_response_if_needed();

    if let Some(a) = s.audition.as_mut() {
        a.current_key = row.key.clone();
        a.current_name = row.name.clone();
    }
}

/// The audition bar: what is playing on which node, its neighbours in the list, Keep and Put back.
fn build_audition_bar(s: &AppState, theme: &Theme, combined: &[UnifiedLibRow]) -> El {
    let Some(a) = s.audition.as_ref() else { return el() };
    let node_alive = a.preset_id == s.client.active_preset_id
        && s.client
            .active_preset
            .as_ref()
            .is_some_and(|p| p.graph.find_node(&a.node_id).is_some());

    if !node_alive {
        return el();
    }

    let same_kind: Vec<&UnifiedLibRow> = combined
        .iter()
        .filter(|r| r.resource_type.eq_ignore_ascii_case(&a.resource_type))
        .collect();
    let pos = same_kind.iter().position(|r| r.key == a.current_key);
    let neighbour = |step: isize| -> Option<UnifiedLibRow> {
        let n = same_kind.len() as isize;

        if n == 0 {
            return None;
        }

        let i = match pos {
            Some(p) => (p as isize + step).rem_euclid(n),
            None => 0,
        };

        same_kind.get(i as usize).map(|r| (*r).clone())
    };
    let (prev, next) = (neighbour(-1), neighbour(1));
    let has_steps = same_kind.len() > 1;
    row()
        .key("tlib/audition")
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(theme.accent_tint())
        .border(1.0, theme.accent())
        .child(icon_el(&s.assets, "ui-play", 11.0, theme.accent()))
        .child(
            text(tr_args(
                "tones.listeningToOn",
                &[("name", &a.current_name), ("nodeLabel", &a.node_label)],
            ))
            .font(theme.ui_font(11.0, 600.0))
            .color(theme.text())
            .truncate()
            .grow(1.0)
            .min_w(0.0),
        )
        .child(skinned_button(
            "tlib/aud/prev",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-prev"),
            None,
            Some(24.0),
            24.0,
            11.0,
            !has_steps,
            move |s| {
                if let Some(r) = &prev {
                    audition_row(s, r);
                }
            },
        ))
        .child(skinned_button(
            "tlib/aud/next",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-next"),
            None,
            Some(24.0),
            24.0,
            11.0,
            !has_steps,
            move |s| {
                if let Some(r) = &next {
                    audition_row(s, r);
                }
            },
        ))
        .child(skinned_button(
            "tlib/aud/keep",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-check"),
            Some(tr("common.keep")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                s.audition = None;
            },
        ))
        .child(skinned_button(
            "tlib/aud/back",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-undo"),
            Some(tr("tones.putBack")),
            None,
            24.0,
            10.0,
            false,
            |s| {
                if let Some(a) = s.audition.take() {
                    if !a.original_id.is_empty() || a.original_path.is_empty() {
                        s.proto
                            .set_node_resource(&mut s.client, &a.node_id, &a.resource_type, &a.original_id, 0);
                    } else {
                        s.proto.set_node_resource_with_path(
                            &mut s.client,
                            &a.node_id,
                            &a.resource_type,
                            "",
                            &a.original_path,
                            0,
                        );
                    }

                    s.request_response_if_needed();
                }
            },
        ))
}

#[derive(Clone)]
struct UnifiedLibRow {
    key: String,
    name: String,
    resource_type: String,
    category: String,
    creator: String,
    gear: String,
    architecture_version: String,
    file_path: String,
    library_id: String,
    index_entry_id: String,
    index_status: String,
    tags: Vec<String>,
    input_level_dbu: Option<f64>,
    esr: Option<f64>,
    modified_ms: i64,
    is_indexed_only: bool,
    size_bytes: u64,
    pack_key: String,
    pack_title: String,
}

/// One line of the Library list: a pack's header, or a model (indented inside an open pack).
enum LibLine {
    Pack {
        key: String,
        title: String,
        count: usize,
        creator: String,
        rtype: String,
        open: bool,
    },
    Row(usize, bool),
}

/// The native PackTitleFromNames / `packTitleFromNames`: what a pack's model names start with in
/// common, cut back to a whole word; failing that, the first name's lead or "first + N more".
fn pack_title_from_names(names: &[&str]) -> String {
    let Some(first) = names.first() else {
        return String::new();
    };
    let sep = |c: char| c.is_whitespace() || "-_|:,([".contains(c);
    let fc: Vec<char> = first.chars().collect();
    let mut common = fc.len();

    for n in names {
        let nc: Vec<char> = n.chars().collect();
        let mut i = 0;

        while i < common && i < nc.len() && nc[i].to_lowercase().eq(fc[i].to_lowercase()) {
            i += 1;
        }

        common = i;
    }

    let whole = names.iter().all(|n| {
        let nc: Vec<char> = n.chars().collect();
        nc.len() == common || nc.get(common).is_some_and(|c| sep(*c))
    });

    if !whole {
        while common > 0 && !sep(fc[common - 1]) {
            common -= 1;
        }
    }

    while common > 0 && sep(fc[common - 1]) {
        common -= 1;
    }

    if common >= 3 {
        return fc[..common].iter().collect();
    }

    let head = first
        .split(" - ")
        .next()
        .unwrap_or(first)
        .split(" | ")
        .next()
        .unwrap_or(first)
        .trim();

    if head.chars().count() >= 3 && head.len() < first.len() {
        return head.to_string();
    }

    if names.len() > 1 {
        tr_args("common.more", &[("value", &first), ("count", &(names.len() - 1))])
    } else {
        first.to_string()
    }
}

fn build_models_library_tab(s: &AppState, theme: &Theme) -> El {
    let query = s.tones_lib_search.text.trim().to_lowercase();
    let tag_filter = s.tones_lib_tag_filter.trim().to_lowercase();
    let idx = &s.client.ext.local_index;
    let total_library_count: usize = s.client.resources.values().map(|v| v.len()).sum();

    let src = s.tones_lib_source.as_str();
    let is_folder_source = src == "all_folders" || src.starts_with("folder:");
    let include_library = src == "all" || src == "library" || src == "favorites";
    let extra = &s.tones_lib_extra_filter;
    // A saved filter's further conditions are the library's: the folder index cannot answer them.
    let include_index = (src == "all" || is_folder_source) && !extra.is_active();

    let mut lib_tags: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for list in s.client.resources.values() {
        for r in list {
            for t in &r.tags {
                if !t.trim().is_empty() {
                    lib_tags.insert(t.trim().to_string());
                }
            }
        }
    }

    for (t, _) in &idx.tag_counts {
        if !t.trim().is_empty() {
            lib_tags.insert(t.trim().to_string());
        }
    }

    let mut lib_rows: Vec<UnifiedLibRow> = Vec::new();
    let mut seen_lib_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    if include_library {
        for (rtype, list) in &s.client.resources {
            if s.tones_lib_kind != "all" && !rtype.eq_ignore_ascii_case(&s.tones_lib_kind) {
                continue;
            }

            for r in list {
                seen_lib_ids.insert(r.id.clone());

                if src == "favorites" && !s.client.ext.resource_favorites.contains(&r.id) {
                    continue;
                }

                if s.tones_lib_arch != "any" && !r.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
                    continue;
                }

                if !extra.admits(r) {
                    continue;
                }

                if !tag_filter.is_empty() && !r.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter)) {
                    continue;
                }

                if !query.is_empty()
                    && !r.name.to_lowercase().contains(&query)
                    && !r.category.to_lowercase().contains(&query)
                    && !r.creator.to_lowercase().contains(&query)
                    && !r.gear.to_lowercase().contains(&query)
                    && !r.tags.iter().any(|t| t.to_lowercase().contains(&query))
                {
                    continue;
                }

                lib_rows.push(UnifiedLibRow {
                    key: format!("lib:{}", r.id),
                    name: r.name.clone(),
                    resource_type: r.resource_type.clone(),
                    category: r.category.clone(),
                    creator: r.creator.clone(),
                    gear: r.gear.clone(),
                    architecture_version: r.architecture_version.clone(),
                    file_path: r.file_path.clone(),
                    library_id: r.id.clone(),
                    index_entry_id: String::new(),
                    index_status: String::new(),
                    tags: r.tags.clone(),
                    input_level_dbu: r.input_level_dbu,
                    esr: r.esr,
                    modified_ms: r.modified_ms as i64,
                    is_indexed_only: false,
                    size_bytes: r.size_bytes,
                    pack_key: r.pack_key.clone(),
                    pack_title: r.pack_title.clone(),
                });
            }
        }

        match s.tones_lib_sort.as_str() {
            "modified" | "newest" => lib_rows.sort_by(|a, b| {
                b.modified_ms
                    .cmp(&a.modified_ms)
                    .then_with(|| compare_names(&a.name, &b.name))
            }),
            "size" => lib_rows.sort_by(|a, b| {
                b.size_bytes
                    .cmp(&a.size_bytes)
                    .then_with(|| compare_names(&a.name, &b.name))
            }),
            _ => lib_rows.sort_by(|a, b| compare_names(&a.name, &b.name)),
        }
    }

    let mut idx_rows: Vec<UnifiedLibRow> = Vec::new();

    if include_index {
        for item in &idx.items {
            // Avoid duplicates in "All Resources" when an indexed file is already in the managed library
            if src == "all"
                && (item.already_in_library || (!item.library_id.is_empty() && seen_lib_ids.contains(&item.library_id)))
            {
                continue;
            }

            if s.tones_lib_kind != "all" && !item.resource_type.eq_ignore_ascii_case(&s.tones_lib_kind) {
                continue;
            }

            if s.tones_lib_arch != "any" && !item.architecture_version.eq_ignore_ascii_case(&s.tones_lib_arch) {
                continue;
            }

            if !tag_filter.is_empty() && !item.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_filter)) {
                continue;
            }

            let display = if !item.display_name.is_empty() {
                item.display_name.clone()
            } else {
                item.name.clone()
            };
            idx_rows.push(UnifiedLibRow {
                key: format!(
                    "idx:{}",
                    if !item.index_entry_id.is_empty() {
                        item.index_entry_id.as_str()
                    } else {
                        item.path.as_str()
                    }
                ),
                name: display,
                resource_type: item.resource_type.clone(),
                category: item.category.clone(),
                creator: item.creator.clone(),
                gear: item.gear.clone(),
                architecture_version: item.architecture_version.clone(),
                file_path: item.path.clone(),
                library_id: item.library_id.clone(),
                index_entry_id: item.index_entry_id.clone(),
                index_status: item.index_status.clone(),
                tags: item.tags.clone(),
                input_level_dbu: None,
                esr: None,
                modified_ms: 0,
                is_indexed_only: !item.already_in_library || item.library_id.is_empty(),
                size_bytes: item.size_bytes,
                pack_key: String::new(),
                pack_title: String::new(),
            });
        }
    }

    let lib_match_count = lib_rows.len();
    let idx_total_matches = if include_index {
        if s.tones_lib_arch == "any" && tag_filter.is_empty() {
            idx.query_total.max(idx_rows.len())
        } else {
            idx_rows.len()
        }
    } else {
        0
    };
    let display_total = lib_match_count + idx_total_matches;

    let mut combined: Vec<UnifiedLibRow> = Vec::with_capacity(lib_rows.len() + idx_rows.len());
    combined.extend(lib_rows);
    combined.extend(idx_rows);

    let src_btn = |id: String, lbl: String, badge: Option<usize>| {
        let active = s.tones_lib_source == id;
        let id_c = id.clone();
        let mut r = row()
            .key(format!("tlib/src/{id}"))
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(4.0)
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
                    set_alpha(theme.accent(), 0.7)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_lib_source = id_c.clone();
                s.tones_lib_extra_filter = LibraryFilter::default();
                s.tones_lib_places_open = false;
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            })
            .child(
                text(lbl)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text())
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            );

        if let Some(cnt) = badge {
            r = r.child(
                text(format!("{cnt}"))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted()),
            );
        }

        r
    };

    let all_badge = if idx.total_entries == 0 {
        // No folder files: the facet total counts the library's own entries again.
        Some(total_library_count)
    } else if idx.all_facet_total > 0 {
        Some(total_library_count + idx.all_facet_total)
    } else if idx.total_entries > 0 {
        Some(total_library_count.max(idx.total_entries))
    } else {
        Some(total_library_count)
    };

    let rail_heading = |t: &str| {
        text(t.to_uppercase())
            .font(theme.ui_font(9.5, 700.0).tracking(0.7))
            .color(theme.text_secondary())
            .px(8.0)
            .pt(10.0)
            .pb(2.0)
    };
    // The compact layout has no room beside the list: a button in the toolbar opens these over it.
    let above = !s.is_wide();
    let mut rail = if above {
        col().w_full().h(180.0).px(10.0)
    } else {
        col().w(220.0).h_full().px(24.0).pr(12.0)
    };
    rail = rail
        .py(10.0)
        .gap(3.0)
        .scroll(ScrollSpec::default())
        .child(src_btn("all".into(), tr("common.all").into(), all_badge))
        .child(rail_heading(tr("common.library")))
        .child(src_btn(
            "library".into(),
            tr("common.allLibrary").into(),
            Some(total_library_count),
        ))
        .child(src_btn(
            "favorites".into(),
            tr("common.favourites").into(),
            Some(s.client.ext.resource_favorites.len()),
        ))
        .child(rail_heading(tr("common.folders")))
        .child(src_btn(
            "all_folders".into(),
            tr("common.allFolders").into(),
            Some(idx.total_entries),
        ));

    let folder_list: Vec<(String, String)> = if !s.client.ext.folder_roots.is_empty() {
        s.client
            .ext
            .folder_roots
            .iter()
            .map(|r| {
                let lbl = if !r.label.is_empty() {
                    r.label.clone()
                } else {
                    std::path::Path::new(&r.path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&r.path)
                        .to_string()
                };
                (r.path.clone(), lbl)
            })
            .collect()
    } else {
        s.client
            .ext
            .watch_folders
            .iter()
            .map(|wf| {
                let short = std::path::Path::new(wf)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(wf.as_str())
                    .to_string();
                (wf.clone(), short)
            })
            .collect()
    };

    if !folder_list.is_empty() {
        for (wf_path, wf_lbl) in folder_list {
            let wf_rm = wf_path.clone();
            let wf_lbl_rm = wf_lbl.clone();
            let id = format!("folder:{wf_path}");
            let active = s.tones_lib_source == id;
            let id_c = id.clone();
            let wf_click = wf_path.clone();
            let wf_exists = std::path::Path::new(&wf_path).exists();
            rail = rail.child(
                row()
                    .key(format!("tlib/src/{id}"))
                    .w_full()
                    .h(28.0)
                    .pl(10.0)
                    .pr(4.0)
                    .gap(4.0)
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
                        s.tones_lib_source = id_c.clone();
                        s.tones_lib_extra_filter = LibraryFilter::default();
                        s.tones_lib_places_open = false;
                        s.tones_lib_browse_dir = wf_click.clone();
                        s.tones_lib_page = 0;
                        s.client.ext.local_index.last_query_sig.clear();
                        s.proto.list_resource_folder(&wf_click);
                    })
                    .child(icon_el(
                        &s.assets,
                        "ui-folder",
                        11.5,
                        if active { theme.accent() } else { theme.text_muted() },
                    ))
                    .child(
                        text(if wf_exists {
                            wf_lbl
                        } else {
                            tr_args("tones.offline", &[("wfLbl", &wf_lbl)])
                        })
                        .font(theme.ui_font(11.0, if active { 600.0 } else { 500.0 }))
                        .color(if !wf_exists {
                            theme.warning()
                        } else if active {
                            theme.accent()
                        } else {
                            theme.text()
                        })
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                    )
                    .child(
                        skinned_button(
                            &format!("tlib/rmf/{wf_path}"),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(18.0),
                            18.0,
                            8.5,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("library.removeFromList2"),
                                    tr_args("library.removeFromTheListIts", &[("label", &wf_lbl_rm)]),
                                    tr("common.remove"),
                                    ConfirmAction::RemoveLibraryFolder(wf_rm.clone()),
                                );
                            },
                        )
                        .help(tr("library.removeFromList2")),
                    ),
            );
        }
    }

    if idx.total_entries > 0 || idx.running {
        let status_txt = if idx.running {
            tr_args("tones.indexingFound", &[("totalEntries", &idx.total_entries)])
        } else {
            tr_args("tones.filesIndexedOnDisk", &[("totalEntries", &idx.total_entries)])
        };
        rail = rail.child(el().w_full().h(1.0).my(4.0).fill(theme.border())).child(
            text(status_txt)
                .font(theme.ui_font(9.5, 500.0))
                .color(if idx.running {
                    theme.accent()
                } else {
                    theme.text_muted()
                })
                .px(8.0)
                .py(2.0),
        );
    }

    // Storage MB readout for library resources
    {
        let total_bytes: u64 = s
            .client
            .resources
            .values()
            .flat_map(|v| v.iter())
            .map(|r| r.size_bytes)
            .sum();

        if total_bytes > 0 {
            let mb = total_bytes as f64 / (1024.0 * 1024.0);
            rail = rail.child(
                text(tr_args("tones.libraryStorageMb", &[("value", &format!("{:.1}", mb))]))
                    .font(theme.ui_font(9.5, 500.0))
                    .color(theme.text_muted())
                    .px(8.0)
                    .py(2.0),
            );
        }
    }
    // Saved Filters sidebar section (`resources.savedFilters`)
    {
        rail = rail.child(rail_heading(tr("tones.savedFilters")));

        for SavedFilter { name, filter } in s.saved_library_filters() {
            let name_del = name.clone();
            let described = filter.describe();
            rail = rail.child(
                row()
                    .key(format!("tlib/sf/{name}"))
                    .w_full()
                    .h(24.0)
                    .px(8.0)
                    .gap(4.0)
                    .center_y()
                    .radius(5.0)
                    .hover_fill(set_alpha(theme.text(), 0.06))
                    .cursor(Cursor::Pointer)
                    .help(described)
                    .on_press(move |s: &mut AppState| s.apply_library_filter(&filter))
                    .child(
                        text(&name)
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.text_secondary())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        skinned_button(
                            &format!("tlib/sf-del/{name}"),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(16.0),
                            16.0,
                            8.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("library.deleteSavedFilter"),
                                    tr_args("library.deleteTheSavedFilter", &[("name", &name_del)]),
                                    tr("common.delete"),
                                    ConfirmAction::DeleteSavedFilter(name_del.clone()),
                                );
                            },
                        )
                        .help(tr("library.deleteThisSavedFilter")),
                    ),
            );
        }

        rail = rail.child(
            row()
                .w_full()
                .px(4.0)
                .gap(4.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(22.0)
                        .px(6.0)
                        .center_y()
                        .radius(4.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.tones_lib_saved_filter_name, theme.ui_font(10.0, 400.0))
                                .single_line()
                                .label(tr("tones.saveCurrentFilter"))
                                .placeholder(tr("tones.saveFilter"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.tones_lib_saved_filter_name),
                        ),
                )
                .child(skinned_button(
                    "tlib/sf-save",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-plus"),
                    None,
                    Some(22.0),
                    22.0,
                    9.5,
                    s.tones_lib_saved_filter_name.text.trim().is_empty(),
                    |s| {
                        let name = s.tones_lib_saved_filter_name.text.trim().to_string();

                        if !name.is_empty() {
                            let filters = with_saved(s.saved_library_filters(), &name, s.library_filter());
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::RESOURCES_SAVED_FILTERS,
                                to_setting(&filters),
                            );
                            s.tones_lib_saved_filter_name = crate::text_field::TextEdit::new("");
                            s.client.set_toast(tr_args("tones.savedFilter", &[("name", &name)]));
                        }
                    },
                )),
        );
    }

    rail = rail.child(
        row()
            .key("tlib/add-folder")
            .role("button")
            .focusable(true)
            .h(28.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut AppState| s.proto.send("browseResourceFolder", json!({})))
            .child(icon_el(&s.assets, "ui-plus", 10.0, theme.text_secondary()))
            .child(
                text(tr("common.addFolder"))
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text_secondary()),
            ),
    );

    if idx.missing_locations > 0 {
        rail = rail.child(skinned_button(
            "tlib/rm-missing",
            theme,
            &s.assets,
            ButtonLook::Unsaved,
            Some("ui-trash"),
            Some(&tr_args(
                "tones.removeMissing",
                &[("missingLocations", &idx.missing_locations)],
            )),
            None,
            24.0,
            9.5,
            false,
            |s| {
                s.proto.remove_missing_local_index_entries();
                s.client.set_toast(tr("tones.removedMissingFolderEntries"));
            },
        ));
    }

    let count_label = if idx.loading && combined.is_empty() {
        tr("common.searching").to_string()
    } else if include_index && idx.has_more {
        tr_args("tones.loaded", &[("total", &display_total), ("count", &combined.len())])
    } else {
        format!("{display_total}")
    };

    // WebView toolbar: All kinds ▾, ★, Tags ▾, Name (A–Z) ▾, Filters ▾, ⋯, count.
    let kinds: [(&str, &str); 3] = [
        ("all", tr("common.allKinds")),
        ("nam", tr("tones.namModels")),
        ("ir", tr("common.irs")),
    ];
    let kind_cur = kinds.iter().position(|(k, _)| *k == s.tones_lib_kind).unwrap_or(0);
    let kind_dd = dropdown(
        "tlib/kind",
        s,
        theme,
        kinds[kind_cur].1,
        None,
        30.0,
        kinds
            .iter()
            .enumerate()
            .map(|(i, (_, l))| DropdownItem::new(*l, i == kind_cur))
            .collect(),
        move |s, i| {
            s.tones_lib_kind = kinds[i].0.to_string();
            s.tones_lib_page = 0;
        },
    );
    let fav_on = s.tones_lib_source == "favorites";
    let fav_toggle = skinned_button(
        "tlib/fav-only",
        theme,
        &s.assets,
        if fav_on { ButtonLook::Active } else { ButtonLook::Edged },
        Some(if fav_on { "ui-star-filled" } else { "ui-star" }),
        None,
        Some(30.0),
        30.0,
        13.0,
        false,
        move |s| {
            s.tones_lib_source = if s.tones_lib_source == "favorites" {
                "all".to_string()
            } else {
                "favorites".to_string()
            };
            s.tones_lib_page = 0;
            s.client.ext.local_index.last_query_sig.clear();
        },
    )
    .help(tr("common.favouritesOnly"));
    let tag_list: Vec<String> = lib_tags.iter().cloned().collect();
    let tag_cur = tag_list
        .iter()
        .position(|t| t.eq_ignore_ascii_case(&s.tones_lib_tag_filter));
    let tags_for_pick = tag_list.clone();
    let mut tag_items = vec![DropdownItem::new(tr("common.allTags"), tag_cur.is_none())];
    tag_items.extend(
        tag_list
            .iter()
            .enumerate()
            .map(|(i, t)| DropdownItem::new(format!("#{t}"), tag_cur == Some(i))),
    );
    let tags_dd = dropdown(
        "tlib/tags",
        s,
        theme,
        &tag_cur
            .map(|i| format!("#{}", tag_list[i]))
            .unwrap_or_else(|| tr("common.tags").to_string()),
        None,
        30.0,
        tag_items,
        move |s, i| {
            s.tones_lib_tag_filter = if i == 0 {
                String::new()
            } else {
                tags_for_pick[i - 1].clone()
            };
            s.tones_lib_page = 0;
        },
    );
    let sorts: [(&str, &str); 3] = [
        ("name", tr("common.nameAZ")),
        ("modified", tr("common.newest")),
        ("size", tr("tones.largest")),
    ];
    let sort_cur = sorts
        .iter()
        .position(|(k, _)| *k == s.tones_lib_sort || (s.tones_lib_sort == "newest" && *k == "modified"))
        .unwrap_or(0);
    let sort_dd = dropdown(
        "tlib/sort",
        s,
        theme,
        sorts[sort_cur].1,
        None,
        30.0,
        sorts
            .iter()
            .enumerate()
            .map(|(i, (_, l))| DropdownItem::new(*l, i == sort_cur))
            .collect(),
        move |s, i| {
            s.tones_lib_sort = sorts[i].0.to_string();
            s.tones_lib_page = 0;
            s.client.ext.local_index.last_query_sig.clear();
        },
    );
    let archs: [(&str, &str); 3] = [
        ("any", tr("tones.anyArchitecture")),
        ("A2", tr("tones.a2Models")),
        ("A1", tr("tones.a1Models")),
    ];
    let arch_cur = archs.iter().position(|(k, _)| *k == s.tones_lib_arch).unwrap_or(0);
    let group_packs_on = s.client.ext.setting_bool(
        app_config::RESOURCES_LIBRARY_GROUP_PACKS,
        app_config::RESOURCES_LIBRARY_GROUP_PACKS_DEFAULT,
    );
    let filters_dd = dropdown(
        "tlib/filters",
        s,
        theme,
        if arch_cur == 0 && s.tones_lib_status_filter == "all" {
            tr("common.filters")
        } else {
            archs[arch_cur].1
        },
        None,
        30.0,
        vec![
            DropdownItem::header(tr("common.architecture")),
            DropdownItem::new(tr("tones.anyArchitecture"), arch_cur == 0),
            DropdownItem::new(tr("tones.a2Models"), arch_cur == 1),
            DropdownItem::new(tr("tones.a1Models"), arch_cur == 2),
            DropdownItem::header(tr("tones.display")),
            DropdownItem::new(
                if group_packs_on {
                    format!("✓ {}", tr("common.groupPacks"))
                } else {
                    tr("common.groupPacks").to_string()
                },
                group_packs_on,
            ),
            DropdownItem::new(tr("tones.resetAllFilters"), false),
        ],
        move |s, i| match i {
            1..=3 => {
                s.tones_lib_arch = archs[i - 1].0.to_string();
                s.tones_lib_page = 0;
            }
            5 => {
                let next = !s.client.ext.setting_bool(
                    app_config::RESOURCES_LIBRARY_GROUP_PACKS,
                    app_config::RESOURCES_LIBRARY_GROUP_PACKS_DEFAULT,
                );
                s.proto
                    .set_app_setting(&mut s.client, app_config::RESOURCES_LIBRARY_GROUP_PACKS, json!(next));
            }
            6 => {
                s.tones_lib_search = crate::text_field::TextEdit::new("");
                s.tones_lib_kind = "all".to_string();
                s.tones_lib_arch = "any".to_string();
                s.tones_lib_tag_filter.clear();
                s.tones_lib_extra_filter = LibraryFilter::default();
                s.tones_lib_tag_filters.clear();
                s.tones_lib_status_filter = "all".to_string();
                s.tones_lib_page = 0;
                s.client.ext.local_index.last_query_sig.clear();
            }
            _ => {}
        },
    );
    let cleanup_on = s.client.ext.feature_enabled("resourceCleanup") && s.client.ext.feature_enabled("resourceLibrary");
    let mut more_items = vec![
        DropdownItem::new(tr("tones.importNamModel"), false),
        DropdownItem::new(tr("tones.importIr"), false),
        DropdownItem::new(
            if idx.running {
                tr("common.scanning")
            } else {
                tr("tones.rescanLibrary")
            },
            false,
        ),
        DropdownItem::new(tr("common.manageTags"), false),
    ];

    if cleanup_on {
        more_items.push(DropdownItem::new(tr("tones.removeUnused"), false));
    }

    let more_dd = dropdown(
        "tlib/more",
        s,
        theme,
        "⋯",
        Some(52.0),
        30.0,
        more_items,
        |s, i| match i {
            0 => s.proto.send("browseModel", json!({})),
            1 => s.proto.send("browseIR", json!({})),
            2 => {
                s.proto.send("requestResourceLibrary", json!({}));
                s.proto.send("reindexLocalFolders", json!({}));
                s.proto.send("getLocalIndexStatus", json!({}));
                s.client.ext.local_index.last_query_sig.clear();
            }
            3 => {
                s.proto.get_resource_tag_facets("all");
            }
            _ => s.ask_cleanup_unused_resources(),
        },
    );

    let places = above.then(|| {
        let place = match s.tones_lib_source.as_str() {
            "library" => tr("common.allLibrary").to_string(),
            "favorites" => tr("common.favourites").to_string(),
            "all_folders" => tr("common.allFolders").to_string(),
            other => match other.strip_prefix("folder:") {
                Some(path) => std::path::Path::new(path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(path)
                    .to_string(),
                None => tr("common.all").to_string(),
            },
        };

        let look = if s.tones_lib_places_open {
            ButtonLook::Active
        } else {
            ButtonLook::Edged
        };
        skinned_button(
            "tlib/places",
            theme,
            &s.assets,
            look,
            Some("ui-folder"),
            Some(&place),
            None,
            30.0,
            11.0,
            false,
            |s| {
                s.tones_lib_places_open = !s.tones_lib_places_open;
            },
        )
    });
    let toolbar = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(
            row()
                .w(0.0)
                .grow(1.0)
                .min_w(160.0)
                .h(30.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(
                    text_input(&s.tones_lib_search, theme.ui_font(12.0, 400.0))
                        .single_line()
                        .label(tr("common.searchModelsAndIrs"))
                        .placeholder(tr("library.searchModelsAndIrs"), theme.text_muted())
                        .color(theme.text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| {
                            s.tones_lib_page = 0;
                            &mut s.tones_lib_search
                        }),
                ),
        )
        .children(places)
        .child(kind_dd)
        .child(fav_toggle)
        .child(tags_dd)
        .child(sort_dd)
        .child(filters_dd)
        .child(more_dd)
        .child(
            text(count_label)
                .font(theme.ui_font(11.5, 500.0))
                .color(theme.text_secondary()),
        );

    // Tag filter strip + optional Manage Tags panel (from backend `resourceTagFacets`)
    let mut lib_tag_bar = col().w_full().gap(6.0);

    if !s.client.ext.resource_tag_facets.is_empty() {
        let mut mgr = col()
            .w_full()
            .padding(10.0)
            .gap(6.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(
                        text(tr_args(
                            "tones.manageTags",
                            &[("count", &s.client.ext.resource_tag_facets.len())],
                        ))
                        .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                        .color(theme.text_muted()),
                    )
                    .child(spacer())
                    .child(skinned_button(
                        "tlib/mgr-close",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        Some("ui-close"),
                        Some(tr("common.done")),
                        None,
                        22.0,
                        9.5,
                        false,
                        |s| {
                            s.client.ext.resource_tag_facets.clear();
                            s.client.ext.resource_tag_merges.clear();
                        },
                    )),
            );

        if !s.client.ext.resource_tag_merges.is_empty() {
            let mut merges_row = row().w_full().gap(6.0).flex_wrap();

            for (mi, (canon, vars)) in s.client.ext.resource_tag_merges.iter().take(6).enumerate() {
                let others: Vec<String> = vars.iter().map(|(t, _)| t.clone()).filter(|t| t != canon).collect();
                let canon_c = canon.clone();
                let others_c = others.clone();
                merges_row = merges_row.child(skinned_button(
                    &format!("tlib/merge/{mi}"),
                    theme,
                    &s.assets,
                    ButtonLook::Active,
                    None,
                    Some(&tr_args(
                        "tones.merge",
                        &[("others", &others.join(", ")), ("canon", &canon)],
                    )),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        for old in &others_c {
                            s.proto.send(
                                "batchUpdateLibraryResources",
                                json!({ "renameTag": { "from": old, "to": canon_c } }),
                            );
                        }

                        s.proto.get_resource_tag_facets("all");
                    },
                ));
            }

            mgr = mgr.child(merges_row);
        }

        let mut tchips = row().w_full().gap(5.0).flex_wrap();

        for (tg, cnt) in s.client.ext.resource_tag_facets.iter().take(24) {
            let tg_del = tg.clone();
            tchips = tchips.child(
                row()
                    .key(format!("tlib/mt/{tg}"))
                    .h(22.0)
                    .px(8.0)
                    .gap(5.0)
                    .center_y()
                    .radius(11.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text(format!("#{tg} ({cnt})"))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.text()),
                    )
                    .child(
                        el().size(13.0, 13.0)
                            .center()
                            .cursor(Cursor::Pointer)
                            .help(tr("tones.deleteTagAcrossLibrary"))
                            .on_press(move |s: &mut AppState| {
                                s.proto
                                    .send("batchUpdateLibraryResources", json!({ "deleteTag": tg_del }));
                                s.proto.get_resource_tag_facets("all");
                            })
                            .child(icon_el(&s.assets, "ui-close", 8.0, theme.text_muted())),
                    ),
            );
        }

        lib_tag_bar = lib_tag_bar.child(mgr.child(tchips));
    }

    let mut tag_chips_row = row().w_full().gap(4.0).flex_wrap();

    if !lib_tags.is_empty() {
        if !s.tones_lib_tag_filter.is_empty() {
            tag_chips_row = tag_chips_row.child(skinned_button(
                "tlib/tag-clr",
                theme,
                &s.assets,
                ButtonLook::Active,
                Some("ui-close"),
                Some(&format!("#{}", s.tones_lib_tag_filter)),
                None,
                20.0,
                9.0,
                false,
                |s| {
                    s.tones_lib_tag_filter.clear();
                    s.tones_lib_page = 0;
                },
            ));
        }

        for tg in lib_tags.iter().take(12) {
            if tg.eq_ignore_ascii_case(&s.tones_lib_tag_filter) {
                continue;
            }

            let tg_c = tg.clone();
            tag_chips_row = tag_chips_row.child(skinned_button(
                &format!("tlib/tag/{tg}"),
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(&format!("#{tg}")),
                None,
                20.0,
                9.0,
                false,
                move |s| {
                    s.tones_lib_tag_filter = tg_c.clone();
                    s.tones_lib_page = 0;
                },
            ));
        }
    }

    lib_tag_bar = lib_tag_bar.child(tag_chips_row);

    // Live Directory Breadcrumbs & Subdirectories when browsing a folder root (`listResourceFolder`)
    if let Some(root_path) = s.tones_lib_source.strip_prefix("folder:") {
        let cur_dir = if !s.client.ext.folder_browser_path.is_empty() {
            s.client.ext.folder_browser_path.clone()
        } else if !s.tones_lib_browse_dir.is_empty() {
            s.tones_lib_browse_dir.clone()
        } else {
            root_path.to_string()
        };
        let mut bc = row().w_full().gap(4.0).center_y().flex_wrap();
        let root_c = root_path.to_string();
        bc = bc.child(skinned_button(
            "tlib/bc/root",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-folder"),
            Some(tr("common.root")),
            None,
            20.0,
            9.5,
            false,
            move |s| {
                s.tones_lib_browse_dir = root_c.clone();
                s.proto.list_resource_folder(&root_c);
            },
        ));

        if cur_dir != root_path {
            let rel = cur_dir
                .strip_prefix(root_path)
                .unwrap_or(&cur_dir)
                .trim_start_matches(['/', '\\']);
            let mut accum = root_path.to_string();

            for (ci, seg) in rel.split(['/', '\\']).filter(|x| !x.is_empty()).enumerate() {
                accum = format!("{}/{}", accum.trim_end_matches(['/', '\\']), seg);
                let target = accum.clone();
                bc = bc
                    .child(text("/").font(theme.ui_font(9.5, 500.0)).color(theme.text_muted()))
                    .child(skinned_button(
                        &format!("tlib/bc/{ci}"),
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(seg),
                        None,
                        20.0,
                        9.5,
                        false,
                        move |s| {
                            s.tones_lib_browse_dir = target.clone();
                            s.proto.list_resource_folder(&target);
                        },
                    ));
            }
        }

        let mut dirs_row = row().w_full().gap(4.0).flex_wrap();

        for (di, (sd_name, sd_path)) in s.client.ext.folder_browser_dirs.iter().take(16).enumerate() {
            let sd_path = sd_path.clone();
            let sd_label = if sd_name.is_empty() {
                std::path::Path::new(&sd_path)
                    .file_name()
                    .map(|x| x.to_string_lossy().into_owned())
                    .unwrap_or_else(|| sd_path.clone())
            } else {
                sd_name.clone()
            };
            dirs_row = dirs_row.child(skinned_button(
                &format!("tlib/subd/{di}"),
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-folder"),
                Some(&sd_label),
                None,
                22.0,
                9.5,
                false,
                move |s| {
                    s.tones_lib_browse_dir = sd_path.clone();
                    s.proto.list_resource_folder(&sd_path);
                },
            ));
        }

        let mut dir_panel = col().w_full().gap(4.0).child(bc);

        if !s.client.ext.folder_browser_dirs.is_empty() {
            dir_panel = dir_panel.child(dirs_row);
        }

        lib_tag_bar = lib_tag_bar.child(dir_panel);
    }

    let sel_cnt = s.tones_lib_selected.len();
    let bulk_bar = if sel_cnt > 0 {
        let sel_rows_for_del: Vec<(String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && !r.is_indexed_only && !r.library_id.is_empty())
            .map(|r| (r.resource_type.clone(), r.library_id.clone()))
            .collect();
        let sel_rows_for_add: Vec<(String, String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && r.is_indexed_only && !r.file_path.is_empty())
            .map(|r| (r.file_path.clone(), r.resource_type.clone(), r.name.clone()))
            .collect();
        // Rows the bulk tag box edits: library entries by id, folder files by index entry.
        let tag_lib: Vec<(String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && !r.library_id.is_empty())
            .map(|r| (r.resource_type.clone(), r.library_id.clone()))
            .collect();
        let tag_files: Vec<(String, String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && r.library_id.is_empty() && !r.file_path.is_empty())
            .map(|r| (r.index_entry_id.clone(), r.file_path.clone(), r.resource_type.clone()))
            .collect();
        let tag_text = s.tones_lib_bulk_tag.text.trim().to_string();
        let (tl_add, tf_add) = (tag_lib.clone(), tag_files.clone());
        let (tl_rm, tf_rm) = (tag_lib, tag_files);
        let tag_box = row()
            .gap(4.0)
            .center_y()
            .child(
                el().w(120.0)
                    .h(24.0)
                    .px(6.0)
                    .center_y()
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .child(
                        text_input(&s.tones_lib_bulk_tag, theme.ui_font(10.5, 400.0))
                            .single_line()
                            .label(tr("tones.tagForTheSelectedRows"))
                            .placeholder("tag", theme.text_muted())
                            .color(theme.text())
                            .grow(1.0)
                            .min_w(0.0)
                            .on_edit(|s: &mut AppState| &mut s.tones_lib_bulk_tag),
                    ),
            )
            .child(skinned_button(
                "tlib/bulk-tag-add",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-plus"),
                Some(tr("tones.tag")),
                None,
                24.0,
                9.5,
                tag_text.is_empty(),
                move |s| {
                    let tag = s.tones_lib_bulk_tag.text.trim().to_string();

                    if tag.is_empty() {
                        return;
                    }

                    s.proto
                        .batch_update_row_tags(&tl_add, &tf_add, std::slice::from_ref(&tag), &[]);
                    s.client.ext.local_index.last_query_sig.clear();
                    s.tones_lib_bulk_tag = crate::text_field::TextEdit::new("");
                    s.client.set_toast(tr_args(
                        "tones.addedToItemS",
                        &[("tag", &tag), ("count", &(tl_add.len() + tf_add.len()))],
                    ));
                },
            ))
            .child(skinned_button(
                "tlib/bulk-tag-rm",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("tones.untag")),
                None,
                24.0,
                9.5,
                tag_text.is_empty(),
                move |s| {
                    let tag = s.tones_lib_bulk_tag.text.trim().to_string();

                    if tag.is_empty() {
                        return;
                    }

                    s.proto
                        .batch_update_row_tags(&tl_rm, &tf_rm, &[], std::slice::from_ref(&tag));
                    s.client.ext.local_index.last_query_sig.clear();
                    s.tones_lib_bulk_tag = crate::text_field::TextEdit::new("");
                    s.client.set_toast(tr_args(
                        "tones.removedFromItemS",
                        &[("tag", &tag), ("count", &(tl_rm.len() + tf_rm.len()))],
                    ));
                },
            ));
        let sel_nam_ids: Vec<String> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && r.resource_type == "nam" && !r.library_id.is_empty())
            .map(|r| r.library_id.clone())
            .collect();
        let all_visible_keys: Vec<String> = combined.iter().map(|r| r.key.clone()).collect();
        let sel_fav_ids: Vec<String> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && !r.library_id.is_empty())
            .map(|r| r.library_id.clone())
            .collect();
        let sel_cat_items: Vec<(String, String)> = combined
            .iter()
            .filter(|r| s.tones_lib_selected.contains(&r.key) && !r.library_id.is_empty())
            .map(|r| (r.resource_type.clone(), r.library_id.clone()))
            .collect();
        let cat_opts = ["amp", "full-rig", "pedal", "preamp", "cab", "outboard"];
        fit_row(s, "tlib/bulk", || {
            row()
                .px(10.0)
                .py(6.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.accent_tint())
                .border(1.0, theme.accent())
                .child(
                    text(tr_args("library.selected3", &[("selected", &sel_cnt)]))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.accent()),
                )
                .child(skinned_button(
                    "tlib/bulk-all",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-check"),
                    Some(tr("tones.selectAll")),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        for k in &all_visible_keys {
                            s.tones_lib_selected.insert(k.clone());
                        }
                    },
                ))
                .child(if !sel_fav_ids.is_empty() {
                    skinned_button(
                        "tlib/bulk-fav",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-star-filled"),
                        Some(tr("common.favourite")),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            for rid in &sel_fav_ids {
                                s.client.ext.resource_favorites.insert(rid.clone());
                                s.proto
                                    .send("setResourceFavorite", json!({ "resourceId": rid, "favorite": true }));
                            }

                            s.client
                                .set_toast(tr_args("tones.favouritedItemS", &[("count", &sel_fav_ids.len())]));
                        },
                    )
                } else {
                    el()
                })
                .child(if !sel_cat_items.is_empty() {
                    dropdown(
                        "tlib/bulk-cat",
                        s,
                        theme,
                        tr("common.setCategory"),
                        Some(104.0),
                        24.0,
                        cat_opts.iter().map(|c| DropdownItem::new(*c, false)).collect(),
                        move |s, idx| {
                            if let Some(cat) = cat_opts.get(idx) {
                                for (rt, rid) in &sel_cat_items {
                                    s.proto.update_library_resource_category(rt, rid, cat);
                                }

                                s.client.set_toast(tr_args(
                                    "tones.updatedCategoryToForItem",
                                    &[("cat", &cat), ("count", &sel_cat_items.len())],
                                ));
                            }
                        },
                    )
                } else {
                    el()
                })
                .child(
                    if sel_nam_ids.len() >= 2 && s.client.ext.feature_enabled("blendTools") {
                        skinned_button(
                            "tlib/bulk-blend",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-sliders"),
                            Some(tr("common.createBlend")),
                            None,
                            24.0,
                            9.5,
                            false,
                            move |s| {
                                let mappings: Vec<crate::model_ext::BlendModelMapping> = sel_nam_ids
                                    .iter()
                                    .enumerate()
                                    .map(|(i, mid)| {
                                        let val = (i as f64 / (sel_nam_ids.len() - 1).max(1) as f64) * 10.0;
                                        let mut params = std::collections::BTreeMap::new();
                                        params.insert("gain".to_string(), val);
                                        crate::model_ext::BlendModelMapping {
                                            resource_id: mid.clone(),
                                            name: s
                                                .client
                                                .find_library_resource("nam", mid)
                                                .map(|r| r.name.clone())
                                                .unwrap_or_else(|| mid.clone()),
                                            parameter_id: "gain".to_string(),
                                            parameter_value: val,
                                            parameters: params,
                                            level_trim_db: 0.0,
                                        }
                                    })
                                    .collect();
                                let draft = crate::model_ext::BlendDefinition {
                                    id: format!(
                                        "blend-{}",
                                        std::time::SystemTime::now()
                                            .duration_since(std::time::UNIX_EPOCH)
                                            .map(|d| d.as_millis())
                                            .unwrap_or(1)
                                    ),
                                    name: tr("common.newNamBlend").to_string(),
                                    category: "amp".to_string(),
                                    mode: "interpolate".to_string(),
                                    axis: "params".to_string(),
                                    factory: false,
                                    parameters: vec!["gain".to_string()],
                                    models: sel_nam_ids.clone(),
                                    tone_group_id: String::new(),
                                    tone_group_title: String::new(),
                                    model_mappings: mappings,
                                };
                                s.blend_editor_name = crate::text_field::TextEdit::new(&draft.name);
                                s.blend_editor_draft = draft;
                                s.blend_editor_open = true;
                            },
                        )
                    } else {
                        el()
                    },
                )
                .child(spacer())
                .child(tag_box)
                .child(if !sel_rows_for_add.is_empty() {
                    skinned_button(
                        "tlib/bulk-add",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(&tr_args("library.addToLibrary2", &[("name", &sel_rows_for_add.len())])),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            for (fp, rt, nm) in &sel_rows_for_add {
                                s.proto.save_local_library_resource(fp, rt, nm, false);
                            }

                            s.tones_lib_selected.clear();
                            s.client.set_toast(tr_args(
                                "tones.addingFilesToLibrary",
                                &[("count", &sel_rows_for_add.len())],
                            ));
                        },
                    )
                } else {
                    el()
                })
                .child(if !sel_rows_for_del.is_empty() {
                    skinned_button(
                        "tlib/bulk-del",
                        theme,
                        &s.assets,
                        ButtonLook::Unsaved,
                        Some("ui-trash"),
                        Some(&tr_args(
                            "tones.deleteLibraryItems",
                            &[("count", &sel_rows_for_del.len())],
                        )),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            // The engine deletes the app's own copies of these files, so confirm as the
                            // single-row delete does.
                            let n = sel_rows_for_del.len();
                            s.ask_confirm(
                                tr("tones.deleteLibraryItems2"),
                                tr_args("tones.deleteItemSFromYour", &[("value", &n)]),
                                tr_args("common.delete2", &[("name", &n)]),
                                ConfirmAction::DeleteLibraryResources(sel_rows_for_del.clone()),
                            );
                        },
                    )
                } else {
                    el()
                })
                .child(skinned_button(
                    "tlib/bulk-clr",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-close"),
                    Some(tr("tones.clearSelection")),
                    None,
                    24.0,
                    9.5,
                    false,
                    |s| {
                        s.tones_lib_selected.clear();
                    },
                ))
        })
    } else {
        el()
    };

    // Pack grouping (`libraryPacks.ts`): models that came together are one collapsible row. A
    // pack of one is a plain row; every pack starts open while a search or Favourites narrows it.
    let mut pack_members: std::collections::HashMap<&str, Vec<usize>> = std::collections::HashMap::new();

    for (i, r) in combined.iter().enumerate() {
        if !r.pack_key.is_empty() {
            pack_members.entry(r.pack_key.as_str()).or_default().push(i);
        }
    }

    let narrowed = !query.is_empty() || !tag_filter.is_empty() || src == "favorites";
    let mut lines: Vec<LibLine> = Vec::new();
    let mut packs_done: std::collections::HashSet<&str> = std::collections::HashSet::new();

    for (i, r) in combined.iter().enumerate() {
        let members = pack_members.get(r.pack_key.as_str()).filter(|m| m.len() >= 2);
        let Some(members) = members else {
            lines.push(LibLine::Row(i, false));
            continue;
        };

        if !packs_done.insert(r.pack_key.as_str()) {
            continue;
        }

        let title = if r.pack_title.is_empty() {
            let names: Vec<&str> = members.iter().map(|&m| combined[m].name.as_str()).collect();
            pack_title_from_names(&names)
        } else {
            r.pack_title.clone()
        };
        // `sharedCreator`: the one creator every named member shares (blank names ignored).
        let creator = {
            let named: Vec<&str> = members
                .iter()
                .map(|&m| combined[m].creator.trim())
                .filter(|c| !c.is_empty())
                .collect();

            if !named.is_empty() && named.iter().all(|c| *c == named[0]) {
                named[0].to_string()
            } else {
                String::new()
            }
        };
        let rtype = combined[members[0]].resource_type.to_uppercase();
        let open = s.tones_lib_pack_open.get(&r.pack_key).copied().unwrap_or(narrowed);
        lines.push(LibLine::Pack {
            key: r.pack_key.clone(),
            title,
            count: members.len(),
            creator,
            rtype,
            open,
        });

        if open {
            for &m in members {
                lines.push(LibLine::Row(m, true));
            }
        }
    }

    const PAGE_SIZE: usize = 50;
    let total_pages = (lines.len() + PAGE_SIZE - 1) / PAGE_SIZE;
    let page = if total_pages == 0 {
        0
    } else {
        s.tones_lib_page.min(total_pages - 1)
    };
    let start_i = page * PAGE_SIZE;

    let mut list_col = col().w_full().gap(4.0);

    for line in lines.iter().skip(start_i).take(PAGE_SIZE) {
        let (ri, indented) = match line {
            LibLine::Pack {
                key,
                title,
                count,
                creator,
                rtype,
                open,
            } => {
                let k = key.clone();
                let was_open = *open;
                let sub = if creator.is_empty() {
                    tr_args("library.itemCount", &[("count", &count)])
                } else {
                    tr_args("tones.itemsBy", &[("count", &count), ("creator", &creator)])
                };
                list_col = list_col.child(
                    row()
                        .key(format!("tlib/pack/{key}"))
                        .role("button")
                        .focusable(true)
                        .w_full()
                        .h(48.0)
                        .px(10.0)
                        .gap(12.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.card())
                        .hover_fill(theme.elevated())
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.tones_lib_pack_open.insert(k.clone(), !was_open);
                        })
                        .child(
                            el().size(36.0, 36.0)
                                .ml(24.0)
                                .center()
                                .radius(4.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(
                                    text(rtype.as_str())
                                        .font(theme.ui_font(9.5, 800.0))
                                        .color(theme.accent()),
                                ),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    text(title.as_str())
                                        .font(theme.ui_font(12.5, 500.0))
                                        .color(theme.text())
                                        .truncate(),
                                )
                                .child(
                                    text(sub)
                                        .font(theme.ui_font(11.0, 400.0))
                                        .color(theme.text_muted())
                                        .truncate(),
                                ),
                        )
                        .child(icon_el(
                            &s.assets,
                            if *open { "ui-caret-up" } else { "ui-caret" },
                            12.0,
                            theme.text_secondary(),
                        ))
                        .help(if *open {
                            tr("tones.closePack")
                        } else {
                            tr("common.openPack")
                        }),
                );
                continue;
            }
            LibLine::Row(i, ind) => (*i, *ind),
        };

        let r = &combined[ri];
        let is_fav = !r.library_id.is_empty() && s.client.ext.resource_favorites.contains(&r.library_id);
        let is_checked = s.tones_lib_selected.contains(&r.key);
        let is_expanded = s.tones_lib_expanded_id.as_deref() == Some(r.key.as_str());
        let is_editing = s.tones_lib_editing_id.as_deref() == Some(r.key.as_str());
        let rkey_chk = r.key.clone();
        let rkey_exp = r.key.clone();
        let rkey_edit = r.key.clone();
        let rid_fav = r.library_id.clone();
        let rid_use = r.library_id.clone();
        let rpath_use = r.file_path.clone();
        let rtype_use = r.resource_type.clone();
        let rid_del = r.library_id.clone();
        let rtype_del = r.resource_type.clone();
        let rname_del = r.name.clone();
        let rpath_add = r.file_path.clone();
        let rtype_add = r.resource_type.clone();
        let rname_add = r.name.clone();
        let fpath_rev = r.file_path.clone();
        let rid_usage = r.library_id.clone();
        let rtype_usage = r.resource_type.clone();
        let is_indexed_only = r.is_indexed_only;

        let mut meta_parts: Vec<String> = vec![r.resource_type.to_uppercase()];

        if !r.category.is_empty() {
            meta_parts.push(r.category.clone());
        }

        if !r.creator.is_empty() {
            meta_parts.push(r.creator.clone());
        }

        if !r.gear.is_empty() {
            meta_parts.push(r.gear.clone());
        }

        if let Some(cal) = r.input_level_dbu {
            meta_parts.push(tr_args("tones.calDbu", &[("cal", &format!("{:+.1}", cal))]));
        }

        if let Some(esr) = r.esr {
            meta_parts.push(tr_args("tones.esr", &[("esr", &format!("{:.4}", esr))]));
        }

        if r.size_bytes > 0 {
            let kb = (r.size_bytes as f64) / 1024.0;

            if kb >= 1024.0 {
                meta_parts.push(tr_args("common.mb", &[("bytes", &format!("{:.1}", kb / 1024.0))]));
            } else {
                meta_parts.push(tr_args("common.kb", &[("bytes", &format!("{:.0}", kb.max(1.0)))]));
            }
        }

        let meta = meta_parts.join(" · ");

        let fav_el = if !r.library_id.is_empty() {
            el().size(20.0, 20.0)
                .center()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if is_fav {
                        s.client.ext.resource_favorites.remove(&rid_fav);
                    } else {
                        s.client.ext.resource_favorites.insert(rid_fav.clone());
                    }

                    s.proto.send(
                        "setResourceFavorite",
                        json!({ "resourceId": rid_fav, "favorite": !is_fav }),
                    );
                })
                .child(
                    text(if is_fav { "★" } else { "☆" })
                        .font(theme.ui_font(12.0, 600.0))
                        .color(if is_fav { theme.warning() } else { theme.text_muted() }),
                )
        } else {
            el().size(20.0, 20.0)
                .center()
                .child(icon_el(&s.assets, "ui-folder", 11.5, theme.text_muted()))
        };

        let mut row_el = row()
            .w_full()
            .px(10.0)
            .py(7.0)
            .gap(7.0)
            .center_y()
            .child(skinned_button(
                &format!("tlib/chk/{}", r.key),
                theme,
                &s.assets,
                if is_checked {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                None,
                Some(if is_checked { "✓" } else { "" }),
                Some(18.0),
                18.0,
                9.5,
                false,
                move |s| {
                    if s.tones_lib_selected.contains(&rkey_chk) {
                        s.tones_lib_selected.remove(&rkey_chk);
                    } else {
                        s.tones_lib_selected.insert(rkey_chk.clone());
                    }
                },
            ))
            .child(fav_el)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        if s.tones_lib_expanded_id.as_deref() == Some(rkey_exp.as_str()) {
                            s.tones_lib_expanded_id = None;
                        } else {
                            s.tones_lib_expanded_id = Some(rkey_exp.clone());

                            if !rid_usage.is_empty() {
                                s.proto.query_resource_usage(&rtype_usage, &rid_usage);
                            }
                        }
                    })
                    // Drag the name onto the floating chain strip to load it on an effect.
                    .drag_payload(crate::app_state::LibraryResourceDrag {
                        resource_type: r.resource_type.clone(),
                        library_id: r.library_id.clone(),
                        file_path: r.file_path.clone(),
                        name: r.name.clone(),
                        category: r.category.clone(),
                        indexed_only: r.is_indexed_only,
                    })
                    .drag_preview_label(r.name.clone())
                    .on_payload_drag_start({
                        let d = crate::app_state::LibraryResourceDrag {
                            resource_type: r.resource_type.clone(),
                            library_id: r.library_id.clone(),
                            file_path: r.file_path.clone(),
                            name: r.name.clone(),
                            category: r.category.clone(),
                            indexed_only: r.is_indexed_only,
                        };
                        move |s: &mut AppState, _p, _tx| s.dragging_library = Some(d.clone())
                    })
                    .on_payload_drag_end(|s: &mut AppState, _o, _tx| {
                        s.dragging_library = None;
                        s.library_drop_hover = None;
                    })
                    .child(
                        text(r.name.as_str())
                            .font(theme.ui_font(11.5, 600.0))
                            .color(theme.text())
                            .truncate(),
                    )
                    .child(
                        text(meta)
                            .font(theme.ui_font(9.5, 400.0))
                            .color(theme.text_muted())
                            .truncate(),
                    ),
            );

        // Problem status chips (not found / offline)
        if r.index_status.eq_ignore_ascii_case("missing") || r.index_status.eq_ignore_ascii_case("not_found") {
            row_el = row_el.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.error(), 0.18))
                    .child(
                        text(format!("⚠ {}", tr("common.missing")))
                            .font(theme.ui_font(8.0, 700.0))
                            .color(theme.error()),
                    ),
            );
        } else if r.index_status.eq_ignore_ascii_case("offline") {
            row_el = row_el.child(
                el().px(5.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.warning(), 0.18))
                    .child(
                        text(tr_args("tones.offline", &[("wfLbl", &"⚠")]))
                            .font(theme.ui_font(8.0, 700.0))
                            .color(theme.warning()),
                    ),
            );
        }

        if is_indexed_only {
            row_el = row_el.child(skinned_button(
                &format!("tlib/addlib/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-plus"),
                Some(tr("library.addToLibrary")),
                None,
                22.0,
                9.5,
                rpath_add.is_empty(),
                move |s| {
                    s.proto
                        .save_local_library_resource(&rpath_add, &rtype_add, &rname_add, false);
                    s.client
                        .set_toast(tr_args("tones.addedToLibrary", &[("rnameAdd", &rname_add)]));
                },
            ));
        }

        if !r.architecture_version.is_empty() {
            row_el = row_el.child(
                el().px(5.0).py(2.0).radius(4.0).fill(theme.accent_tint()).child(
                    text(r.architecture_version.as_str())
                        .font(theme.ui_font(8.5, 700.0))
                        .color(theme.accent()),
                ),
            );
        }

        // Load on the node that fits it (the same target the ▶ listen uses).
        let compat_nid: Option<String> = library_load_target(s, &r.resource_type, &r.category);

        let is_listening = s.audition.as_ref().is_some_and(|a| a.current_key == r.key);
        let row_listen = r.clone();
        let listen_target = library_load_target(s, &r.resource_type, &r.category).is_some();
        row_el = row_el.child(skinned_button(
            &format!("tlib/listen/{}", r.key),
            theme,
            &s.assets,
            if is_listening {
                ButtonLook::Active
            } else {
                ButtonLook::Tool
            },
            Some("ui-play"),
            None,
            Some(22.0),
            22.0,
            10.0,
            !listen_target,
            move |s| audition_row(s, &row_listen),
        ));

        row_el = row_el
            .child(skinned_button(
                &format!("tlib/use/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some(tr("tones.loadOnNode")),
                None,
                22.0,
                10.0,
                compat_nid.is_none(),
                move |s| {
                    if let Some(nid) = &compat_nid {
                        if is_indexed_only {
                            s.proto
                                .set_node_resource_with_path(&mut s.client, nid, &rtype_use, "", &rpath_use, 0);
                        } else {
                            s.proto.set_node_resource(&mut s.client, nid, &rtype_use, &rid_use, 0);
                        }

                        s.selected_node_id = nid.clone();
                        s.page = Page::Chain;
                    }
                },
            ))
            .child(skinned_button(
                &format!("tlib/rev/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-folder"),
                None,
                Some(22.0),
                22.0,
                10.5,
                fpath_rev.is_empty(),
                move |s| {
                    s.proto.send("revealFileInFolder", json!({ "path": fpath_rev }));
                },
            ));

        if !is_indexed_only && !rid_del.is_empty() {
            row_el = row_el.child(skinned_button(
                &format!("tlib/del/{}", r.key),
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-trash"),
                None,
                Some(22.0),
                22.0,
                10.5,
                false,
                move |s| {
                    s.ask_confirm(
                        tr("tones.deleteLibraryResource"),
                        tr_args("tones.removeFromYourResourceLibrary", &[("rnameDel", &rname_del)]),
                        tr("common.delete"),
                        ConfirmAction::DeleteLibraryResource(rtype_del.clone(), rid_del.clone()),
                    );
                },
            ));
        }

        let mut row_card = col()
            .key(format!("tlib/row/{}", r.key))
            .w_full()
            .radius(6.0)
            .fill(if is_checked { theme.accent_tint() } else { theme.card() })
            .border(
                if is_listening { 1.5 } else { 1.0 },
                if is_checked || is_expanded || is_listening {
                    theme.accent()
                } else {
                    theme.border()
                },
            )
            .child(row_el);

        if is_expanded {
            let rname_init = r.name.clone();
            let rtags_init = r.tags.join(", ");
            let rcat_init = r.category.clone();
            let mut details = col()
                .w_full()
                .px(12.0)
                .pb(10.0)
                .gap(6.0)
                .child(el().w_full().h(1.0).fill(theme.border()));

            if !r.file_path.is_empty() {
                details = details.child(
                    text(tr_args("tones.path", &[("filePath", &r.file_path)]))
                        .font(theme.ui_font(9.5, 400.0))
                        .color(theme.text_muted())
                        .truncate(),
                );
            }

            if !s.client.ext.resource_usage_text.is_empty()
                && !r.library_id.is_empty()
                && s.client.ext.resource_usage_id == r.library_id
            {
                details = details.child(
                    text(tr_args(
                        "tones.usage",
                        &[("resourceUsageText", &s.client.ext.resource_usage_text)],
                    ))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_secondary()),
                );
            }

            if is_editing {
                let save_rid = r.library_id.clone();
                let save_rt = r.resource_type.clone();
                let save_ieid = r.index_entry_id.clone();
                let save_indexed = is_indexed_only;
                details = details.child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            row()
                                .grow(1.0)
                                .h(26.0)
                                .px(6.0)
                                .center_y()
                                .radius(5.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(
                                    text_input(&s.tones_lib_edit_name, theme.ui_font(10.5, 500.0))
                                        .single_line()
                                        .label(tr("common.resourceName"))
                                        .color(theme.text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.tones_lib_edit_name),
                                ),
                        )
                        .child(
                            row()
                                .grow(1.0)
                                .h(26.0)
                                .px(6.0)
                                .center_y()
                                .radius(5.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(
                                    text_input(&s.tones_lib_edit_tags, theme.ui_font(10.5, 400.0))
                                        .single_line()
                                        .label(tr("common.commaSeparatedTags"))
                                        .placeholder("tags, comma, separated", theme.text_muted())
                                        .color(theme.text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.tones_lib_edit_tags),
                                ),
                        )
                        .child(
                            row()
                                .w(96.0)
                                .h(26.0)
                                .px(6.0)
                                .center_y()
                                .radius(5.0)
                                .fill(theme.input())
                                .border(1.0, theme.border())
                                .child(
                                    text_input(&s.tones_lib_edit_category, theme.ui_font(10.5, 400.0))
                                        .single_line()
                                        .label(tr("common.category"))
                                        .placeholder("category", theme.text_muted())
                                        .color(theme.text())
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .on_edit(|s: &mut AppState| &mut s.tones_lib_edit_category),
                                ),
                        )
                        .child(skinned_button(
                            "tlib/ed-save",
                            theme,
                            &s.assets,
                            ButtonLook::Primary,
                            Some("ui-check"),
                            Some(tr("common.save")),
                            None,
                            24.0,
                            9.5,
                            false,
                            move |s| {
                                let new_name = s.tones_lib_edit_name.text.trim().to_string();
                                let new_cat = s.tones_lib_edit_category.text.trim().to_string();
                                let new_tags: Vec<String> = s
                                    .tones_lib_edit_tags
                                    .text
                                    .split(',')
                                    .map(|x| x.trim().to_string())
                                    .filter(|x| !x.is_empty())
                                    .collect();

                                if save_indexed && !save_ieid.is_empty() {
                                    s.proto.update_local_index_entry(&save_ieid, &new_name, &new_tags);
                                } else if !save_rid.is_empty() {
                                    s.proto
                                        .update_library_resource(&save_rt, &save_rid, &new_name, &new_tags);

                                    if !new_cat.is_empty() {
                                        s.proto.update_library_resource_category(&save_rt, &save_rid, &new_cat);
                                    }
                                }

                                s.tones_lib_editing_id = None;
                            },
                        ))
                        .child(skinned_button(
                            "tlib/ed-cancel",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(tr("common.cancel")),
                            None,
                            24.0,
                            9.5,
                            false,
                            |s| {
                                s.tones_lib_editing_id = None;
                            },
                        )),
                );
            } else {
                let mut tags_r = row().w_full().gap(4.0).center_y().flex_wrap();

                for tg in &r.tags {
                    tags_r = tags_r.child(
                        el().px(5.0)
                            .py(1.0)
                            .radius(4.0)
                            .fill(set_alpha(theme.text(), 0.08))
                            .child(
                                text(format!("#{tg}"))
                                    .font(theme.ui_font(9.0, 500.0))
                                    .color(theme.text_muted()),
                            ),
                    );
                }

                tags_r = tags_r.child(spacer()).child(skinned_button(
                    &format!("tlib/edit/{}", r.key),
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-pencil"),
                    Some(tr("tones.editNameTags")),
                    None,
                    22.0,
                    9.5,
                    false,
                    move |s| {
                        s.tones_lib_editing_id = Some(rkey_edit.clone());
                        s.tones_lib_edit_name = crate::text_field::TextEdit::new(&rname_init);
                        s.tones_lib_edit_tags = crate::text_field::TextEdit::new(&rtags_init);
                        s.tones_lib_edit_category = crate::text_field::TextEdit::new(&rcat_init);
                    },
                ));
                details = details.child(tags_r);
            }

            row_card = row_card.child(details);
        }

        list_col = list_col.child(if indented {
            row().w_full().pl(28.0).child(row_card.grow(1.0).min_w(0.0))
        } else {
            row_card
        });
    }

    if total_pages > 1 || (include_index && idx.has_more) {
        let mut pager = row().w_full().pt(8.0).justify_center().center_y().gap(10.0);

        if total_pages > 1 {
            pager = pager
                .child(skinned_button(
                    "tlib/prev-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-prev"),
                    Some(tr("common.prev")),
                    None,
                    24.0,
                    10.0,
                    page == 0,
                    |s| {
                        s.tones_lib_page = s.tones_lib_page.saturating_sub(1);
                    },
                ))
                .child(
                    text(tr_args(
                        "common.page3",
                        &[("page", &(page + 1)), ("total", &total_pages)],
                    ))
                    .font(theme.ui_font(10.5, 600.0))
                    .color(theme.text_secondary()),
                )
                .child(skinned_button(
                    "tlib/next-p",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-next"),
                    Some(tr("common.next")),
                    None,
                    24.0,
                    10.0,
                    page + 1 >= total_pages,
                    |s| {
                        s.tones_lib_page += 1;
                    },
                ));
        }

        if include_index && idx.has_more {
            let next_offset = idx.items.len();
            let remaining = idx.query_total.saturating_sub(next_offset);
            pager = pager.child(skinned_button(
                "tlib/load-more",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(&tr_args("tones.loadMore200OfLeft", &[("remaining", &remaining)])),
                None,
                24.0,
                10.0,
                idx.loading,
                move |s| {
                    let (scope, folder_path, library_filter) =
                        if let Some(fp) = s.tones_lib_source.strip_prefix("folder:") {
                            ("subfolders", fp.to_string(), "")
                        } else if s.tones_lib_source == "all_folders" {
                            ("all", String::new(), "")
                        } else {
                            ("all", String::new(), "notIn")
                        };
                    let q = s.tones_lib_search.text.trim().to_string();
                    let kind = s.tones_lib_kind.clone();
                    let sort = s.tones_lib_sort.clone();
                    let tags = library_query_tags(s);
                    s.proto.query_local_index(
                        &mut s.client,
                        scope,
                        &folder_path,
                        &q,
                        &kind,
                        library_filter,
                        false,
                        &sort,
                        &tags,
                        next_offset,
                        200,
                    );
                },
            ));
        }

        list_col = list_col.child(pager);
    }

    if combined.is_empty() {
        let empty_msg = if idx.loading {
            tr("tones.searchingIndexedFiles")
        } else {
            tr("tones.noModelsOrIrsMatch")
        };
        list_col = list_col.child(
            el().w_full().py(32.0).center().child(
                text(empty_msg)
                    .font(theme.ui_font(12.0, 500.0))
                    .color(theme.text_muted()),
            ),
        );
    }

    let mut lib_center = col()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(8.0)
        .child(toolbar);

    if extra.is_active() {
        let chip = skinned_button(
            "tlib/extra-clr",
            theme,
            &s.assets,
            ButtonLook::Active,
            Some("ui-close"),
            Some(&extra.describe()),
            None,
            24.0,
            10.5,
            false,
            |s| {
                s.tones_lib_extra_filter = LibraryFilter::default();
                s.tones_lib_page = 0;
            },
        );
        lib_center = lib_center.child(row().w_full().child(chip.help(tr("common.clearFilter"))));
    }

    // Tag chips and a watch folder's breadcrumbs show whenever there are any; only the Manage
    // Tags card inside waits for the facets.
    if !s.client.ext.resource_tag_facets.is_empty() || !lib_tags.is_empty() || s.tones_lib_source.starts_with("folder:")
    {
        lib_center = lib_center.child(lib_tag_bar);
    }

    if sel_cnt > 0 {
        lib_center = lib_center.child(bulk_bar);
    }

    lib_center = lib_center.child(build_audition_bar(s, theme, &combined));

    if !s.client.ext.resource_cleanup_summary.is_empty() {
        lib_center = lib_center.child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.surface())
                .border(1.0, theme.border())
                .child(
                    text(s.client.ext.resource_cleanup_summary.as_str())
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_secondary())
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    "tlib/clr-sum",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(18.0),
                    18.0,
                    9.0,
                    false,
                    |s| {
                        s.client.ext.resource_cleanup_summary.clear();
                    },
                )),
        );
    }

    lib_center = lib_center.child(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(list_col),
    );

    if above && !s.tones_lib_places_open {
        row().w_full().grow(1.0).min_h(0.0).child(lib_center)
    } else {
        with_menu(theme, above, rail, lib_center)
    }
}

pub fn open_publish_modal(s: &mut AppState) {
    let signed_in = s.client.ext.community_user.is_some()
        || !s
            .client
            .ext
            .setting_str(app_config::TONE_SHARING_SESSION_ID, "")
            .is_empty();

    if !signed_in {
        s.ts_auth_modal_open = true;
        s.client.ext.community_auth_step = "email".to_string();
        s.client.ext.community_auth_error.clear();
        return;
    }

    if let Some(p) = &s.client.active_preset {
        s.ts_publish_title = crate::text_field::TextEdit::new(&p.name);
        s.ts_publish_desc = crate::text_field::TextEdit::new(&p.description);
        s.ts_publish_tags = crate::text_field::TextEdit::new(&p.tags.join(", "));
        s.ts_publish_selected_tags = p.tags.clone();
    } else {
        s.ts_publish_title = crate::text_field::TextEdit::new(&s.client.preset_title());
        s.ts_publish_desc = crate::text_field::TextEdit::new("");
        s.ts_publish_tags = crate::text_field::TextEdit::new("");
        s.ts_publish_selected_tags.clear();
    }

    s.client.ext.community_publish = crate::model_ext::ToneSharingPublishState::default();
    s.ts_publish_pack_id.clear();
    s.proto.tone_sharing_action(json!({ "action": "getConsent" }));
    s.proto.ts_fetch_my_packs(&s.client);
    s.ts_publish_modal_open = true;
}

/// Tone Sharing Email/Code Sign-In Modal.
pub fn build_ts_auth_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_auth_modal_open {
        return el();
    }

    let step = s.client.ext.community_auth_step.as_str();
    let busy = s.client.ext.community_auth_busy;
    let err = s.client.ext.community_auth_error.as_str();

    let body = if step == "code" {
        col()
            .w_full()
            .gap(10.0)
            .child(
                text(tr_args(
                    "tones.enterThe6DigitVerification",
                    &[("tsAuthEmail", &s.ts_auth_email.text.trim())],
                ))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary()),
            )
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.ts_auth_code, theme.ui_font(13.0, 600.0))
                            .single_line()
                            .label(tr("tones.verificationCode"))
                            .placeholder("123456", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.ts_auth_code)
                            .on_submit(|s: &mut AppState, _tx| {
                                if s.client.ext.community_auth_busy || s.ts_auth_code.text.trim().is_empty() {
                                    return;
                                }

                                let email = s.ts_auth_email.text.clone();
                                let code = s.ts_auth_code.text.clone();
                                s.proto.ts_auth_verify(&mut s.client, &email, &code);
                            }),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(skinned_button(
                        "tsa/back",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.back")),
                        None,
                        28.0,
                        11.0,
                        busy,
                        |s| {
                            s.client.ext.community_auth_step = "email".to_string();
                        },
                    ))
                    .child(skinned_button(
                        "tsa/resend",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("common.reSendCode")),
                        None,
                        28.0,
                        11.0,
                        busy,
                        |s| {
                            let email = s.ts_auth_email.text.clone();
                            s.proto.ts_auth_start(&mut s.client, &email);
                        },
                    ))
                    .child(skinned_button(
                        "tsa/verify",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(if busy {
                            tr("tones.verifying")
                        } else {
                            tr("tones.verifySignIn")
                        }),
                        None,
                        28.0,
                        11.0,
                        busy || s.ts_auth_code.text.trim().is_empty(),
                        |s| {
                            let email = s.ts_auth_email.text.clone();
                            let code = s.ts_auth_code.text.clone();
                            s.proto.ts_auth_verify(&mut s.client, &email, &code);
                        },
                    )),
            )
    } else if step == "done" {
        col()
            .w_full()
            .gap(10.0)
            .child(
                text(tr_args(
                    "common.signedInAs",
                    &[("email", &s.client.ext.community_account_name)],
                ))
                .font(theme.ui_font(12.5, 600.0))
                .color(theme.success()),
            )
            .child(row().w_full().justify_end().child(skinned_button(
                "tsa/done",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("common.done")),
                None,
                28.0,
                11.0,
                false,
                |s| {
                    s.ts_auth_modal_open = false;
                },
            )))
    } else {
        col()
            .w_full()
            .gap(10.0)
            .child(
                text(tr("tones.signInWithYourEmail"))
                    .font(theme.ui_font(11.5, 400.0))
                    .color(theme.modal_text_secondary())
                    .w_full()
                    .wrap(),
            )
            .child(
                row()
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.input())
                    .border(1.0, theme.modal_border())
                    .child(
                        text_input(&s.ts_auth_email, theme.ui_font(12.0, 400.0))
                            .single_line()
                            .label(tr("tones.emailAddress"))
                            .placeholder("you@example.com", theme.modal_text_muted())
                            .color(theme.modal_text())
                            .grow(1.0)
                            .min_w(0.0)
                            .autofocus()
                            .on_edit(|s: &mut AppState| &mut s.ts_auth_email)
                            .on_submit(|s: &mut AppState, _tx| {
                                let email = s.ts_auth_email.text.trim().to_string();

                                if s.client.ext.community_auth_busy || !email.contains('@') {
                                    return;
                                }

                                s.proto.ts_auth_start(&mut s.client, &email);
                            }),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .gap(8.0)
                    .child(skinned_button(
                        "tsa/cancel",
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
                            s.ts_auth_modal_open = false;
                        },
                    ))
                    .child(skinned_button(
                        "tsa/send",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(if busy {
                            tr("tones.sending")
                        } else {
                            tr("tones.sendSignInCode")
                        }),
                        None,
                        28.0,
                        11.0,
                        busy || !s.ts_auth_email.text.contains('@'),
                        |s| {
                            let email = s.ts_auth_email.text.clone();
                            s.proto.ts_auth_start(&mut s.client, &email);
                        },
                    )),
            )
    };

    let card = col()
        .key("ts-auth/card")
        .w(s.fit_w(420.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("tones.signInToToneSharing"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "tsa/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        s.ts_auth_modal_open = false;
                    },
                )),
        )
        .child(if !err.is_empty() {
            text(err).font(theme.ui_font(11.0, 600.0)).color(theme.error())
        } else {
            el()
        })
        .child(body);

    el().key("ts-auth/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_auth_modal_open = false)
        .child(card)
}

/// Publish Active Preset to Community Tone Sharing modal.
pub fn build_ts_publish_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_publish_modal_open {
        return el();
    }

    let pub_st = &s.client.ext.community_publish;
    let busy = matches!(pub_st.step.as_str(), "building" | "uploading" | "publishing");

    let status_banner = match pub_st.step.as_str() {
        "building" => text(tr("tones.buildingPresetArchiveOnEngine"))
            .font(theme.ui_font(11.5, 600.0))
            .color(theme.accent()),
        "uploading" => text(tr("tones.uploadingPresetArchiveToTone"))
            .font(theme.ui_font(11.5, 600.0))
            .color(theme.accent()),
        "publishing" => text(tr("tones.publishingItem"))
            .font(theme.ui_font(11.5, 600.0))
            .color(theme.accent()),
        "done" => text(tr_args(
            "tones.publishedSuccessfullyItemId",
            &[("publishedItemId", &pub_st.published_item_id)],
        ))
        .font(theme.ui_font(11.5, 600.0))
        .color(theme.success()),
        "error" => text(tr_args("common.error2", &[("message", &pub_st.error)]))
            .font(theme.ui_font(11.5, 600.0))
            .color(theme.error()),
        _ => el(),
    };

    let card = col()
        .key("ts-pub/card")
        .w(s.fit_w(480.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("presets.publishPresetToToneSharing"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "tsp/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        s.ts_publish_modal_open = false;
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.title"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_publish_title, theme.ui_font(12.0, 500.0))
                                .single_line()
                                .label(tr("tones.presetTitle"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.ts_publish_title),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.description"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_publish_desc, theme.ui_font(12.0, 400.0))
                                .single_line()
                                .label(tr("common.description"))
                                .placeholder(tr("tones.describeYourTonePickupGuitar"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.ts_publish_desc),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(
                    text(tr_upper("common.tags"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child({
                    let mut chips = row().w_full().gap(5.0).flex_wrap();

                    for tg in ui_shared::STANDARD_PRESET_TAGS {
                        let on = s.ts_publish_selected_tags.iter().any(|t| t.eq_ignore_ascii_case(tg));
                        let tg_c = tg.to_string();
                        chips = chips.child(skinned_button(
                            &format!("tsp/tag/{tg}"),
                            theme,
                            &s.assets,
                            if on { ButtonLook::Active } else { ButtonLook::Edged },
                            None,
                            Some(tg),
                            None,
                            24.0,
                            10.0,
                            false,
                            move |s| {
                                if s.ts_publish_selected_tags.iter().any(|t| t.eq_ignore_ascii_case(&tg_c)) {
                                    s.ts_publish_selected_tags.retain(|t| !t.eq_ignore_ascii_case(&tg_c));
                                } else {
                                    s.ts_publish_selected_tags.push(tg_c.clone());
                                }
                            },
                        ));
                    }

                    chips
                }),
        )
        .child({
            let my_packs: Vec<(String, String)> = if !s.client.ext.community_my_packs.is_empty() {
                s.client.ext.community_my_packs.clone()
            } else {
                s.client
                    .ext
                    .community_items
                    .iter()
                    .filter(|p| {
                        p.item_type == "pack"
                            && s.client
                                .ext
                                .community_user
                                .as_ref()
                                .is_some_and(|u| p.creator_name == u.display_name || p.creator_name == u.handle)
                    })
                    .map(|p| (p.id.clone(), p.title.clone()))
                    .collect()
            };

            if my_packs.is_empty() {
                el()
            } else {
                let mut opts = vec![crate::app_state::DropdownItem::new(
                    tr("tones.noPack"),
                    s.ts_publish_pack_id.is_empty(),
                )];
                let mut cur_lbl = tr("tones.noPack").to_string();
                let mut ids = vec![String::new()];

                for (pid, ptitle) in my_packs {
                    let active = s.ts_publish_pack_id == pid;

                    if active {
                        cur_lbl = ptitle.clone();
                    }

                    opts.push(crate::app_state::DropdownItem::new(ptitle, active));
                    ids.push(pid);
                }

                col()
                    .w_full()
                    .gap(4.0)
                    .child(
                        text(tr("tones.addToPackOptional"))
                            .font(theme.ui_font(9.5, 700.0))
                            .color(theme.modal_text_secondary()),
                    )
                    .child(crate::ui::widgets::dropdown(
                        "tsp/pack",
                        s,
                        theme,
                        &cur_lbl,
                        Some(260.0),
                        28.0,
                        opts,
                        move |s, idx| {
                            if let Some(pid) = ids.get(idx) {
                                s.ts_publish_pack_id = pid.clone();
                            }
                        },
                    ))
            }
        })
        .child(if s.client.ext.community_consent_accepted == Some(false) {
            row()
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(set_alpha(theme.warning(), 0.14))
                .border(1.0, theme.warning())
                .child(
                    text(tr("tones.publishingSharesYourPresetUnder"))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    "tsp/consent",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    None,
                    Some(tr("tones.acceptCc0")),
                    None,
                    26.0,
                    10.0,
                    false,
                    |s| {
                        s.proto.tone_sharing_action(json!({ "action": "acceptConsent" }));
                    },
                ))
        } else {
            el()
        })
        .child(status_banner)
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "tsp/cancel",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.ts_publish_modal_open = false;
                    },
                ))
                .child(skinned_button(
                    "tsp/go",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-share"),
                    Some(if busy {
                        tr("tones.publishing")
                    } else {
                        tr("tones.publishNow")
                    }),
                    None,
                    28.0,
                    11.0,
                    busy || pub_st.step == "done"
                        || s.ts_publish_title.text.trim().is_empty()
                        || s.client.ext.community_consent_accepted != Some(true),
                    |s| {
                        // Once per opening: a second press while it runs, or after, would publish a
                        // second copy.
                        if !matches!(s.client.ext.community_publish.step.as_str(), "" | "error") {
                            return;
                        }

                        let pid = s.client.active_preset_id.clone();
                        let title = s.ts_publish_title.text.trim().to_string();
                        let desc = s.ts_publish_desc.text.trim().to_string();
                        let tags = s.ts_publish_selected_tags.clone();
                        let pack_id = s.ts_publish_pack_id.clone();
                        s.proto
                            .ts_begin_publish(&mut s.client, &pid, &title, &desc, tags, &pack_id);
                    },
                )),
        );

    el().key("ts-pub/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_publish_modal_open = false)
        .child(card)
}

/// Community Pack Detail Modal (shows presets in pack with per-item Preview/Install & Install Full Pack).
pub fn build_ts_pack_detail_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let Some(pd) = &s.client.ext.community_pack_detail else {
        return el();
    };
    let pid = pd.id.clone();
    let title = pd.title.clone();
    let mut items_col = col().w_full().gap(6.0);

    if pd.loading {
        items_col = items_col.child(
            text(tr("tones.loadingPackContents"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text_muted()),
        );
    } else if !pd.error.is_empty() {
        items_col = items_col.child(
            text(tr_args("tones.failedToLoadPack", &[("error", &pd.error)]))
                .font(theme.ui_font(11.5, 600.0))
                .color(theme.error()),
        );
    } else if pd.items.is_empty() {
        items_col = items_col.child(
            text(tr("tones.noIndividualItemsListedClick"))
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_muted()),
        );
    } else {
        let installed_index = crate::model_ext::InstalledToneSharing::build(
            s.client.ext.app_settings.get(app_config::TONE_SHARING_INSTALLED_PACKS),
            &s.client.preset_list,
        );

        for it in &pd.items {
            let iid_p = it.item_id.clone();
            let t_p = it.title.clone();
            let iid_i = it.item_id.clone();
            let t_i = it.title.clone();
            let seed_item = crate::ui::preset_details::community_item_from_pack_entry(
                &it.item_id,
                &it.title,
                &it.description,
                &pd.creator_name,
            );
            let installed = installed_index.contains("item", &it.item_id);
            items_col = items_col.child(
                row()
                    .key(format!("tspd/it/{}", it.item_id))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                row()
                                    .center_y()
                                    .gap(6.0)
                                    .child(
                                        text(it.title.as_str())
                                            .font(theme.ui_font(12.0, 600.0))
                                            .color(theme.modal_text())
                                            .truncate(),
                                    )
                                    .child(if installed {
                                        el().px(5.0)
                                            .py(1.0)
                                            .radius(4.0)
                                            .fill(set_alpha(theme.success(), 0.16))
                                            .child(
                                                text(tr("common.installed"))
                                                    .font(theme.ui_font(9.0, 700.0))
                                                    .color(theme.success()),
                                            )
                                    } else {
                                        el()
                                    }),
                            )
                            .child(if !it.description.is_empty() {
                                text(it.description.as_str())
                                    .font(theme.ui_font(10.0, 400.0))
                                    .color(theme.modal_text_muted())
                                    .truncate()
                            } else {
                                el()
                            }),
                    )
                    .child(skinned_button(
                        &format!("tspd/det/{}", it.item_id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-eye"),
                        Some(tr("common.details")),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.open_community_item_detail(seed_item.clone());
                        },
                    ))
                    .child(skinned_button(
                        &format!("tspd/prev/{}", it.item_id),
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-play"),
                        Some(tr("common.preview")),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.start_community_preview(&iid_p, &t_p);
                        },
                    ))
                    .child(skinned_button(
                        &format!("tspd/inst/{}", it.item_id),
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-save"),
                        Some(tr("common.install")),
                        None,
                        24.0,
                        10.0,
                        false,
                        move |s| {
                            s.proto
                                .send("installCommunityItem", json!({ "itemId": iid_i, "title": t_i }));
                            s.client.set_toast(tr_args("tones.installing", &[("titleInst", &t_i)]));
                        },
                    )),
            );
        }
    }

    let card = col()
        .key("ts-pack/card")
        .w(s.fit_w(540.0))
        .h(s.fit_h((s.viewport[1] - 64.0).clamp(360.0, 640.0)))
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text(pd.title.as_str())
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(skinned_button(
                    "tspd/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        s.client.ext.community_pack_detail = None;
                    },
                )),
        )
        .child(
            text(tr_args("common.by", &[("author", &pd.creator_name)]))
                .font(theme.ui_font(10.5, 500.0))
                .color(theme.modal_text_muted()),
        )
        .child(if s.client.ext.t3k_oauth.status != "connected" {
            row()
                .w_full()
                .px(8.0)
                .py(5.0)
                .radius(6.0)
                .fill(set_alpha(theme.info_col(), 0.12))
                .border(1.0, set_alpha(theme.info_col(), 0.35))
                .child(
                    text(tr("tones.tipConnectTone3000InSettings"))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.info_col()),
                )
        } else {
            el()
        })
        .child(if !pd.description.is_empty() {
            text(pd.description.as_str())
                .font(theme.ui_font(11.5, 400.0))
                .color(theme.modal_text_secondary())
        } else {
            el()
        })
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(items_col),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child({
                    let share_url = format!("{}{pid}", app_config::LINK_TONE_SHARING_PACK);
                    skinned_button(
                        "tspd/share",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-share"),
                        Some(tr("tones.openSharePage")),
                        None,
                        28.0,
                        10.5,
                        false,
                        move |s| {
                            s.proto.open_url(&share_url);
                        },
                    )
                })
                .child(spacer())
                .child(skinned_button(
                    "tspd/close",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.close")),
                    None,
                    28.0,
                    11.0,
                    false,
                    |s| {
                        s.client.ext.community_pack_detail = None;
                    },
                ))
                .child(skinned_button(
                    "tspd/inst-all",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("tones.installFullPack")),
                    None,
                    28.0,
                    11.0,
                    false,
                    move |s| {
                        s.proto
                            .send("installCommunityPack", json!({ "packId": pid, "title": title }));
                        s.client
                            .set_toast(tr_args("tones.downloadingInstallingPack", &[("titleInst", &title)]));
                        s.client.ext.community_pack_detail = None;
                    },
                )),
        );

    el().key("ts-pack/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.client.ext.community_pack_detail = None)
        .child(card)
}

/// Create / Edit Tone Sharing Pack modal.
pub fn build_ts_pack_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_pack_modal_open {
        return el();
    }

    let editing = !s.ts_pack_edit_id.is_empty();
    let card = col()
        .key("ts-pk-ed/card")
        .w(s.fit_w(440.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(if editing {
                        tr("common.editPack")
                    } else {
                        tr("common.createPack")
                    })
                    .font(theme.title_font(14.5))
                    .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "tspk/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        s.ts_pack_modal_open = false;
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.packTitle"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_pack_title, theme.ui_font(12.0, 500.0))
                                .single_line()
                                .label(tr("common.packTitle"))
                                .placeholder("e.g. Modern Metal Collection", theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.ts_pack_title),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.description"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_pack_desc, theme.ui_font(12.0, 400.0))
                                .single_line()
                                .label(tr("tones.packDescription"))
                                .placeholder(tr("tones.whatTonesAreIncludedIn"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.ts_pack_desc),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "tspk/cancel",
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
                        s.ts_pack_modal_open = false;
                    },
                ))
                .child(skinned_button(
                    "tspk/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("tones.savePack")),
                    None,
                    28.0,
                    11.0,
                    s.ts_pack_title.text.trim().is_empty() || s.client.ext.community_pack_save_busy,
                    |s| {
                        if s.client.ext.community_pack_save_busy {
                            return;
                        }

                        let id = s.ts_pack_edit_id.clone();
                        let title = s.ts_pack_title.text.trim().to_string();
                        let desc = s.ts_pack_desc.text.trim().to_string();
                        s.client.ext.community_pack_save_busy = true;
                        s.client.ext.community_pack_saved_close = false;
                        s.proto.ts_save_pack(&id, &title, &desc);
                        s.client.set_toast(tr_args("tones.savingPack", &[("title", &title)]));
                    },
                )),
        );
    el().key("ts-pk-ed/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_pack_modal_open = false)
        .child(card)
}

/// Tone Sharing Creator Profile Edit modal.
pub fn build_ts_profile_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.ts_profile_modal_open {
        return el();
    }

    let card = col()
        .key("ts-prof/card")
        .w(s.fit_w(420.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("tones.creatorProfile"))
                        .font(theme.title_font(14.5))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "tsprof/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    12.0,
                    false,
                    |s| {
                        s.ts_profile_modal_open = false;
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.creatorName"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_profile_name, theme.ui_font(12.0, 500.0))
                                .single_line()
                                .label(tr("common.creatorName"))
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.ts_profile_name),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text(tr_upper("common.bio"))
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(
                    row()
                        .w_full()
                        .h(30.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.ts_profile_bio, theme.ui_font(12.0, 400.0))
                                .single_line()
                                .label(tr("tones.creatorBio"))
                                .placeholder(tr("tones.guitarsAmpsGenresYouPlay"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.ts_profile_bio),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "tsprof/cancel",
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
                        s.ts_profile_modal_open = false;
                    },
                ))
                .child(skinned_button(
                    "tsprof/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(tr("common.saveProfile")),
                    None,
                    28.0,
                    11.0,
                    s.ts_profile_name.text.trim().is_empty() || s.client.ext.community_profile_save_busy,
                    |s| {
                        if s.client.ext.community_profile_save_busy {
                            return;
                        }

                        let name = s.ts_profile_name.text.trim().to_string();
                        let bio = s.ts_profile_bio.text.trim().to_string();
                        s.client.ext.community_profile_save_busy = true;
                        s.client.ext.community_profile_saved_close = false;
                        s.proto.ts_update_profile(&name, &bio);
                    },
                )),
        );
    el().key("ts-prof/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(crate::theme::argb(0x66000000))
        .on_press(|s: &mut AppState| s.ts_profile_modal_open = false)
        .child(card)
}

/// The Models & IRs tag filter as `queryLocalIndex` takes it.
pub fn library_query_tags(s: &AppState) -> Vec<String> {
    let t = s.tones_lib_tag_filter.trim();

    if t.is_empty() { Vec::new() } else { vec![t.to_string()] }
}

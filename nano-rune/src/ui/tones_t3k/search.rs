use super::*;

pub(super) fn build_search_view(s: &AppState, theme: &Theme, favorites_mode: bool) -> El {
    let has_creator = s.t3k_creator_filter.is_some();
    let show_sidebar = !favorites_mode && !has_creator;
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();

    // WebView category order (tone3000Browser.ts)
    let cats = [
        ("all", tr("common.allGear")),
        ("pedal", tr("common.pedalsFx")),
        ("outboard", tr("common.preamps")),
        ("amp", tr("common.amps")),
        ("full-rig", tr("common.fullRigs")),
        ("cab-ir", tr("common.cabIrs")),
        ("room-ir", tr("tone3000.roomReverbIrs")),
    ];
    let above = !s.is_wide();
    let mut tabs = Vec::new();

    for (cid, cname) in cats {
        let active = s.tones_t3k_category == cid;
        let tab = row()
            .key(format!("t3k/cat/{cid}"))
            .h(28.0)
            .px(10.0)
            .center_y()
            .radius(6.0)
            .fill(if active {
                theme.accent_tint()
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(set_alpha(theme.text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.tones_t3k_category = cid.to_string();
                s.client.ext.t3k_page = 1;
                let q = s.tones_t3k_search.text.clone();
                let sort = s.tones_t3k_sort.clone();
                s.proto
                    .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, cid, "");
            })
            .child(
                text(cname)
                    .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.text() }),
            );
        tabs.push(if above { tab } else { tab.w_full() });
    }

    let menu = if above {
        col().w_full().px(10.0).py(6.0).fill(theme.surface()).child(tab_strip(
            "t3k/cats",
            format!("t3k/cat/{}", s.tones_t3k_category),
            tabs,
        ))
    } else {
        col()
            .w(168.0)
            .h_full()
            .padding(10.0)
            .gap(3.0)
            .fill(theme.surface())
            .child(
                text(tr("tone3000.gearCategory"))
                    .font(theme.ui_font(9.0, 700.0).tracking(0.8))
                    .color(theme.text_muted())
                    .px(8.0)
                    .py(4.0),
            )
            .children(tabs)
    };

    let creator_chip = if let Some((_, label)) = &s.t3k_creator_filter {
        if !favorites_mode {
            row().gap(6.0).center_y().child(
                row()
                    .px(10.0)
                    .py(4.0)
                    .gap(6.0)
                    .center_y()
                    .radius(14.0)
                    .fill(theme.accent_tint())
                    .border(1.0, set_alpha(theme.accent(), 0.5))
                    .child(
                        text(tr_args("common.tonesBy", &[("label", &label)]))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.accent()),
                    )
                    .child(
                        el().key("t3k/clear-creator")
                            .size(18.0, 18.0)
                            .radius(9.0)
                            .center()
                            .hover_fill(set_alpha(theme.accent(), 0.2))
                            .cursor(Cursor::Pointer)
                            .on_press(|s: &mut AppState| {
                                s.t3k_creator_filter = None;
                                s.client.ext.t3k_page = 1;
                                let q = s.tones_t3k_search.text.clone();
                                let sort = s.tones_t3k_sort.clone();
                                let cat = s.tones_t3k_category.clone();
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, &cat, "");
                            })
                            .child(icon_el(&s.assets, "ui-close", 10.0, theme.accent())),
                    ),
            )
        } else {
            el()
        }
    } else {
        el()
    };

    let mut content = col().w_full().gap(10.0);
    let fav_auth_ok = signed_in && !s.client.ext.t3k_auth_expired;

    if favorites_mode && !fav_auth_ok {
        let auth_msg = if s.client.ext.t3k_auth_expired {
            tr("tone3000.tone3000SessionExpiredSignIn")
        } else {
            tr("common.signInWithTone3000To")
        };
        content = content.child(
            col()
                .w_full()
                .py(44.0)
                .items_center()
                .gap(12.0)
                .child(icon_el(&s.assets, "ui-heart", 26.0, theme.text_muted()))
                .child(
                    text(auth_msg)
                        .font(theme.ui_font(13.0, 500.0))
                        .color(theme.text_secondary()),
                )
                .child(skinned_button(
                    "t3k/fav-signin",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-external"),
                    Some(tr("common.signInWithTone3000")),
                    None,
                    32.0,
                    11.5,
                    false,
                    |s| {
                        s.proto.start_tone3000_oauth();
                        s.client.set_toast(tr("tone3000.completeSignInInYour"));
                    },
                )),
        );
    } else if s.client.ext.t3k_loading {
        content = content.child(
            el().w_full().py(40.0).center().child(
                text(tr("tone3000.loadingTone3000Captures"))
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_muted()),
            ),
        );
    } else if !s.client.ext.t3k_error.is_empty() {
        let err_lower = s.client.ext.t3k_error.to_ascii_lowercase();
        let is_auth_err = favorites_mode
            || err_lower.contains("401")
            || err_lower.contains("403")
            || err_lower.contains("unauthor")
            || err_lower.contains("sign in");
        let retry_btn = skinned_button(
            "t3k/err-retry",
            theme,
            &s.assets,
            ButtonLook::Primary,
            Some("ui-refresh"),
            Some(tr("common.retry")),
            None,
            30.0,
            11.0,
            false,
            move |s| {
                let q = s.tones_t3k_search.text.clone();
                let sort = s.tones_t3k_sort.clone();
                let cat = s.tones_t3k_category.clone();
                let creator = s
                    .t3k_creator_filter
                    .as_ref()
                    .map(|(u, _)| u.clone())
                    .unwrap_or_default();
                let mode = if favorites_mode { "favorites" } else { "search" };
                s.proto
                    .fetch_tone3000_with_creator(&mut s.client, mode, &q, &sort, &cat, &creator);
            },
        );
        let mut actions = row().gap(8.0).pt(4.0).center_y().child(retry_btn);

        if is_auth_err && !signed_in {
            actions = actions.child(skinned_button(
                "t3k/err-signin",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-external"),
                Some(tr("common.signInWithTone3000")),
                None,
                30.0,
                11.0,
                false,
                |s| {
                    s.proto.start_tone3000_oauth();
                    s.client.set_toast(tr("tone3000.completeSignInInYour"));
                },
            ));
        }

        content = content.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(8.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.warning())
                .child(
                    text(tr_args(
                        "tone3000.tone3000Notice",
                        &[("error", &s.client.ext.t3k_error)],
                    ))
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.warning())
                    .w_full()
                    .wrap(),
                )
                .child(
                    text(if is_auth_err {
                        tr("tone3000.signInWithTone3000In")
                    } else {
                        tr("tones.checkYourInternetConnectionOr")
                    })
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_muted())
                    .w_full()
                    .wrap(),
                )
                .child(actions),
        );
    } else if s.client.ext.t3k_tones.is_empty() {
        content = content.child(
            col()
                .w_full()
                .py(40.0)
                .items_center()
                .gap(10.0)
                .child(
                    text(if favorites_mode {
                        tr("tone3000.noFavouritedTonesFoundOn")
                    } else {
                        tr("tone3000.noCapturesMatchedThisSearch")
                    })
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_secondary()),
                )
                .child(if !favorites_mode {
                    skinned_button(
                        "t3k/load",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        None,
                        Some(tr("tone3000.loadPopularCaptures")),
                        None,
                        30.0,
                        11.5,
                        false,
                        |s| {
                            s.tones_t3k_search = crate::text_field::TextEdit::new("");
                            s.tones_t3k_category = "all".to_string();
                            s.tones_t3k_sort = "downloads-all-time".to_string();
                            s.t3k_creator_filter = None;
                            s.client.ext.t3k_page = 1;
                            s.proto.fetch_tone3000_with_creator(
                                &mut s.client,
                                "search",
                                "",
                                "downloads-all-time",
                                "all",
                                "",
                            );
                        },
                    )
                } else {
                    el()
                }),
        );
    } else {
        let avail_w = s.viewport[0] - if show_sidebar && !above { 200.0 } else { 40.0 };
        let cols = (avail_w / 245.0).floor().clamp(1.0, 5.0) as usize;

        let mut tones_sorted: Vec<&Tone3000Tone> = s.client.ext.t3k_tones.iter().collect();

        if !favorites_mode && s.tones_t3k_sort == "name-az" {
            tones_sorted.sort_by(|a, b| compare_names(&a.title, &b.title));
        }

        let owned_index = T3kOwnedIndex::from_state(s);
        let mut cards: Vec<El> = Vec::with_capacity(tones_sorted.len());

        for tone in tones_sorted {
            cards.push(build_result_card(s, theme, tone, &owned_index, false, "s", false));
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

            content = content.child(r);
        }

        if s.client.ext.t3k_total_pages > 1 {
            let cur_p = s.client.ext.t3k_page.max(1);
            let tot_p = s.client.ext.t3k_total_pages.max(1);
            content = content.child(
                row()
                    .w_full()
                    .pt(6.0)
                    .justify_center()
                    .center_y()
                    .gap(10.0)
                    .child(skinned_button(
                        "t3k/prev-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-prev"),
                        Some(tr("common.prev")),
                        None,
                        26.0,
                        10.5,
                        cur_p <= 1,
                        move |s| {
                            s.client.ext.t3k_page = (s.client.ext.t3k_page - 1).max(1);

                            if favorites_mode {
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "favorites", "", "", "", "");
                            } else {
                                let q = s.tones_t3k_search.text.clone();
                                let sort = s.tones_t3k_sort.clone();
                                let cat = s.tones_t3k_category.clone();
                                let cr = s
                                    .t3k_creator_filter
                                    .as_ref()
                                    .map(|(u, _)| u.clone())
                                    .unwrap_or_default();
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, &cat, &cr);
                            }
                        },
                    ))
                    .child(
                        text(tr_args("common.page3", &[("page", &cur_p), ("total", &tot_p)]))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text_secondary()),
                    )
                    .child(skinned_button(
                        "t3k/next-p",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-next"),
                        Some(tr("common.next")),
                        None,
                        26.0,
                        10.5,
                        cur_p >= tot_p,
                        move |s| {
                            s.client.ext.t3k_page += 1;

                            if favorites_mode {
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "favorites", "", "", "", "");
                            } else {
                                let q = s.tones_t3k_search.text.clone();
                                let sort = s.tones_t3k_sort.clone();
                                let cat = s.tones_t3k_category.clone();
                                let cr = s
                                    .t3k_creator_filter
                                    .as_ref()
                                    .map(|(u, _)| u.clone())
                                    .unwrap_or_default();
                                s.proto
                                    .fetch_tone3000_with_creator(&mut s.client, "search", &q, &sort, &cat, &cr);
                            }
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
        .child(creator_chip)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content),
        );

    if show_sidebar {
        with_menu(theme, above, menu, page)
    } else {
        row().w_full().grow(1.0).min_h(0.0).child(page)
    }
}

pub(super) fn build_result_card(
    s: &AppState,
    theme: &Theme,
    tone: &Tone3000Tone,
    owned_index: &T3kOwnedIndex,
    push_detail: bool,
    key_prefix: &str,
    compact_tile: bool,
) -> El {
    let tone_clone = tone.clone();
    let tone_det = tone.clone();
    let tone_imp = tone.clone();
    let is_ir = is_ir_tone(tone);
    let lib_status = owned_index.import_status(tone);
    let owned = lib_status != "none";
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();
    let favorited = s.client.ext.t3k_favorites_ids.contains(&tone.id);
    let fav_tid = tone.id.clone();
    let thumb_h = if compact_tile { 96.0 } else { 112.0 };

    let art = if let Some(px) = s.assets.remote_image(&tone.thumbnail_url, 320.0) {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(thumb_h)
            .pixels_fit(&px, SurfaceFit::Fill)
    } else {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(thumb_h)
            .center()
            .fill(set_alpha(theme.text(), 0.05))
            .child(
                text(tone_initials(&tone.title))
                    .font(theme.title_font(24.0))
                    .color(set_alpha(theme.text(), 0.22)),
            )
    };

    let badges = row()
        .w_full()
        .padding(7.0)
        .gap(4.0)
        .items_start()
        .child(if owned {
            el().px(6.0).py(2.0).radius(4.0).fill(argb(0xCC164A28)).child(
                text(if lib_status == "imported" {
                    format!("✓ {}", tr("common.inLibrary"))
                } else {
                    tr("common.partlyImported").to_string()
                })
                .font(theme.ui_font(8.5, 700.0))
                .color(argb(0xFFFFFFFF)),
            )
        } else {
            el()
        })
        .child(spacer())
        .child(if is_ir {
            el().px(6.0).py(2.0).radius(4.0).fill(argb(0xCC0D2A42)).child(
                text(tr("common.ir"))
                    .font(theme.ui_font(8.5, 700.0))
                    .color(theme.info_col()),
            )
        } else if !tone.architecture.is_empty() {
            el().px(6.0)
                .py(2.0)
                .radius(4.0)
                .fill(argb(0xCC141519))
                .border(1.0, set_alpha(theme.accent(), 0.6))
                .child(
                    text(tone.architecture.as_str())
                        .font(theme.ui_font(8.5, 700.0))
                        .color(theme.accent()),
                )
        } else {
            el()
        });

    let cover = el()
        .w_full()
        .h(thumb_h)
        .clip_rounded(0.0)
        .child(art)
        .child(
            el().absolute(0.0, 0.0)
                .w_full()
                .h(thumb_h)
                .gradient(argb(0x22000000), argb(0x880B0C10)),
        )
        .child(col().w_full().child(badges));

    let card_root = if compact_tile {
        col().w(212.0)
    } else {
        col().grow(1.0).min_w(0.0)
    };

    let mut card = card_root
        .key(format!("t3k/card/{key_prefix}/{}", tone.id))
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut AppState| open_tone_detail(s, tone_clone.clone(), push_detail))
        .child(cover)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .padding(10.0)
                .gap(4.0)
                .child(
                    text(tone.title.as_str())
                        .font(theme.title_font(12.5))
                        .color(theme.text())
                        .truncate(),
                )
                .child(
                    text(tr_args(
                        "common.by3",
                        &[
                            ("shared", &creator_label(tone)),
                            ("value", &describe_t3k_gear(&tone.gear)),
                        ],
                    ))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.text_muted())
                    .truncate(),
                )
                .child(
                    row()
                        .w_full()
                        .pt(2.0)
                        .center_y()
                        .gap(8.0)
                        .child(
                            text(describe_t3k_contents(tone))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            text(format!("↓ {}", format_compact_count(tone.downloads)))
                                .font(theme.ui_font(10.0, 600.0))
                                .color(theme.text_secondary()),
                        )
                        .child(if tone.favorites > 0 {
                            text(format!("♥ {}", format_compact_count(tone.favorites)))
                                .font(theme.ui_font(10.0, 500.0))
                                .color(theme.text_muted())
                        } else {
                            el()
                        }),
                ),
        );

    if !compact_tile {
        let mut foot_row = row()
            .w_full()
            .px(8.0)
            .py(6.0)
            .gap(6.0)
            .center_y()
            .fill(set_alpha(theme.text(), 0.025));

        if signed_in {
            let pending = s.client.ext.t3k_favorites_pending.contains(&tone.id);
            foot_row = foot_row.child(
                el().key(format!("t3k/cfav/{key_prefix}/{}", tone.id))
                    .size(26.0, 26.0)
                    .radius(5.0)
                    .center()
                    .hover_fill(set_alpha(theme.text(), 0.08))
                    .cursor(if pending { Cursor::Default } else { Cursor::Pointer })
                    .help(if favorited {
                        tr("common.removeFromFavourites")
                    } else {
                        tr("common.addToFavourites")
                    })
                    .on_press(move |s: &mut AppState| {
                        if !s.client.ext.t3k_favorites_pending.contains(&fav_tid) {
                            s.proto.toggle_tone3000_favorite(&mut s.client, &fav_tid);
                        }
                    })
                    .child(icon_el(
                        &s.assets,
                        if favorited { "ui-heart-filled" } else { "ui-heart" },
                        13.0,
                        if favorited {
                            theme.preset_favorite()
                        } else {
                            theme.text_secondary()
                        },
                    )),
            );
        }

        foot_row = foot_row
            .child(spacer())
            .child(skinned_button(
                &format!("t3k/cdet/{key_prefix}/{}", tone.id),
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some(tr("common.details")),
                None,
                25.0,
                10.0,
                false,
                move |s| open_tone_detail(s, tone_det.clone(), push_detail),
            ))
            .child(skinned_button(
                &format!("t3k/cimp/{key_prefix}/{}", tone.id),
                theme,
                &s.assets,
                if owned { ButtonLook::Edged } else { ButtonLook::Primary },
                Some("ui-download"),
                Some(if owned {
                    tr("common.reImport")
                } else {
                    tr("common.import2")
                }),
                None,
                25.0,
                10.0,
                false,
                move |s| {
                    if tone_imp.models.is_empty() {
                        open_tone_detail(s, tone_imp.clone(), push_detail);
                    } else {
                        let rt = if is_ir_tone(&tone_imp) { "ir" } else { "nam" };
                        let mut queued = 0usize;

                        for m in &tone_imp.models {
                            if !m.download_url.is_empty() {
                                s.proto.send(
                                    "importRemoteResource",
                                    crate::model_ext::tone3000_import_request(
                                        &tone_imp,
                                        m,
                                        rt,
                                        &format!("t3k-imp-{}", m.id),
                                    ),
                                );
                                queued += 1;
                            }
                        }

                        s.client.set_toast(tr_args(
                            "tone3000.importingCapturesFrom",
                            &[("count", &queued), ("title", &tone_imp.title)],
                        ));
                    }
                },
            ));

        card = card.child(el().w_full().h(1.0).fill(theme.border())).child(foot_row);
    }

    card
}

// ── Mode 2: By Audio / Tone2Vec Similarity ─────────────────────────────────────

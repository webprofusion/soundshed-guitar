use super::*;

pub(super) fn build_discover_view(s: &AppState, theme: &Theme) -> El {
    let trending = &s.client.ext.t3k_discover_tones;
    let creators = &s.client.ext.t3k_discover_creators;

    if s.client.ext.t3k_discover_loading && trending.is_empty() {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(24.0)
            .center()
            .gap(8.0)
            .child(
                text(tr("tone3000.discoveringPopularTone3000Captures"))
                    .font(theme.ui_font(13.0, 500.0))
                    .color(theme.text_muted()),
            );
    }

    if !s.client.ext.t3k_discover_error.is_empty() && trending.is_empty() {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(24.0)
            .items_center()
            .justify_center()
            .gap(10.0)
            .child(
                text(tr_args(
                    "tone3000.couldNotLoadTone3000Discover",
                    &[("error", &s.client.ext.t3k_discover_error)],
                ))
                .font(theme.ui_font(12.5, 600.0))
                .color(theme.warning()),
            )
            .child(skinned_button(
                "t3k/disc-retry",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-refresh"),
                Some(tr("common.retry")),
                None,
                30.0,
                11.5,
                false,
                |s| {
                    s.proto.fetch_tone3000_discover(&mut s.client, true);
                },
            ));
    }

    if trending.is_empty() {
        return col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(24.0)
            .items_center()
            .justify_center()
            .gap(10.0)
            .child(
                text(tr("tone3000.discoverTrendingNamCapturesIrs"))
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_secondary()),
            )
            .child(skinned_button(
                "t3k/disc-load",
                theme,
                &s.assets,
                ButtonLook::Primary,
                None,
                Some(tr("tone3000.loadDiscover")),
                None,
                30.0,
                11.5,
                false,
                |s| {
                    s.proto.fetch_tone3000_discover(&mut s.client, true);
                },
            ));
    }

    let hero_idx = s.t3k_discover_hero_idx.min(trending.len().saturating_sub(1));
    let hero_tone = &trending[hero_idx];
    let signed_in = !s
        .client
        .ext
        .setting_str(app_config::TONE3000_OAUTH_ACCESS_TOKEN, "")
        .is_empty();

    // Left: Top-10 Popular Captures Chart
    let mut chart_list = col().w_full().gap(2.0);

    for (idx, tone) in trending.iter().take(10).enumerate() {
        let active = idx == hero_idx;
        let thumb_px = s.assets.remote_image(&tone.thumbnail_url, 96.0);
        let thumb = if let Some(px) = thumb_px {
            el().size(34.0, 34.0)
                .radius(6.0)
                .clip_rounded(6.0)
                .child(el().size(34.0, 34.0).pixels_fit(&px, SurfaceFit::Fill))
        } else {
            el().size(34.0, 34.0)
                .radius(6.0)
                .center()
                .fill(set_alpha(theme.text(), 0.08))
                .child(
                    text(tone_initials(&tone.title))
                        .font(theme.ui_font(10.0, 700.0))
                        .color(theme.text_muted()),
                )
        };
        let tone_open = tone.clone();
        let is_fav_row = s.client.ext.t3k_favorites_ids.contains(&tone.id);
        chart_list = chart_list.child(
            row()
                .key(format!("t3k/chart/{idx}"))
                .w_full()
                .h(44.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(7.0)
                .fill(if active {
                    theme.accent_tint()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if active {
                        set_alpha(theme.accent(), 0.65)
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(set_alpha(theme.text(), 0.06))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    if s.t3k_discover_hero_idx == idx {
                        open_tone_detail(s, tone_open.clone(), false);
                    } else {
                        s.t3k_discover_hero_idx = idx;
                    }
                })
                .child(
                    el().w(18.0).center().child(
                        text(format!("{}", idx + 1))
                            .font(theme.ui_font(11.0, 700.0))
                            .color(if active { theme.accent() } else { theme.text_muted() }),
                    ),
                )
                .child(thumb)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(1.0)
                        .child(
                            text(tone.title.as_str())
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text())
                                .truncate(),
                        )
                        .child(
                            text(creator_label(tone))
                                .font(theme.ui_font(9.5, 500.0))
                                .color(theme.text_muted())
                                .truncate(),
                        ),
                )
                .children(is_fav_row.then(|| icon_el(&s.assets, "ui-heart-filled", 11.0, theme.preset_favorite())))
                .child(
                    text(format!("↓ {}", format_compact_count(tone.downloads)))
                        .font(theme.ui_font(10.0, 600.0))
                        .color(theme.text_secondary()),
                ),
        );
    }

    let stack_discover = s.viewport[0] < 900.0;
    let chart_card = col()
        .w(if stack_discover { f32::INFINITY } else { 340.0 })
        .padding(12.0)
        .gap(8.0)
        .radius(12.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(
                    text(tr("common.popularCaptures"))
                        .font(theme.title_font(14.5))
                        .color(theme.text()),
                )
                .child(
                    text(tr("tone3000.theMostDownloadedCapturesRight"))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.text_muted()),
                ),
        )
        .child(chart_list)
        .child(
            row().w_full().pt(2.0).child(
                el().key("t3k/chart-more")
                    .px(6.0)
                    .py(4.0)
                    .radius(5.0)
                    .hover_fill(set_alpha(theme.accent(), 0.12))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| {
                        s.tones_t3k_mode = crate::app_state::T3kMode::Search;
                        s.t3k_creator_filter = None;
                        s.tones_t3k_sort = "downloads-weekly".to_string();

                        if s.tones_t3k_category == "all" || s.tones_t3k_category.is_empty() {
                            s.tones_t3k_category = "pedal".to_string();
                        }

                        let cat = s.tones_t3k_category.clone();
                        s.tones_t3k_search = crate::text_field::TextEdit::new("");
                        s.client.ext.t3k_page = 1;
                        s.proto
                            .fetch_tone3000_with_creator(&mut s.client, "search", "", "downloads-weekly", &cat, "");
                    })
                    .child(
                        text(tr("tone3000.popularInEachCategory"))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.accent()),
                    ),
            ),
        );

    // Right: Full-bleed Hero Showcase Carousel
    let hero_h = 460.0;
    let hero_bg = if let Some(px) = s.assets.remote_image(&hero_tone.thumbnail_url, 720.0) {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(hero_h)
            .pixels_fit(&px, SurfaceFit::Fill)
    } else {
        el().absolute(0.0, 0.0)
            .w_full()
            .h(hero_h)
            .center()
            .fill(set_alpha(theme.accent(), 0.14))
            .child(
                text(tone_initials(&hero_tone.title))
                    .font(theme.title_font(72.0))
                    .color(set_alpha(theme.text(), 0.14)),
            )
    };
    // Dark scrim gradient from subtle top to rich opaque bottom for crisp legible text over any photo
    let hero_scrim = el()
        .absolute(0.0, 0.0)
        .w_full()
        .h(hero_h)
        .gradient(argb(0x440B0C10), argb(0xF50B0C10));

    let total_slides = trending.len().min(10);
    let mut dots = row().gap(5.0).center_y();

    for i in 0..total_slides {
        let active = i == hero_idx;
        dots = dots.child(
            el().key(format!("t3k/hero-dot/{i}"))
                .w(if active { 18.0 } else { 7.0 })
                .h(7.0)
                .radius(4.0)
                .fill(if active { theme.accent() } else { argb(0x66FFFFFF) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| s.t3k_discover_hero_idx = i),
        );
    }

    let owned_index = T3kOwnedIndex::from_state(s);
    let hero_lib_status = owned_index.import_status(hero_tone);
    let hero_fav = s.client.ext.t3k_favorites_ids.contains(&hero_tone.id);
    let hero_open = hero_tone.clone();
    let hero_imp = hero_tone.clone();
    let hero_cr_user = hero_tone.creator.clone();
    let hero_cr_label = creator_label(hero_tone);
    let hero_fav_id = hero_tone.id.clone();

    let hero_top_controls = row()
        .w_full()
        .center_y()
        .child(
            el().px(9.0)
                .py(4.0)
                .radius(12.0)
                .fill(argb(0xAA0B0C10))
                .border(1.0, argb(0x44FFFFFF))
                .child(
                    text(tr_args("tone3000.trending", &[("heroIdx", &(hero_idx + 1))]))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.accent()),
                ),
        )
        .child(spacer())
        .child(
            row()
                .gap(6.0)
                .child(
                    el().key("t3k/hero-prev")
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .fill(argb(0x990B0C10))
                        .border(1.0, argb(0x44FFFFFF))
                        .hover_fill(argb(0xCC0B0C10))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            if total_slides > 0 {
                                s.t3k_discover_hero_idx = (s.t3k_discover_hero_idx + total_slides - 1) % total_slides;
                            }
                        })
                        .child(icon_el(&s.assets, "ui-chevron-left", 13.0, argb(0xFFFFFFFF))),
                )
                .child(
                    el().key("t3k/hero-next")
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .center()
                        .fill(argb(0x990B0C10))
                        .border(1.0, argb(0x44FFFFFF))
                        .hover_fill(argb(0xCC0B0C10))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            if total_slides > 0 {
                                s.t3k_discover_hero_idx = (s.t3k_discover_hero_idx + 1) % total_slides;
                            }
                        })
                        .child(icon_el(&s.assets, "ui-chevron-right", 13.0, argb(0xFFFFFFFF))),
                ),
        );

    let mut hero_actions = row()
        .gap(8.0)
        .center_y()
        .child(skinned_button(
            "t3k/hero-details",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.details")),
            None,
            32.0,
            11.5,
            false,
            move |s| {
                open_tone_detail(s, hero_open.clone(), false);
            },
        ))
        .child(skinned_button(
            "t3k/hero-import",
            theme,
            &s.assets,
            ButtonLook::Edged,
            Some("ui-download"),
            Some(if hero_lib_status == "none" {
                tr("common.import2")
            } else {
                tr("common.reImport")
            }),
            None,
            32.0,
            11.5,
            false,
            move |s| {
                // Open detail page so user sees models & imports immediately (or import all if models already fetched)
                if hero_imp.models.is_empty() {
                    open_tone_detail(s, hero_imp.clone(), false);
                } else {
                    let rt = if is_ir_tone(&hero_imp) { "ir" } else { "nam" };
                    let mut queued = 0usize;

                    for m in &hero_imp.models {
                        if !m.download_url.is_empty() {
                            s.proto.send(
                                "importRemoteResource",
                                crate::model_ext::tone3000_import_request(
                                    &hero_imp,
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
                        &[("count", &queued), ("title", &hero_imp.title)],
                    ));
                }
            },
        ));

    if signed_in {
        hero_actions = hero_actions.child(skinned_button(
            "t3k/hero-fav",
            theme,
            &s.assets,
            if hero_fav {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            Some(if hero_fav { "ui-heart-filled" } else { "ui-heart" }),
            Some(if hero_fav {
                tr("common.favourited")
            } else {
                tr("common.favourite")
            }),
            None,
            32.0,
            11.0,
            s.client.ext.t3k_favorites_pending.contains(&hero_tone.id),
            move |s| s.proto.toggle_tone3000_favorite(&mut s.client, &hero_fav_id),
        ));
    }

    let hero_overlay = col()
        .w_full()
        .h(hero_h)
        .padding(20.0)
        .gap(10.0)
        .child(hero_top_controls)
        .child(spacer())
        .child(
            text(hero_tone.title.as_str())
                .font(theme.title_font(22.0))
                .color(argb(0xFFFFFFFF))
                .w_full()
                .wrap(),
        )
        .child(
            row()
                .gap(7.0)
                .center_y()
                .child(creator_avatar(
                    s,
                    theme,
                    &hero_tone.creator_avatar_url,
                    &hero_cr_label,
                    22.0,
                ))
                .child(text("by").font(theme.ui_font(11.5, 400.0)).color(argb(0xB8FFFFFF)))
                .child(
                    row()
                        .key("t3k/hero-creator")
                        .gap(4.0)
                        .center_y()
                        .px(6.0)
                        .py(2.0)
                        .radius(5.0)
                        .hover_fill(argb(0x28FFFFFF))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            browse_creator(s, hero_cr_user.clone(), hero_cr_label.clone())
                        })
                        .child(
                            text(creator_label(hero_tone))
                                .font(theme.ui_font(12.0, 600.0))
                                .color(argb(0xFFFFFFFF)),
                        )
                        .child(if hero_tone.creator_verified {
                            icon_el(&s.assets, "ui-verified", 12.0, theme.accent())
                        } else {
                            el()
                        }),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(
                    text(format!(
                        "{} · {}",
                        describe_t3k_contents(hero_tone),
                        describe_t3k_gear(&hero_tone.gear)
                    ))
                    .font(theme.ui_font(11.5, 500.0))
                    .color(argb(0xD8FFFFFF)),
                )
                .child(if !hero_tone.architecture.is_empty() {
                    el().px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.accent(), 0.28))
                        .child(
                            text(hero_tone.architecture.as_str())
                                .font(theme.ui_font(9.5, 700.0))
                                .color(argb(0xFFFFFFFF)),
                        )
                } else {
                    el()
                })
                .child(if hero_lib_status != "none" {
                    el().px(7.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.success(), 0.25))
                        .border(1.0, set_alpha(theme.success(), 0.6))
                        .child(
                            text(if hero_lib_status == "imported" {
                                format!("✓ {}", tr("common.inLibrary"))
                            } else {
                                tr("common.partlyImported").to_string()
                            })
                            .font(theme.ui_font(9.5, 700.0))
                            .color(argb(0xFFFFFFFF)),
                        )
                } else {
                    el()
                }),
        )
        .child(
            row()
                .gap(16.0)
                .center_y()
                .child(
                    text(tr_args(
                        "tone3000.downloads2",
                        &[("downloads", &format_thousands(hero_tone.downloads))],
                    ))
                    .font(theme.ui_font(11.5, 600.0))
                    .color(argb(0xE8FFFFFF)),
                )
                .child(
                    text(tr_args(
                        "tone3000.favourites2",
                        &[("favorites", &format_thousands(hero_tone.favorites))],
                    ))
                    .font(theme.ui_font(11.5, 600.0))
                    .color(argb(0xE8FFFFFF)),
                ),
        )
        .child(
            row()
                .w_full()
                .pt(4.0)
                .center_y()
                .child(hero_actions)
                .child(spacer())
                .child(dots),
        );

    let hero_card = el()
        .w(if stack_discover { f32::INFINITY } else { 0.0 })
        .grow(if stack_discover { 0.0 } else { 1.0 })
        .min_w(0.0)
        .h(hero_h)
        .radius(12.0)
        .clip_rounded(12.0)
        .border(1.0, theme.border())
        .child(hero_bg)
        .child(hero_scrim)
        .child(hero_overlay);

    // Bottom: Horizontally scrollable Creators Strip
    let mut creators_section = col().w_full().gap(10.0);
    let visible_creators: Vec<&Tone3000Creator> = creators.iter().filter(|c| !c.username.is_empty()).collect();

    creators_section = creators_section.child(
        col()
            .w_full()
            .gap(2.0)
            .child(
                text(tr("common.creators"))
                    .font(theme.title_font(15.0))
                    .color(theme.text()),
            )
            .child(
                text(tr("tone3000.whoIsBehindTheMost"))
                    .font(theme.ui_font(11.0, 400.0))
                    .color(theme.text_muted()),
            ),
    );

    if visible_creators.is_empty() {
        creators_section = creators_section.child(
            text(if s.client.ext.t3k_creators_failed {
                tr("tone3000.creatorsCouldNotBeLoaded")
            } else {
                tr("tone3000.loadingTopCreators")
            })
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.text_muted()),
        );
    } else {
        let mut cr_row = row().w_full().gap(10.0).scroll_x();

        for c in &visible_creators {
            let uname = c.username.clone();
            let lbl = c.name.clone();
            let bio_tip = if c.bio.is_empty() {
                tr_args("common.tonesBy", &[("label", &c.name)])
            } else {
                c.bio.clone()
            };
            cr_row = cr_row.child(
                col()
                    .key(format!("t3k/creator/{}", c.username))
                    .w(156.0)
                    .padding(12.0)
                    .gap(6.0)
                    .items_center()
                    .radius(10.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .help(bio_tip)
                    .on_press(move |s: &mut AppState| browse_creator(s, uname.clone(), lbl.clone()))
                    .child(creator_avatar(s, theme, &c.avatar_url, &c.name, 48.0))
                    .child(
                        row()
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(c.name.as_str())
                                    .font(theme.ui_font(12.0, 600.0))
                                    .color(theme.text())
                                    .truncate(),
                            )
                            .child(if c.verified {
                                icon_el(&s.assets, "ui-verified", 12.0, theme.accent())
                            } else {
                                el()
                            }),
                    )
                    .child(
                        text(tr_args(
                            "tone3000.tones",
                            &[("count", &format_thousands(c.tones_count))],
                        ))
                        .font(theme.ui_font(10.0, 500.0))
                        .color(theme.text_muted()),
                    )
                    .child(
                        text(format!("↓ {}", format_compact_count(c.downloads_count)))
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.text_secondary()),
                    ),
            );
        }

        creators_section = creators_section.child(cr_row);
    }

    let top_stage = if stack_discover {
        col().w_full().gap(14.0).child(hero_card).child(chart_card)
    } else {
        row()
            .w_full()
            .gap(14.0)
            .items_start()
            .child(chart_card)
            .child(hero_card)
    };

    let stale_error_banner = (!s.client.ext.t3k_discover_error.is_empty()).then(|| {
        row()
            .w_full()
            .px(12.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.warning())
            .child(
                text(tr_args(
                    "tone3000.couldNotLoadTone3000Discover",
                    &[("error", &s.client.ext.t3k_discover_error)],
                ))
                .font(theme.ui_font(11.5, 500.0))
                .color(theme.warning())
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
            )
            .child(skinned_button(
                "t3k/disc-stale-retry",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-refresh"),
                Some(tr("common.retry")),
                None,
                26.0,
                10.5,
                false,
                |s| {
                    s.proto.fetch_tone3000_discover(&mut s.client, true);
                },
            ))
    });

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(18.0)
        .children(stale_error_banner)
        .child(top_stage)
        .child(creators_section)
}

// ── Mode 1 & 3: Search / Favourites ────────────────────────────────────────────

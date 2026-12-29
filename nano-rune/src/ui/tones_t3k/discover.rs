use super::*;
use crate::ui::scroll_bar::ScrollBar;

const HERO_H: f32 = 556.0;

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

    // The showcase is taller than a phone on its side: the list is enough, and a press opens a tone.
    let phone = s.is_phone();
    let hero_idx = s.t3k_discover_hero_idx.min(trending.len().saturating_sub(1));
    // Left: Top-10 Popular Captures Chart
    let mut chart_list = col().w_full().gap(2.0);

    for (idx, tone) in trending.iter().take(10).enumerate() {
        let active = !phone && idx == hero_idx;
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
                    if phone || s.t3k_discover_hero_idx == idx {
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
        .w(400.0)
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
                .children((!phone).then(|| {
                    text(tr("tone3000.theMostDownloadedCapturesRight"))
                        .font(theme.ui_font(10.5, 400.0))
                        .color(theme.text_muted())
                })),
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
                        s.t3k_creator_filter = None;
                        s.tones_t3k_sort = "downloads-weekly".to_string();
                        s.tones_t3k_search = crate::text_field::TextEdit::new("");
                        search_from_first(s);
                    })
                    .child(
                        text(tr("tone3000.popularInEachCategory"))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.accent()),
                    ),
            ),
        );

    // Right: the showcase, as tall as the chart beside it.
    let hero_h = if stack_discover { 330.0 } else { HERO_H };
    let hero_card = if stack_discover { el().w_full() } else { el().w(0.0) }
        .grow(if stack_discover { 0.0 } else { 1.0 })
        .min_w(0.0)
        .child(hero::build_hero(
            s,
            theme,
            &trending[hero_idx],
            hero_idx,
            trending.len().min(10),
            hero_h,
        ));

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

    let top_stage = if phone {
        chart_card.w_full()
    } else if stack_discover {
        col().w_full().gap(14.0).child(hero_card).child(chart_card.w_full())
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
        .key("t3k/discover-scroll")
        .scroll_with_bar(theme)
        .padding(if phone { 10.0 } else { 16.0 })
        .gap(if phone { 12.0 } else { 18.0 })
        .children(stale_error_banner)
        .child(top_stage)
        .child(creators_section)
}

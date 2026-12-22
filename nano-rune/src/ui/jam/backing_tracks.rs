use super::*;

pub(super) fn open_backing_player(s: &mut AppState, video: crate::model_ext::BackingTrackVideo) {
    s.client.ext.active_backing_track = Some(video);
    s.backing_player_open = true;
    s.backing_player_minimized = false;

    if s.backing_player_pos[0] < 0.0 || s.backing_player_pos[1] < 0.0 {
        s.backing_player_pos = [(s.viewport[0] - 404.0).max(16.0), (s.viewport[1] - 322.0).max(60.0)];
    }
}

pub(crate) fn toggle_backing_favorite(s: &mut AppState, video: &crate::model_ext::BackingTrackVideo) {
    if let Some(pos) = s
        .client
        .ext
        .backing_favorites
        .iter()
        .position(|x| x.video_id == video.video_id)
    {
        s.client.ext.backing_favorites.remove(pos);
    } else {
        s.client.ext.backing_favorites.push(video.clone());
    }

    s.proto.jam_backing_action(json!({
        "action": "toggleFavorite",
        "videoId": video.video_id,
        "title": video.title,
        "channelTitle": video.channel,
        "thumbnailUrl": video.thumbnail_url,
    }));
}

pub(super) fn build_backing_tracks_section(s: &AppState, theme: &Theme, favs_only: bool) -> El {
    let list = if favs_only {
        &s.client.ext.backing_favorites
    } else {
        &s.client.ext.backing_tracks
    };

    let mut content = col().w_full().gap(12.0);

    if !favs_only {
        let has_yt_key = !s
            .client
            .ext
            .setting_str(app_config::JAM_YOUTUBE_API_KEY, "")
            .trim()
            .is_empty();
        content = content.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(34.0)
                        .px(10.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(icon_el(&s.assets, "ui-search", 12.5, theme.text_muted()))
                        .child(
                            text_input(&s.jam_backing_search, theme.ui_font(12.0, 400.0))
                                .single_line()
                                .label(tr("jam.searchBackingTracks"))
                                .placeholder("e.g. A minor blues rock guitar backing track…", theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_backing_search)
                                .on_submit(|s: &mut AppState, _tx| {
                                    let q = s.jam_backing_search.text.clone();
                                    s.proto.fetch_backing_tracks(&mut s.client, &q);
                                }),
                        ),
                )
                .child(skinned_button(
                    "jam/bt-go",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-search"),
                    Some(tr("common.search")),
                    None,
                    34.0,
                    11.5,
                    s.client.ext.backing_loading,
                    |s| {
                        let q = s.jam_backing_search.text.clone();
                        s.proto.fetch_backing_tracks(&mut s.client, &q);
                    },
                ))
                .child(if !list.is_empty() {
                    text(tr_args("jam.results", &[("count", &list.len())]))
                        .font(theme.ui_font(10.5, 500.0))
                        .color(theme.text_muted())
                } else {
                    el()
                }),
        );

        if !has_yt_key {
            content = content.child(
                row()
                    .w_full()
                    .padding(10.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(
                        text(tr("jam.youtubeApiKeyLabel"))
                            .font(theme.ui_font(10.5, 700.0))
                            .color(theme.text_secondary()),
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
                                text_input(&s.youtube_api_key_edit, theme.ui_font(11.0, 400.0))
                                    .single_line()
                                    .label(tr("jam.youtubeDataApiV3Key"))
                                    .placeholder(tr("jam.pasteYoutubeDataApiV3"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.youtube_api_key_edit),
                            ),
                    )
                    .child(skinned_button(
                        "jam/yt-save",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-save"),
                        Some(tr("jam.saveKey")),
                        None,
                        26.0,
                        10.5,
                        false,
                        |s| {
                            let key = s.youtube_api_key_edit.text.trim().to_string();

                            if !key.is_empty() {
                                s.proto
                                    .set_app_setting(&mut s.client, app_config::JAM_YOUTUBE_API_KEY, json!(key));
                                s.client.ext.backing_error.clear();
                                let q = s.jam_backing_search.text.clone();
                                s.proto.fetch_backing_tracks(&mut s.client, &q);
                                s.client.set_toast(tr("jam.savedYoutubeApiKey").to_string());
                            }
                        },
                    )),
            );
        }
    } else {
        content = content.child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr("jam.favouriteBackingTracks"))
                        .font(theme.title_font(15.0))
                        .color(theme.text()),
                )
                .child(spacer())
                .child(
                    text(tr_args("jam.saved", &[("count", &list.len())]))
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.text_muted()),
                ),
        );
    }

    if s.client.ext.backing_loading {
        content = content.child(
            el().w_full().py(36.0).center().child(
                text(tr("jam.searchingYoutubeForBackingTracks"))
                    .font(theme.ui_font(12.5, 500.0))
                    .color(theme.text_muted()),
            ),
        );
    } else if !s.client.ext.backing_error.is_empty() && !favs_only {
        content = content.child(
            col()
                .w_full()
                .padding(14.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.warning())
                .child(
                    text(tr_args(
                        "jam.youtubeSearchNotice",
                        &[("backingError", &s.client.ext.backing_error)],
                    ))
                    .font(theme.ui_font(11.5, 600.0))
                    .color(theme.warning()),
                ),
        );
    }

    if list.is_empty() && !s.client.ext.backing_loading {
        let presets = [
            (tr("jam.eMinorMetalBackingTrack"), tr("jam.eMinor130Bpm")),
            (tr("jam.aMinorSlowBluesBacking"), tr("jam.aMinor75Bpm")),
            (tr("jam.gMajorClassicRockJam"), tr("jam.gMajor115Bpm")),
            (tr("jam.dDorianFunkFusionGroove"), tr("jam.dDorian105Bpm")),
        ];
        let mut quick = row().w_full().gap(10.0);

        for (q, sub) in presets {
            quick = quick.child(
                col()
                    .key(format!("jam/bt-q/{q}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .padding(12.0)
                    .gap(4.0)
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.jam_backing_search = crate::text_field::TextEdit::new(q);
                        s.proto.fetch_backing_tracks(&mut s.client, q);
                    })
                    .child(
                        text(q)
                            .font(theme.ui_font(12.0, 600.0))
                            .color(theme.text())
                            .w_full()
                            .wrap(),
                    )
                    .child(text(sub).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())),
            );
        }

        let searched_empty =
            !favs_only && !s.jam_backing_search.text.trim().is_empty() && s.client.ext.backing_error.is_empty();
        content = content.child(
            col()
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(10.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(if favs_only {
                        tr("jam.noFavouriteBackingTracksPinned")
                    } else if searched_empty {
                        tr("jam.noMatchingBackingTracksFound")
                    } else {
                        tr("jam.quickJamSearches")
                    })
                    .font(theme.ui_font(12.0, 600.0))
                    .color(theme.text_secondary())
                    .w_full()
                    .wrap(),
                )
                .child(if favs_only { el() } else { quick }),
        );
    } else if !list.is_empty() {
        // 4-column thumbnail card grid matching WebView `jam/panel.ts`
        let cols = if s.viewport[0] >= 1120.0 {
            4
        } else if s.viewport[0] >= 840.0 {
            3
        } else {
            2
        };
        let active_vid = s
            .client
            .ext
            .active_backing_track
            .as_ref()
            .filter(|_| s.backing_player_open)
            .map(|v| v.video_id.as_str());
        let mut cards: Vec<El> = Vec::new();

        for v in list {
            let v_play = v.clone();
            let v_fav = v.clone();
            let is_fav = s.client.ext.backing_favorites.iter().any(|x| x.video_id == v.video_id);
            let is_playing = active_vid == Some(v.video_id.as_str());
            let thumb_h = 114.0;

            let thumb_art = if let Some(px) = s.assets.remote_image(&v.thumbnail_url, 320.0) {
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h(thumb_h)
                    .pixels_fit(&px, SurfaceFit::Fill)
            } else {
                el().absolute(0.0, 0.0)
                    .w_full()
                    .h(thumb_h)
                    .center()
                    .fill(set_alpha(theme.text(), 0.06))
                    .child(icon_el(&s.assets, "ui-play", 22.0, theme.text_muted()))
            };

            let play_badge = el()
                .size(34.0, 34.0)
                .radius(17.0)
                .center()
                .fill(if is_playing { theme.accent() } else { argb(0xB80B0C10) })
                .border(1.0, if is_playing { Color::WHITE } else { argb(0x55FFFFFF) })
                .child(icon_el(&s.assets, "ui-play", 13.0, Color::WHITE));

            let fav_btn = el()
                .key(format!("jam/bt-fav/{}", v.video_id))
                .size(26.0, 26.0)
                .radius(13.0)
                .center()
                .fill(argb(0xAA0B0C10))
                .border(1.0, if is_fav { theme.accent() } else { argb(0x44FFFFFF) })
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .help(if is_fav {
                    tr("common.removeFromFavourites")
                } else {
                    tr("jam.pinToFavourites")
                })
                .on_press(move |s: &mut AppState| toggle_backing_favorite(s, &v_fav))
                .child(icon_el(
                    &s.assets,
                    if is_fav { "ui-star-filled" } else { "ui-star" },
                    12.0,
                    if is_fav { theme.warning() } else { Color::WHITE },
                ));

            let cover = el()
                .w_full()
                .h(thumb_h)
                .clip_rounded(0.0)
                .child(thumb_art)
                .child(
                    el().absolute(0.0, 0.0)
                        .w_full()
                        .h(thumb_h)
                        .gradient(argb(0x22000000), argb(0x990B0C10)),
                )
                .child(el().absolute(0.0, 0.0).w_full().h(thumb_h).center().child(play_badge))
                .child(
                    col().w_full().child(
                        row()
                            .w_full()
                            .padding(8.0)
                            .items_start()
                            .child(if is_playing {
                                el().px(6.0).py(2.0).radius(4.0).fill(theme.accent()).child(
                                    text(tr_upper("common.playing2"))
                                        .font(theme.ui_font(8.0, 700.0))
                                        .color(theme.on_accent()),
                                )
                            } else {
                                el()
                            })
                            .child(spacer())
                            .child(fav_btn),
                    ),
                );

            cards.push(
                col()
                    .key(format!("jam/bt/{}", v.video_id))
                    .grow(1.0)
                    .min_w(0.0)
                    .radius(10.0)
                    .clip_rounded(10.0)
                    .fill(theme.card())
                    .border(
                        if is_playing { 1.5 } else { 1.0 },
                        if is_playing { theme.accent() } else { theme.border() },
                    )
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| open_backing_player(s, v_play.clone()))
                    .child(cover)
                    .child(
                        col()
                            .w_full()
                            .padding(10.0)
                            .gap(5.0)
                            .child(
                                el().w_full().max_h(34.0).clip_rounded(0.0).child(
                                    text(v.title.as_str())
                                        .font(theme.ui_font(11.5, 600.0))
                                        .color(theme.text())
                                        .w_full()
                                        .wrap(),
                                ),
                            )
                            .child(
                                row().w_full().center_y().child(
                                    el().px(6.0)
                                        .py(2.0)
                                        .radius(4.0)
                                        .fill(set_alpha(theme.text(), 0.06))
                                        .child(
                                            text(v.channel.as_str())
                                                .font(theme.ui_font(9.5, 500.0))
                                                .color(theme.text_muted())
                                                .truncate(),
                                        ),
                                ),
                            ),
                    ),
            );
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
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .scroll(ScrollSpec::default())
        .child(content)
}

//! Backing Tracks: a search over one list, which holds the favourites until there is a search
//! (`core/ui/ts/jam/panel.ts`).

use super::*;
use crate::model_ext::BackingTrackVideo;
use crate::ui::page_bar::BAR_H;
use crate::ui::scroll_bar::ScrollBar;

/// The player's width (`PLAYER_WIDTH` in `jam/state.ts`).
pub(super) const PLAYER_W: f32 = 420.0;
const GAP: f32 = 12.0;
const MIN_CARD_W: f32 = 190.0;

pub(super) fn open_backing_player(s: &mut AppState, video: BackingTrackVideo) {
    s.client.ext.active_backing_track = Some(video);
    s.backing_player_open = true;
    s.backing_player_minimized = false;

    if s.backing_player_pos[0] < 0.0 || s.backing_player_pos[1] < 0.0 {
        s.backing_player_pos = [(s.viewport[0] - PLAYER_W - 24.0).max(16.0), 96.0];
    }
}

pub(crate) fn toggle_backing_favorite(s: &mut AppState, video: &BackingTrackVideo) {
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

/// The heart of a card and of the player, filled once a favourite.
pub(super) fn star_button(s: &AppState, theme: &Theme, key: &str, video: &BackingTrackVideo, size: f32) -> El {
    let on = s
        .client
        .ext
        .backing_favorites
        .iter()
        .any(|x| x.video_id == video.video_id);
    let tip = tr(if on {
        "common.removeFromFavourites"
    } else {
        "common.addToFavourites"
    });
    let video = video.clone();
    el().key(key)
        .role("button")
        .focusable(true)
        .label(tip)
        .size(size, size)
        .center()
        .radius(theme.corner(8.0))
        .fill(if on {
            set_alpha(theme.preset_favorite(), 0.2)
        } else {
            set_alpha(theme.text(), 0.05)
        })
        .border(
            1.0,
            if on {
                set_alpha(theme.preset_favorite(), 0.5)
            } else {
                set_alpha(theme.text(), 0.12)
            },
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help(tip)
        .on_press(move |s: &mut AppState| toggle_backing_favorite(s, &video))
        .child(icon_el(
            &s.assets,
            if on { "ui-heart-filled" } else { "ui-heart" },
            14.0,
            if on {
                theme.preset_favorite()
            } else {
                theme.text_secondary()
            },
        ))
}

fn search(s: &mut AppState) {
    let query = s.jam_backing_search.text.clone();
    s.proto.fetch_backing_tracks(&mut s.client, &query);
}

/// The search, as tall as the row it is in.
fn search_field(s: &AppState, theme: &Theme, height: f32) -> El {
    row()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(height)
        .px(if height < 40.0 { 10.0 } else { 14.0 })
        .center_y()
        .radius(theme.corner(if height < 40.0 { 6.0 } else { 12.0 }))
        .fill(theme.input())
        .border(1.0, theme.border_medium())
        .child(
            text_input(&s.jam_backing_search, theme.ui_font(12.5, 400.0))
                .single_line()
                .label(tr("jam.searchBackingTracks"))
                .help(tr("jam.searchBackingTracks"))
                .placeholder(tr("jam.searchByArtistSongKey"), theme.text_muted())
                .color(theme.text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.jam_backing_search)
                .on_submit(|s: &mut AppState, _tx| search(s)),
        )
        .children((!s.jam_backing_search.text.is_empty()).then(|| {
            let tip = tr("common.clear");
            el().key("jam/bt-clear")
                .role("button")
                .focusable(true)
                .label(tip)
                .help(tip)
                .size(28.0, 28.0)
                .center()
                .radius(6.0)
                .hover_fill(set_alpha(theme.text(), 0.08))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| s.jam_backing_search = crate::text_field::TextEdit::new(""))
                .child(icon_el(&s.assets, "ui-close", 12.0, theme.text_secondary()))
        }))
}

fn search_row(s: &AppState, theme: &Theme) -> El {
    row()
        .w_full()
        .gap(GAP)
        .center_y()
        .child(search_field(s, theme, 40.0))
        .child(skinned_button(
            "jam/bt-go",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.search")),
            None,
            40.0,
            12.0,
            false,
            search,
        ))
}

/// The key YouTube asks for, while there is none. The web UI has it only in Settings.
fn api_key_row(s: &AppState, theme: &Theme) -> El {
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
                        .help(tr("jam.youtubeDataApiV3Key"))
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
                    s.client.set_toast(tr("jam.savedYoutubeApiKey").to_string());
                }
            },
        ))
}

/// Whether the list is a search's: one was made, and the field has not been emptied since.
fn searched(s: &AppState) -> bool {
    s.client.ext.backing_asked && !s.jam_backing_search.text.trim().is_empty()
}

/// What the last search has to say, and whether that is an error.
fn status_of(s: &AppState) -> Option<(&str, bool)> {
    let ext = &s.client.ext;

    if !searched(s) {
        None
    } else if ext.backing_loading {
        Some((tr("jam.searchingYoutubeForBackingTracks"), false))
    } else if !ext.backing_error.is_empty() {
        Some((ext.backing_error.as_str(), true))
    } else if ext.backing_tracks.is_empty() {
        Some((tr("jam.noMatchingBackingTracksFound"), false))
    } else {
        None
    }
}

/// Before the first search: ready-made ones to press. Nothing is searched for until the player asks.
fn start_card(s: &AppState, theme: &Theme) -> El {
    let word = |i: usize, words: &'static str| {
        el().key(format!("jam/bt-start/{i}"))
            .role("button")
            .focusable(true)
            .h(if s.is_wide() { 34.0 } else { 40.0 })
            .px(14.0)
            .center()
            .radius(20.0)
            .fill(theme.card())
            .border(1.0, theme.border_medium())
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.jam_backing_search = crate::text_field::TextEdit::new(words);
                search(s);
            })
            .child(text(words).font(theme.ui_font(13.0, 400.0)).color(theme.text()))
    };
    col()
        .w_full()
        .padding(if s.is_phone() { 12.0 } else { 24.0 })
        .gap(10.0)
        .radius(theme.corner(16.0))
        .fill(theme.card())
        .border(1.0, theme.border_medium())
        .child(
            text(tr("jam.whatDoYouWantToPlay"))
                .font(theme.ui_font(16.0, 600.0))
                .color(theme.text())
                .w_full()
                .wrap(),
        )
        .child(
            text(tr("jam.typeAnArtistSongKeyOr"))
                .font(theme.ui_font(13.0, 400.0))
                .color(theme.text_secondary())
                .w_full()
                .wrap(),
        )
        .child(
            row().w_full().gap(8.0).flex_wrap().children(
                ui_shared::JAM_STARTER_SEARCHES
                    .iter()
                    .enumerate()
                    .map(|(i, words)| word(i, words)),
            ),
        )
}

pub(super) fn build_backing_tracks_section(s: &AppState, theme: &Theme) -> El {
    let phone = s.is_phone();
    let mut content = col().w_full().gap(GAP).children((!phone).then(|| search_row(s, theme)));

    if s.client
        .ext
        .setting_str(app_config::JAM_YOUTUBE_API_KEY, "")
        .trim()
        .is_empty()
    {
        content = content.child(api_key_row(s, theme));
    }

    let status = status_of(s);

    if let Some((line, failed)) = status {
        content = content.child(
            el().w_full()
                .padding(24.0)
                .radius(theme.corner(16.0))
                .fill(theme.card())
                .border(
                    1.0,
                    if failed {
                        set_alpha(theme.error(), 0.4)
                    } else {
                        theme.border_medium()
                    },
                )
                .child(
                    text(line)
                        .font(theme.ui_font(13.0, 400.0))
                        .color(if failed { theme.error() } else { theme.text_secondary() })
                        .w_full()
                        .wrap(),
                ),
        );
    }

    let ext = &s.client.ext;

    if searched(s) && !ext.backing_tracks.is_empty() {
        content = content.child(card_grid(s, theme, &ext.backing_tracks));
    } else if !ext.backing_loading && !ext.backing_favorites.is_empty() {
        content = content
            .child(
                text(tr("common.favourites"))
                    .font(theme.ui_font(13.0, 700.0))
                    .color(theme.text_secondary()),
            )
            .child(card_grid(s, theme, &ext.backing_favorites));
    } else if status.is_none() {
        content = content.child(start_card(s, theme));
    }

    let list = col()
        .w_full()
        .min_h(0.0)
        .padding(if phone { 10.0 } else { 16.0 })
        .key("bt/scroll")
        .scroll_with_bar(theme)
        .child(content);

    if !phone {
        return list.h_full();
    }

    let go = skinned_button(
        "jam/bt-go",
        theme,
        &s.assets,
        ButtonLook::Primary,
        Some("ui-search"),
        None,
        Some(BAR_H),
        BAR_H,
        13.0,
        false,
        search,
    )
    .label(tr("common.search"))
    .help(tr("common.search"));
    let bar = phone::jam_bar(s, theme, JamSection::BackingTracks)
        .find([search_field(s, theme, BAR_H), go])
        .build(s, theme);
    col().w_full().h_full().min_h(0.0).child(bar).child(list.grow(1.0))
}

/// As many equal columns as fit without a card getting too narrow.
fn columns(width: f32) -> usize {
    (((width + GAP) / (MIN_CARD_W + GAP)) as usize).max(1)
}

fn card_grid(s: &AppState, theme: &Theme, videos: &[BackingTrackVideo]) -> El {
    let width = s
        .dynamic_widths
        .get("bt_grid")
        .copied()
        .unwrap_or(s.viewport[0] - 260.0)
        .max(MIN_CARD_W);
    let cols = columns(width);
    // Rounded down, so the last card of a row never falls to the next one.
    let card_w = ((width - GAP * (cols - 1) as f32) / cols as f32).floor();
    let mut grid = col().w_full().gap(GAP).on_layout_tx(|s: &mut AppState, r, tx| {
        if (s.dynamic_widths.get("bt_grid").copied().unwrap_or(0.0) - r[2]).abs() > 0.5 {
            s.dynamic_widths.insert("bt_grid".to_string(), r[2]);
        } else {
            tx.live_only();
        }
    });

    for line in videos.chunks(cols) {
        grid = grid.child(
            row()
                .w_full()
                .gap(GAP)
                .items_stretch()
                .children(line.iter().map(|v| card(s, theme, v, card_w))),
        );
    }

    grid
}

fn card(s: &AppState, theme: &Theme, v: &BackingTrackVideo, w: f32) -> El {
    let thumb_h = (w * 9.0 / 16.0).round();
    let hovered = s.jam_ui.hovered_track == v.video_id;
    let (play, id) = (v.clone(), v.video_id.clone());
    let picture = el().absolute(0.0, 0.0).size(w, thumb_h);

    let picture = match s.assets.remote_image(&v.thumbnail_url, 320.0) {
        Some(px) => picture.pixels_fit(&px, SurfaceFit::Fill),
        None => picture.gradient(argb(0xFF1E325A), argb(0xFF0C1428)),
    };

    let mut art = el()
        .key(format!("jam/bt/{}", v.video_id))
        .role("button")
        .focusable(true)
        .label(tr_args("common.play2", &[("title", &v.title)]))
        .help(tr_args("common.play2", &[("title", &v.title)]))
        .size(w, thumb_h)
        .clip_rounded(0.0)
        .cursor(Cursor::Pointer)
        .on_hover_change(move |s: &mut AppState, inside, _tx| {
            if inside {
                s.jam_ui.hovered_track.clone_from(&id);
            } else if s.jam_ui.hovered_track == id {
                s.jam_ui.hovered_track.clear();
            }
        })
        .on_press(move |s: &mut AppState| open_backing_player(s, play.clone()))
        .child(picture);

    if hovered {
        art = art.child(
            el().absolute(0.0, 0.0)
                .size(w, thumb_h)
                .center()
                .fill(argb(0x70000000))
                .child(icon_el(&s.assets, "ui-play", 20.0, argb(0xF5FFFFFF))),
        );
    }

    col()
        .w(w)
        .clip_rounded(theme.corner(10.0))
        .fill(theme.card())
        .border(1.0, theme.border_medium())
        .child(art)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .px(8.0)
                .pt(8.0)
                .pb(6.0)
                .gap(5.0)
                .child(
                    text(v.title.as_str())
                        .font(theme.ui_font(11.0, 600.0))
                        .color(theme.text())
                        .w_full()
                        .wrap()
                        .max_lines(2),
                )
                .child(
                    row().w_full().child(
                        el().px(6.0)
                            .py(1.0)
                            .max_w(w - 16.0)
                            .radius(8.0)
                            .fill(set_alpha(theme.text(), 0.05))
                            .border(1.0, theme.border_medium())
                            .child(
                                text(v.channel.as_str())
                                    .font(theme.ui_font(9.0, 400.0))
                                    .color(theme.text_secondary())
                                    .truncate(),
                            ),
                    ),
                ),
        )
        .child(el().w_full().h(1.0).fill(theme.border()))
        .child(row().w_full().px(8.0).pt(5.0).pb(7.0).child(star_button(
            s,
            theme,
            &format!("jam/bt-fav/{}", v.video_id),
            v,
            28.0,
        )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_fills_its_width() {
        assert_eq!(columns(190.0), 1);
        assert_eq!(columns(391.0), 1);
        assert_eq!(columns(392.0), 2);
        assert_eq!(columns(1240.0), 6);
        assert_eq!(columns(50.0), 1);
    }

    #[test]
    fn one_line_says_why_there_are_no_cards() {
        let mut s = AppState::for_tests();
        assert_eq!(status_of(&s), None, "the ready-made searches stand there");
        s.jam_backing_search = crate::text_field::TextEdit::new("blues");
        assert_eq!(status_of(&s), None, "typing is not a search yet");
        s.client.ext.backing_asked = true;
        assert_eq!(status_of(&s), Some((tr("jam.noMatchingBackingTracksFound"), false)));
        s.client.ext.backing_error = "Busy".into();
        assert_eq!(status_of(&s), Some(("Busy", true)));
        s.client.ext.backing_loading = true;
        assert_eq!(status_of(&s), Some((tr("jam.searchingYoutubeForBackingTracks"), false)));
    }

    #[test]
    fn the_favourites_are_back_once_the_field_is_empty() {
        let mut s = AppState::for_tests();
        s.client.ext.backing_tracks = vec![Default::default(); 2];
        s.client.ext.backing_asked = true;
        s.jam_backing_search = crate::text_field::TextEdit::new("blues");
        assert!(searched(&s));
        s.jam_backing_search = crate::text_field::TextEdit::new(" ");
        assert!(!searched(&s) && status_of(&s).is_none());
    }
}

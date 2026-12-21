use crate::app_config;
use crate::app_state::{AppState, ConfirmAction, DropdownItem};
use crate::i18n::{tr, tr_args, tr_text, tr_upper};
use crate::model_ext::{PracticeLoopItem, ScaleGuideDot};
use crate::theme::{Theme, argb, set_alpha};
use crate::ui::fit_row::{fit_row, narrow_icon};
use crate::ui::side_menu::{tab_strip, with_menu};
use crate::ui::widgets::{
    ButtonLook, dropdown, fill_circle, h_slider, icon_el, rotary_knob_editable, segmented, skinned_button,
    tag_pill_input, toggle_switch,
};
use crate::ui_shared::{self, PRACTICE_BALANCE, PRACTICE_PITCH, PRACTICE_SPEED, PRACTICE_VOLUME};
use rune::{
    Align, Color, Cursor, Drag, El, LineCap, Phase, ScrollSpec, Shape, SurfaceFit, Tx, canvas, col, el, row, spacer,
    text, text_input,
};
use serde_json::json;

fn fmt_mm_ss(sec: f64) -> String {
    let total = sec.max(0.0).floor() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

const CHROMATIC: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// Full 5-section WebView Jam Panel (`jam-panel.html`):
/// Backing Tracks Search, Backing Favourites, Scale Guide, Riff Library, Practice Tool.
pub fn build_jam_page(s: &AppState, theme: &Theme) -> El {
    use crate::app_state::JamSection;
    // The WebView's Jam rail (`.jam-section-btn`): a flat list, the open entry ringed, then a hint.
    let above = !s.is_wide();
    let nav = |sec: JamSection, label: &'static str| {
        let active = s.jam_section == sec;
        let tab = text(label)
            .font(theme.ui_font(12.5, 500.0))
            .color(theme.text())
            .align_y(Align::Center)
            .key(format!("jam/nav/{}", sec.as_usize()))
            .role("tab")
            .focusable(true)
            .h(34.0)
            .px(12.0)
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
                s.jam_section = sec;

                if sec == JamSection::ScaleGuide {
                    s.proto.scale_guide_view_if_changed(&s.client.ext.scale_guide);
                } else if sec == JamSection::RiffLibrary {
                    s.proto.get_riff_library();
                }
            });

        if above { tab } else { tab.w_full() }
    };

    let show_bt = s.client.ext.feature_enabled("jam");
    let show_riffs = s.client.ext.feature_enabled("riffLibrary");
    let show_pt = s.client.ext.feature_enabled("practiceTool");

    let mut tabs = Vec::new();

    if show_bt {
        tabs.extend([
            nav(JamSection::BackingSearch, tr("common.search")),
            nav(JamSection::BackingFavs, tr("common.favourites")),
        ]);
    }

    tabs.push(nav(JamSection::ScaleGuide, tr("common.scales")));

    if show_riffs {
        tabs.push(nav(JamSection::RiffLibrary, tr("jam.riffLibrary")));
    }

    if show_pt {
        tabs.push(nav(JamSection::PracticeTool, tr("common.practiceTool")));
    }

    let eff_sec = match s.jam_section {
        JamSection::BackingSearch if show_bt => JamSection::BackingSearch,
        JamSection::BackingFavs if show_bt => JamSection::BackingFavs,
        JamSection::RiffLibrary if show_riffs => JamSection::RiffLibrary,
        JamSection::PracticeTool if show_pt => JamSection::PracticeTool,
        _ => JamSection::ScaleGuide,
    };

    let mut sidebar = if above {
        col().w_full().px(10.0).py(6.0).gap(6.0).child(tab_strip(
            "jam/tabs",
            format!("jam/nav/{}", eff_sec.as_usize()),
            tabs,
        ))
    } else {
        col()
            .w(244.0)
            .h_full()
            .px(24.0)
            .pr(12.0)
            .pt(24.0)
            .gap(5.0)
            .children(tabs)
    };
    // One hint for the whole rail, as the WebView shows (`.jam-sidebar-hint`).
    let hint = tr("jam.findABackingTrackPin");
    sidebar = sidebar.children((!above).then(|| {
        text(hint)
            .font(theme.ui_font(11.5, 400.0))
            .color(theme.text_secondary())
            .wrap()
            .w_full()
            .mt(12.0)
            .padding(10.0)
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
    }));

    // Minimized YouTube backing player dock chip in Jam sidebar
    if s.backing_player_open
        && s.backing_player_minimized
        && let Some(v) = &s.client.ext.active_backing_track
    {
        sidebar = sidebar.child(
            row()
                .key("jam/dock-chip")
                .w_full()
                .mt(6.0)
                .px(10.0)
                .py(7.0)
                .gap(6.0)
                .center_y()
                .radius(8.0)
                .fill(theme.accent_tint())
                .border(1.0, set_alpha(theme.accent(), 0.55))
                .cursor(Cursor::Pointer)
                .help(tr("jam.restoreMinimizedYoutubeBackingPlayer"))
                .on_press(|s: &mut AppState| {
                    s.backing_player_minimized = false;
                    s.proto.set_app_setting(
                        &mut s.client,
                        app_config::JAM_PLAYER_UI,
                        json!({
                            "x": s.backing_player_pos[0],
                            "y": s.backing_player_pos[1],
                            "minimized": false,
                        }),
                    );
                })
                .child(icon_el(&s.assets, "ui-play", 11.0, theme.accent()))
                .child(
                    text(v.title.as_str())
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.accent())
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                ),
        );
    }

    let main_view = match eff_sec {
        JamSection::BackingSearch => build_backing_tracks_section(s, theme, false),
        JamSection::BackingFavs => build_backing_tracks_section(s, theme, true),
        JamSection::ScaleGuide => build_scale_guide_section(s, theme),
        JamSection::RiffLibrary => build_riff_library_section(s, theme),
        JamSection::PracticeTool => build_practice_tool_section(s, theme),
    };

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(with_menu(theme, above, sidebar, main_view))
}

// ── Section 0 & 1: Backing Tracks Search & Favourites ──────────────────────────

fn open_backing_player(s: &mut AppState, video: crate::model_ext::BackingTrackVideo) {
    s.client.ext.active_backing_track = Some(video);
    s.backing_player_open = true;
    s.backing_player_minimized = false;

    if s.backing_player_pos[0] < 0.0 || s.backing_player_pos[1] < 0.0 {
        s.backing_player_pos = [(s.viewport[0] - 404.0).max(16.0), (s.viewport[1] - 322.0).max(60.0)];
    }
}

fn toggle_backing_favorite(s: &mut AppState, video: &crate::model_ext::BackingTrackVideo) {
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

fn build_backing_tracks_section(s: &AppState, theme: &Theme, favs_only: bool) -> El {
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
                    if is_fav { "ui-heart-filled" } else { "ui-heart" },
                    12.0,
                    if is_fav { theme.preset_favorite() } else { Color::WHITE },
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

/// Global floating & minimizable YouTube Player overlay (`core/ui/ts/jam/player.ts`).
/// Persists across Play / Tones / Jam / Setlist / Settings; hosts a native WebView2 child window
/// over its 16:9 viewport on Windows (or opens in browser via the header link).
pub fn build_youtube_player_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.backing_player_open {
        return el().size(0.0, 0.0);
    }

    let Some(v) = s.client.ext.active_backing_track.clone() else {
        return el().size(0.0, 0.0);
    };
    let is_fav = s.client.ext.backing_favorites.iter().any(|x| x.video_id == v.video_id);
    let vid_open = v.video_id.clone();
    let v_fav = v.clone();

    if s.backing_player_minimized {
        let pill_w = 300.0_f32;
        let pill_h = 46.0_f32;
        let px = (s.viewport[0] - pill_w - 16.0).max(12.0);
        let py = (s.viewport[1] - pill_h - 56.0).max(52.0);
        let thumb = if let Some(im) = s.assets.remote_image(&v.thumbnail_url, 96.0) {
            el().size(44.0, 28.0)
                .radius(4.0)
                .clip_rounded(4.0)
                .child(el().size(44.0, 28.0).pixels_fit(&im, SurfaceFit::Fill))
        } else {
            el().size(44.0, 28.0)
                .radius(4.0)
                .center()
                .fill(theme.accent_tint())
                .child(icon_el(&s.assets, "ui-play", 11.0, theme.accent()))
        };
        return row()
            .key("jam/yt-mini")
            .absolute(px, py)
            .w(pill_w)
            .h(pill_h)
            .px(8.0)
            .gap(8.0)
            .center_y()
            .radius(10.0)
            .fill(theme.modal_bg())
            .border(1.0, theme.accent())
            .shadow(10.0, 24.0, argb(0x88000000))
            .child(thumb)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut AppState| s.backing_player_minimized = false)
                    .child(
                        text(v.title.as_str())
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text())
                            .truncate(),
                    )
                    .child(
                        text(tr("jam.youtubePlayingInBackground"))
                            .font(theme.ui_font(9.0, 500.0))
                            .color(theme.accent()),
                    ),
            )
            .child(
                skinned_button(
                    "jam/yt-exp",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-caret-up"),
                    None,
                    Some(24.0),
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.backing_player_minimized = false;
                    },
                )
                .help(tr("jam.expandPlayer")),
            )
            .child(
                skinned_button(
                    "jam/yt-close-m",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.backing_player_open = false;
                        s.backing_player_minimized = false;
                        s.client.ext.active_backing_track = None;
                    },
                )
                .help(tr("jam.closePlayer")),
            );
    }

    let pw = s.fit_w(380.0);
    let vh = 214.0_f32;
    let hh = 36.0_f32;
    let total_h = hh + vh;
    let def_x = (s.viewport[0] - pw - 18.0).max(12.0);
    let def_y = (s.viewport[1] - total_h - 58.0).max(56.0);
    let x = if s.backing_player_pos[0] >= 0.0 {
        s.backing_player_pos[0].clamp(8.0, (s.viewport[0] - pw - 8.0).max(8.0))
    } else {
        def_x
    };
    let y = if s.backing_player_pos[1] >= 0.0 {
        s.backing_player_pos[1].clamp(48.0, (s.viewport[1] - total_h - 48.0).max(48.0))
    } else {
        def_y
    };

    let drag_header = row()
        .key("jam/yt-drag")
        .w_full()
        .h(hh)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .fill(theme.modal_bg_raised())
        .cursor(Cursor::Grab)
        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
            Phase::Down => {
                let start_x = if s.backing_player_pos[0] >= 0.0 {
                    s.backing_player_pos[0]
                } else {
                    x
                };
                let start_y = if s.backing_player_pos[1] >= 0.0 {
                    s.backing_player_pos[1]
                } else {
                    y
                };
                d.set_data_xy([start_x, start_y]);
                s.backing_player_pos = [start_x, start_y];
            }
            Phase::Move => {
                let [sx, sy] = d.data_xy();
                let nx = (sx + d.dx).clamp(8.0, (s.viewport[0] - pw - 8.0).max(8.0));
                let ny = (sy + d.dy).clamp(48.0, (s.viewport[1] - total_h - 48.0).max(48.0));
                s.backing_player_pos = [nx, ny];
            }
            Phase::Up => {
                s.proto.set_app_setting(
                    &mut s.client,
                    app_config::JAM_PLAYER_UI,
                    json!({
                        "x": s.backing_player_pos[0],
                        "y": s.backing_player_pos[1],
                        "minimized": s.backing_player_minimized,
                    }),
                );
            }
        })
        .child(icon_el(&s.assets, "ui-play", 11.0, theme.accent()))
        .child(
            text(v.title.as_str())
                .font(theme.ui_font(11.0, 600.0))
                .color(theme.text())
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            skinned_button(
                "jam/yt-p-fav",
                theme,
                &s.assets,
                if is_fav { ButtonLook::Active } else { ButtonLook::Tool },
                Some(if is_fav { "ui-heart-filled" } else { "ui-heart" }),
                None,
                Some(24.0),
                24.0,
                10.5,
                false,
                move |s| {
                    toggle_backing_favorite(s, &v_fav);
                },
            )
            .help(if is_fav {
                tr("common.removeFromFavourites")
            } else {
                tr("jam.pinToFavourites")
            }),
        )
        .child(
            skinned_button(
                "jam/yt-p-ext",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-external"),
                None,
                Some(24.0),
                24.0,
                10.5,
                false,
                move |s| {
                    s.proto
                        .open_url(&format!("{}?v={vid_open}", app_config::LINK_YOUTUBE_WATCH));
                },
            )
            .help(tr("jam.openOnYoutubeInBrowser")),
        )
        .child(
            skinned_button(
                "jam/yt-p-min",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-caret"),
                None,
                Some(24.0),
                24.0,
                10.5,
                false,
                |s| {
                    s.backing_player_minimized = true;
                },
            )
            .help(tr("jam.minimizePlayerKeepsAudioPlaying")),
        )
        .child(
            skinned_button(
                "jam/yt-p-close",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-close"),
                None,
                Some(24.0),
                24.0,
                10.5,
                false,
                |s| {
                    s.backing_player_open = false;
                    s.backing_player_minimized = false;
                    s.client.ext.active_backing_track = None;
                },
            )
            .help(tr("jam.closeYoutubePlayer")),
        );

    let vid_fallback = v.video_id.clone();
    let vp_bg = if let Some(im) = s.assets.remote_image(&v.thumbnail_url, 380.0) {
        el().absolute(0.0, 0.0).w(pw).h(vh).pixels_fit(&im, SurfaceFit::Fill)
    } else {
        el().absolute(0.0, 0.0).w(pw).h(vh).fill(argb(0xFF0A0B0E))
    };

    let viewport_slot = el()
        .key("jam/yt-viewport")
        .w(pw)
        .h(vh)
        .clip_rounded(0.0)
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            s.backing_player_viewport = Some(r);
            tx.live_only();
        })
        .child(vp_bg)
        .child(el().absolute(0.0, 0.0).w(pw).h(vh).fill(argb(0x990A0B0E)))
        .child(
            col()
                .absolute(0.0, 0.0)
                .w(pw)
                .h(vh)
                .center()
                .gap(8.0)
                .child(
                    text(tr("jam.youtubeBackingTrackPlayer"))
                        .font(theme.ui_font(12.0, 600.0))
                        .color(Color::WHITE),
                )
                .child(
                    text(v.channel.as_str())
                        .font(theme.ui_font(10.5, 500.0))
                        .color(argb(0xCCFFFFFF)),
                )
                .child(skinned_button(
                    "jam/yt-p-open-fb",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-external"),
                    Some(tr("jam.openOnYoutube")),
                    None,
                    28.0,
                    10.5,
                    false,
                    move |s| {
                        s.proto
                            .open_url(&format!("{}?v={vid_fallback}", app_config::LINK_YOUTUBE_WATCH));
                    },
                )),
        );

    col()
        .key("jam/yt-floating")
        .absolute(x, y)
        .w(pw)
        .h(total_h)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.border_medium())
        .shadow(14.0, 32.0, argb(0x99000000))
        .child(drag_header)
        .child(el().w_full().h(1.0).fill(theme.border()))
        .child(viewport_slot)
}

// ── Section 2: Scale Guide (Interactive Fretboard + Chord Wheel) ───────────────

fn build_scale_guide_section(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let scale_mode = sg.mode == "scale";
    let chord_mode = sg.mode == "chord";
    let arp_mode = sg.mode == "arpeggio";
    // Chords and Arpeggios take one chord on a root, or a progression in a key (as the WebView).
    let single_chord = !scale_mode && sg.progression.is_empty();
    let label = |t: &str| {
        text(t.to_uppercase())
            .font(theme.ui_font(9.5, 700.0).tracking(0.9))
            .color(theme.text_muted())
    };

    // Scales / Chords / Arpeggios: large underlined tabs (the WebView's `.sg-tab`).
    let mode_tab = |id: &'static str, lbl: &'static str| {
        let on = sg.mode == id;
        col()
            .key(format!("sg/m/{id}"))
            .role("tab")
            .focusable(true)
            .gap(7.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.client.ext.scale_guide.mode = id.to_string();
                s.client.ext.scale_guide.progression_step = 0;
                s.client.ext.scale_guide.progression_anchor_step = 0;

                if matches!(id, "arpeggio" | "chord") && s.client.ext.scale_guide.position == 0 {
                    s.client.ext.scale_guide.position = 1;
                    s.client.ext.scale_guide.view_position = 1;
                }

                sg_commit(s);
            })
            .child(text(lbl).font(theme.ui_font(15.0, 700.0).tracking(1.0)).color(if on {
                theme.text()
            } else {
                theme.text_muted()
            }))
            .child(
                el().w_full()
                    .h(2.0)
                    .radius(1.0)
                    .fill(if on { theme.accent() } else { Color::TRANSPARENT }),
            )
    };

    // Key (Root for a single chord) — the 12 keys as one dropdown.
    let keys = sg.keys.clone();
    let key_dd = dropdown(
        "sg/key",
        s,
        theme,
        &sg.key,
        Some(88.0),
        32.0,
        sg.keys
            .iter()
            .map(|k| DropdownItem::new(k.clone(), *k == sg.key))
            .collect(),
        move |s, i| {
            if let Some(k) = keys.get(i) {
                s.client.ext.scale_guide.key = k.clone();
                sg_commit(s);
            }
        },
    );

    // A catalog list as a dropdown that sets one field of the guide.
    let catalog_dd = |key: &str, list: Vec<(String, String)>, cur: &str, w: f32, set: fn(&mut AppState, String)| {
        let cur_lbl = list
            .iter()
            .find(|(id, _)| id == cur)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| cur.to_string());
        let items = list
            .iter()
            .map(|(id, n)| DropdownItem::new(n.clone(), id == cur))
            .collect();
        dropdown(key, s, theme, &cur_lbl, Some(w), 32.0, items, move |s, i| {
            if let Some((id, _)) = list.get(i) {
                set(s, id.clone());
                sg_commit(s);
            }
        })
    };

    // The page's width, as the fretboard measured it: rows that would not fit split in two
    // (a wrapping row does not wrap inside the page's scroll view).
    let avail = s.dynamic_widths.get("sg_neck").copied().unwrap_or(1000.0);
    let mut bar = row().w_full().center_y().gap(10.0).flex_wrap();
    bar = bar
        .child(label(if single_chord {
            tr("common.root")
        } else {
            tr("common.key")
        }))
        .child(key_dd);

    if scale_mode {
        let scales: Vec<(String, String)> = sg.scales.clone();
        let cur_lbl = scales
            .iter()
            .find(|(id, _)| id == &sg.scale)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| sg.scale.clone());
        // Which of `groups` a scale is in, by the engine's name for it.
        let scale_group = |name: &str| -> usize {
            let l = name.to_lowercase();

            if l.contains("arpeggio") {
                5
            } else if l.contains("pentatonic") || l.contains("blues") {
                1
            } else if l.contains("ionian")
                || l.contains("dorian")
                || l.contains("phrygian")
                || l.contains("lydian")
                || l.contains("mixolydian")
                || l.contains("aeolian")
                || l.contains("locrian")
            {
                2
            } else if l.contains("harmonic") || l.contains("melodic") {
                3
            } else if l == "major" || l == "natural minor" || l == "minor" {
                0
            } else {
                4
            }
        };
        let groups = [
            tr("jam.common"),
            tr("jam.pentatonicBlues"),
            tr("jam.modes"),
            tr("jam.harmonicMelodic"),
            tr("jam.otherScales"),
            tr("common.arpeggios"),
        ];
        let mut items: Vec<DropdownItem> = Vec::new();
        let mut idx_to_id: Vec<Option<String>> = Vec::new();

        for (i, g) in groups.into_iter().enumerate() {
            let members: Vec<&(String, String)> = scales.iter().filter(|(_, n)| scale_group(n) == i).collect();

            if members.is_empty() {
                continue;
            }

            items.push(DropdownItem::header(g));
            idx_to_id.push(None);

            for (id, n) in members {
                items.push(DropdownItem::new(n.clone(), id == &sg.scale));
                idx_to_id.push(Some(id.clone()));
            }
        }

        bar = bar.child(
            row()
                .gap(10.0)
                .center_y()
                .child(label(tr("common.scale")))
                .child(dropdown(
                    "sg/scale",
                    s,
                    theme,
                    &cur_lbl,
                    Some(244.0),
                    32.0,
                    items,
                    move |s, i| {
                        if let Some(Some(id)) = idx_to_id.get(i) {
                            s.client.ext.scale_guide.scale = id.clone();
                            sg_commit(s);
                        }
                    },
                )),
        );
    } else {
        let mut progs: Vec<(String, String)> = sg.progressions.clone();

        if !progs.iter().any(|(id, _)| id.is_empty()) {
            progs.insert(0, (String::new(), tr("scaleGuide.oneChord").to_string()));
        }

        for (uid, uname, _) in &sg.user_progressions {
            progs.push((format!("u:{uid}"), format!("★ {uname}")));
        }

        bar = bar
            .child(label(tr("common.play")))
            .child(catalog_dd("sg/progression", progs, &sg.progression, 220.0, |s, id| {
                s.client.ext.scale_guide.progression = id;
                s.client.ext.scale_guide.progression_step = 0;
                s.client.ext.scale_guide.progression_anchor_step = 0;
            }))
            .child(skinned_button(
                "sg/custom-prog-btn",
                theme,
                &s.assets,
                if s.sg_custom_prog_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some("ui-plus"),
                Some(tr("common.custom")),
                None,
                32.0,
                10.5,
                false,
                |s| {
                    s.sg_custom_prog_open = !s.sg_custom_prog_open;
                },
            ));

        if single_chord {
            bar = bar.child(label(tr("common.chord"))).child(catalog_dd(
                "sg/chord",
                sg.chords.clone(),
                &sg.chord,
                200.0,
                |s, id| {
                    s.client.ext.scale_guide.chord = id;
                },
            ));
        }
    }

    let arp_own_row = arp_mode && avail < 1000.0;
    let mut arp_bar = row().w_full().center_y().gap(10.0).flex_wrap();

    if arp_mode {
        let styles = ["sweep", "two", "box"];
        arp_bar = arp_bar.child(label(tr("common.style"))).child(segmented(
            "sg/arp",
            theme,
            &[
                tr("common.sweep").to_string(),
                "2 per string".to_string(),
                tr("common.box").to_string(),
            ],
            styles.iter().position(|x| *x == sg.arpeggio_style),
            32.0,
            move |s, i| {
                s.client.ext.scale_guide.arpeggio_style = styles[i].to_string();
                sg_commit(s);
            },
        ));

        if sg.arpeggio_style != "box" && !sg.arpeggio_string_choices.is_empty() {
            let choices = sg.arpeggio_string_choices.clone();
            arp_bar = arp_bar.child(label(tr("common.strings"))).child(segmented(
                "sg/as",
                theme,
                &choices.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
                choices.iter().position(|c| *c == sg.arpeggio_strings),
                32.0,
                move |s, i| {
                    s.client.ext.scale_guide.arpeggio_strings = choices[i];
                    sg_commit(s);
                },
            ));
        }

        if !arp_own_row {
            bar = bar.child(arp_bar);
            arp_bar = row();
        }
    }

    // A progression's chords, the current one lit, with back / forward / restart.
    let steps_row = if !sg.progression_chords.is_empty() {
        let count = sg.progression_chords.len() as i32;
        let mut r = row().w_full().center_y().gap(5.0).flex_wrap();

        for (idx, ch) in sg.progression_chords.iter().enumerate() {
            let active = sg.progression_step == idx as i32;
            r = r.child(skinned_button(
                &format!("sg/pr-s/{idx}"),
                theme,
                &s.assets,
                if active { ButtonLook::Primary } else { ButtonLook::Edged },
                None,
                Some(ch.as_str()),
                None,
                26.0,
                9.5,
                false,
                move |s| {
                    s.client.ext.scale_guide.progression_step = idx as i32;
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            ));
        }

        r.child(el().w(6.0))
            .child(skinned_button(
                "sg/pr-prev",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-prev"),
                None,
                Some(28.0),
                26.0,
                10.0,
                false,
                move |s| {
                    s.client.ext.scale_guide.progression_step =
                        (s.client.ext.scale_guide.progression_step - 1).rem_euclid(count);
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            ))
            .child(skinned_button(
                "sg/pr-next",
                theme,
                &s.assets,
                ButtonLook::Edged,
                Some("ui-next"),
                None,
                Some(28.0),
                26.0,
                10.0,
                false,
                move |s| {
                    s.client.ext.scale_guide.progression_step = (s.client.ext.scale_guide.progression_step + 1) % count;
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            ))
            .child(skinned_button(
                "sg/pr-first",
                theme,
                &s.assets,
                ButtonLook::Edged,
                None,
                Some("↺"),
                Some(28.0),
                26.0,
                10.0,
                false,
                |s| {
                    s.client.ext.scale_guide.progression_step = 0;
                    s.proto.scale_guide_view(&s.client.ext.scale_guide);
                },
            ))
    } else {
        el()
    };

    // Position (Shape for chords): All and each one the engine found, with CAGED / start interval hints.
    let pos_count = sg.position_titles.len();
    let mut pos_labels = vec![tr("common.all").to_string()];
    pos_labels.extend((1..=pos_count).map(|i| {
        match sg
            .position_hints
            .get(i - 1)
            .map(|h| h.as_str())
            .filter(|h| !h.is_empty())
        {
            Some(h) => format!("{i} {h}"),
            None => i.to_string(),
        }
    }));
    let pos_seg = segmented(
        "sg/pos",
        theme,
        &pos_labels,
        Some(sg.view_position.clamp(0, pos_count as i32) as usize),
        32.0,
        |s, i| {
            s.client.ext.scale_guide.progression_anchor_step = s.client.ext.scale_guide.progression_step;
            s.client.ext.scale_guide.position = i as i32;
            s.client.ext.scale_guide.view_position = i as i32;
            sg_commit(s);
        },
    );
    let mut dot_ids: Vec<&'static str> = vec!["notes", "intervals", "degrees"];
    let mut dot_lbls: Vec<String> = vec![
        tr("common.notes").into(),
        tr("common.intervals").into(),
        tr("common.degrees").into(),
    ];

    if arp_mode {
        dot_ids.extend(["order", "fingers"]);
        dot_lbls.extend([tr("common.order").to_string(), tr("common.fingers").to_string()]);
    }

    let dots_active = dot_ids.iter().position(|d| *d == sg.dots_mode).or(Some(0));
    let ids_c = dot_ids.clone();
    let dots_seg = segmented("sg/d", theme, &dot_lbls, dots_active, 32.0, move |s, i| {
        s.client.ext.scale_guide.dots_mode = ids_c[i].to_string();
        s.proto.save_scale_guide_settings(&mut s.client);
    });
    let labelled = |name: &str, choices: El| row().center_y().gap(10.0).child(label(name)).child(choices);
    let neck_bar = row()
        .w_full()
        .center_y()
        .gap(10.0)
        .flex_wrap()
        .child(labelled(
            if chord_mode {
                tr("common.shape")
            } else {
                tr("common.position")
            },
            pos_seg,
        ))
        .child(spacer())
        .child(labelled(tr("common.dots"), dots_seg));

    // Instrument setup (tuning, capo, hand) behind one button, as the WebView's `sg-setup`.
    let tuning_name = sg
        .tunings
        .iter()
        .find(|(id, _)| *id == sg.tuning)
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| sg.tuning.clone());
    let setup_lbl = if sg.capo > 0 {
        tr_args("jam.capo", &[("tuningName", &tuning_name), ("capo", &sg.capo)])
    } else {
        tuning_name
    };
    let setup_btn = row()
        .key("sg/setup")
        .role("button")
        .focusable(true)
        .h(34.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(7.0)
        .fill(theme.input())
        .border(
            1.0,
            if s.sg_setup_open {
                theme.accent()
            } else {
                theme.border()
            },
        )
        .hover_border(theme.accent())
        .cursor(Cursor::Pointer)
        .help(tr("jam.instrumentTuningCapoAndHand"))
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            s.anchor_rects.insert("sg/setup".to_string(), r);
            tx.live_only();
        })
        .on_press(|s: &mut AppState| s.sg_setup_open = !s.sg_setup_open)
        .child(icon_el(&s.assets, "guitar", 15.0, theme.text_secondary()))
        .child(text(setup_lbl).font(theme.ui_font(12.5, 600.0)).color(theme.text()))
        .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted()));

    let heard = &s.client.ext.tuner;
    let live_lbl = if sg.listen_enabled && heard.detected {
        if !heard.heard_chord.is_empty() {
            heard.heard_chord.clone()
        } else {
            format!("{}{}", heard.note_name, heard.octave)
        }
    } else {
        String::new()
    };
    let tabs = row()
        .center_y()
        .gap(22.0)
        .child(mode_tab("scale", tr_upper("common.scales")))
        .child(mode_tab("chord", tr_upper("common.chords")))
        .child(mode_tab("arpeggio", tr_upper("common.arpeggios")))
        .child(if live_lbl.is_empty() {
            el()
        } else {
            el().px(8.0)
                .py(3.0)
                .radius(10.0)
                .fill(set_alpha(theme.success(), 0.18))
                .child(
                    text(tr_args("jam.hearing", &[("liveLbl", &live_lbl)]))
                        .font(theme.ui_font(10.5, 700.0))
                        .color(theme.success()),
                )
        });
    let actions = || {
        let play_btn_lbl = if sg.play_busy() {
            tr_upper("common.stop").to_string()
        } else if chord_mode && single_chord && !sg.key.is_empty() {
            format!("{} {}", tr("common.play"), sg.key)
        } else {
            tr("common.playCaps").to_string()
        };
        // One Play/Stop control, as the WebView's: a press while it sounds (or was just asked
        // for) stops it, so two quick presses never start overlapping runs.
        row()
            .center_y()
            .justify_end()
            .gap(10.0)
            .child(skinned_button(
                "sg/play",
                theme,
                &s.assets,
                if sg.play_busy() {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some(if sg.play_busy() { "ui-stop" } else { "ui-play" }),
                Some(play_btn_lbl.as_str()),
                None,
                32.0,
                10.0,
                false,
                |s| {
                    if s.client.ext.scale_guide.play_busy() {
                        s.client.ext.scale_guide.play_requested_at = None;
                        s.proto.stop_scale_guide();
                    } else {
                        s.client.ext.scale_guide.play_requested_at = Some(std::time::Instant::now());
                        s.proto.scale_guide_play(&s.client.ext.scale_guide);
                    }
                },
            ))
            .child(h_slider("sg/vol", theme, 72.0, sg.play_volume as f32, 0.75, |s, n| {
                let vol = (n as f64).clamp(0.0, 1.0);
                s.client.ext.scale_guide.play_volume = vol;
                s.proto.scale_guide_set_volume(vol);
                s.proto.save_scale_guide_settings(&mut s.client);
            }))
            .child(skinned_button(
                "sg/listen",
                theme,
                &s.assets,
                if sg.listen_enabled {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                Some("ui-tuner"),
                Some(tr("jam.listen")),
                None,
                32.0,
                11.0,
                false,
                |s| {
                    // AppState::sync_scale_guide_listen sends it, only while the guide is on screen.
                    s.client.ext.scale_guide.listen_enabled = !s.client.ext.scale_guide.listen_enabled;
                },
            ))
            .child(setup_btn)
    };
    // Tabs and actions share a line when they fit, else the actions go under the tabs.
    let header = if avail >= 880.0 {
        row().w_full().center_y().child(tabs).child(spacer()).child(actions())
    } else {
        col()
            .w_full()
            .gap(10.0)
            .child(tabs)
            .child(fit_row(s, "sg/actions", actions))
    };

    // Compute fretboard dots (use live engine `sg.dots` if present, otherwise instant local music theory calculation!)
    let dots = if !sg.dots.is_empty() {
        sg.dots.clone()
    } else {
        compute_local_scale_dots(&sg.key, &sg.scale, &sg.mode, &sg.chord)
    };

    // Interactive Vector Fretboard (`#sg-neck`, N strings x 22 frets, Capo bar, Live Heard Glow, Responsive width!)
    let lh = sg.left_handed;
    let num_strings = sg.string_labels.len().clamp(4, 8);
    // Fitted to a phone the dots are too small to read: the neck keeps this width and scrolls.
    let neck_w = s.dynamic_widths.get("sg_neck").copied().unwrap_or(920.0).max(680.0);
    let neck_h = 224.0_f32;
    let pad_l = 40.0_f32;
    let pad_r = 16.0_f32;
    let pad_y = 20.0_f32;
    let pad_bottom = 32.0_f32;
    // The engine's neck length (`view.frets`, 24 by default), as the WebView draws it.
    let frets = sg.neck_frets.clamp(12, 30) as usize;
    let fret_w = (neck_w - pad_l - pad_r) / frets as f32;
    let str_gap = (neck_h - pad_y - pad_bottom) / (num_strings - 1).max(1) as f32;
    let strings_bottom = pad_y + (num_strings - 1) as f32 * str_gap;
    let strings_mid = pad_y + ((num_strings - 1) as f32 * 0.5) * str_gap;
    let fx = |v: f32| if lh { neck_w - v } else { v };
    let heard = &s.client.ext.tuner;

    let mut sh = Shape::new().view_box(neck_w, neck_h);
    // Fretboard nut
    let nut_x = fx(pad_l);
    sh = sh.line(
        [nut_x, pad_y - 4.0],
        [nut_x, strings_bottom + 4.0],
        5.0,
        LineCap::Butt,
        set_alpha(theme.text(), 0.72),
    );

    // Fret wires & inlays (up to fret 22)
    for f in 1..=frets {
        let raw_x = pad_l + f as f32 * fret_w;
        let x = fx(raw_x);
        let mid_x = fx(raw_x - fret_w * 0.5);
        sh = sh.line(
            [x, pad_y],
            [x, strings_bottom],
            1.2,
            LineCap::Butt,
            set_alpha(theme.text(), 0.24),
        );

        if matches!(f % 12, 3 | 5 | 7 | 9) && f != 12 && f != 24 {
            sh = fill_circle(sh, [mid_x, strings_mid], 4.8, set_alpha(theme.text(), 0.14));
        } else if f % 12 == 0 {
            sh = fill_circle(sh, [mid_x, pad_y + str_gap * 1.5], 4.6, set_alpha(theme.text(), 0.18));
            sh = fill_circle(
                sh,
                [mid_x, strings_bottom - str_gap * 1.5],
                4.6,
                set_alpha(theme.text(), 0.18),
            );
        }
    }

    // Capo bar visual indicator
    if sg.capo > 0 && (sg.capo as usize) <= frets {
        let cx = fx(pad_l + (sg.capo as f32 - 0.5) * fret_w);
        sh = sh.line(
            [cx, pad_y - 8.0],
            [cx, strings_bottom + 8.0],
            7.0,
            LineCap::Round,
            set_alpha(theme.accent(), 0.75),
        );
    }

    // Strings
    for vis_row in 0..num_strings {
        let y = pad_y + vis_row as f32 * str_gap;
        let thick = 1.0 + vis_row as f32 * 0.4;
        sh = sh.line(
            [fx(pad_l), y],
            [fx(neck_w - pad_r), y],
            thick,
            LineCap::Butt,
            set_alpha(theme.text_secondary(), 0.55),
        );
    }

    // Arpeggio sweep-path connector lines under the dots (matching WebView's `sg-run-path` in neck.ts).
    if arp_mode && sg.view_position > 0 {
        let note_xy = |string: i32, fret: i32| -> Option<[f32; 2]> {
            if fret < 0 || fret as usize > frets || string < 0 || string as usize >= num_strings {
                return None;
            }

            let raw_x = if fret == 0 {
                pad_l - 13.0
            } else {
                pad_l + (fret as f32 - 0.5) * fret_w
            };
            let vis_row = (num_strings - 1).saturating_sub(string as usize);
            Some([fx(raw_x), pad_y + vis_row as f32 * str_gap])
        };

        let path_pts: Vec<[f32; 2]> = if let Some(run) = &sg.run {
            run.notes.iter().filter_map(|n| note_xy(n.string, n.fret)).collect()
        } else {
            let mut ordered: Vec<&ScaleGuideDot> = dots.iter().filter(|d| d.in_position && d.order > 0).collect();
            ordered.sort_by_key(|d| d.order);
            ordered.into_iter().filter_map(|d| note_xy(d.string, d.fret)).collect()
        };

        if path_pts.len() >= 2 {
            sh = sh.stroke(path_pts, 2.6, set_alpha(theme.accent(), 0.85));
        }
    }

    let mut fretboard = el().w(neck_w).h(neck_h).child(canvas(sh).w_full().h(neck_h));

    // String labels (left in right-handed, right in left-handed)
    for (st, lbl) in sg.string_labels.iter().take(num_strings).enumerate() {
        let vis_row = (num_strings - 1).saturating_sub(st);
        let y = pad_y + vis_row as f32 * str_gap - 8.0;
        let lx = if lh { neck_w - 20.0 } else { 8.0 };
        fretboard = fretboard.child(
            text(lbl.as_str())
                .font(theme.ui_font(10.0, 700.0))
                .color(theme.text_muted())
                .absolute(lx, y),
        );
    }

    // Fret numbers along bottom
    for f in [0usize, 3, 5, 7, 9, 12, 15, 17, 19, 21, 24]
        .into_iter()
        .filter(|f| *f <= frets)
    {
        let raw_x = if f == 0 {
            pad_l - 14.0
        } else {
            pad_l + (f as f32 - 0.5) * fret_w
        };
        let x = fx(raw_x) - 5.0;
        fretboard = fretboard.child(
            text(format!("{f}"))
                .font(theme.ui_font(9.0, 600.0))
                .color(theme.text_muted())
                .absolute(x, strings_bottom + 16.0),
        );
    }

    // Clickable Note Dots on Fretboard (with live heard-note glow highlight across all matching notes!)
    let dot_d = (fret_w * 0.62).clamp(16.0, 22.0);
    let heard_live = crate::ui::scale_guide::active_heard_note(s);
    let heard_note_pc = heard_live.as_ref().map(|(pc, _, _)| *pc);
    let heard_note_midi = heard_live.as_ref().map(|(_, m, _)| *m);

    for d in &dots {
        if d.fret < 0 || d.fret as usize > frets || d.string < 0 || d.string as usize >= num_strings {
            continue;
        }

        let raw_x = if d.fret == 0 {
            pad_l - 13.0
        } else {
            pad_l + (d.fret as f32 - 0.5) * fret_w
        };
        let x = fx(raw_x);
        let vis_row = (num_strings - 1).saturating_sub(d.string as usize);
        let y = pad_y + vis_row as f32 * str_gap;
        let pc_match = heard_note_pc.is_some_and(|hpc| (d.midi.rem_euclid(12) as usize) == hpc);
        let is_heard_live = pc_match && (sg.listen_all_positions || sg.view_position == 0 || d.in_position);
        let is_heard_exact = is_heard_live && heard_note_midi == Some(d.midi);
        // The note Play is sounding now (scaleGuidePlayback), as the WebView's sg-dot-playing.
        let is_playing_note = sg.note_sounding(d.string, d.fret);
        // Outside the chosen position: dimmed, as the web UI's sg-dot-dim.
        // Non-root in-position dots match WebView's hollow dark circles ringed with theme text color.
        let dim = sg.view_position > 0 && !d.in_position && !is_playing_note && !is_heard_live;
        let fill = if dim {
            set_alpha(theme.text_muted(), 0.22)
        } else if is_playing_note {
            Color::WHITE
        } else if is_heard_live {
            theme.success()
        } else if d.is_root {
            theme.accent()
        } else {
            theme.bg()
        };
        let label_col = if dim {
            set_alpha(theme.text_muted(), 0.72)
        } else if is_playing_note || is_heard_live {
            argb(0xFF12141A)
        } else if d.is_root {
            theme.on_accent()
        } else {
            theme.text()
        };
        let order_s = if d.order > 0 {
            format!("{}", d.order)
        } else {
            d.degree.clone()
        };
        let finger_s = if d.finger > 0 {
            format!("{}", d.finger)
        } else {
            d.note.clone()
        };

        let label = match sg.dots_mode.as_str() {
            "intervals" if !d.interval.is_empty() => d.interval.as_str(),
            "degrees" if !d.degree.is_empty() => d.degree.as_str(),
            "order" => order_s.as_str(),
            "fingers" => finger_s.as_str(),
            _ => d.note.as_str(),
        };

        let midi = d.midi;
        let vol = sg.play_volume;
        fretboard = fretboard.child(
            text(label)
                .font(theme.ui_font(if dot_d < 18.0 { 7.5 } else { 8.5 }, 800.0))
                .color(label_col)
                .key(format!("sg/dot/{}/{}", d.string, d.fret))
                .absolute(x - dot_d * 0.5, y - dot_d * 0.5)
                .size(dot_d, dot_d)
                .radius(dot_d * 0.5)
                .align(Align::Center)
                .align_y(Align::Center)
                .fill(fill)
                .border(
                    if dim {
                        0.0
                    } else if is_playing_note || is_heard_exact {
                        2.8
                    } else if is_heard_live {
                        2.0
                    } else if d.is_root {
                        1.4
                    } else {
                        1.6
                    },
                    if is_playing_note {
                        theme.accent()
                    } else if is_heard_exact || d.is_root {
                        set_alpha(Color::WHITE, 0.85)
                    } else {
                        set_alpha(theme.text(), 0.82)
                    },
                )
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.proto.scale_guide_play_note(midi, vol);
                }),
        );
    }

    let fretboard = row()
        .key("sg/neck")
        .w_full()
        .min_w(0.0)
        .h(neck_h)
        .radius(10.0)
        .fill(theme.input())
        .border(1.0, theme.border())
        .scroll_x()
        .scroll_x_wheel(true)
        .scroll_edge_fade(16.0)
        .on_layout_tx(|s: &mut AppState, r, tx| {
            if (s.dynamic_widths.get("sg_neck").copied().unwrap_or(0.0) - r[2]).abs() > 1.0 {
                s.dynamic_widths.insert("sg_neck".to_string(), r[2]);
            } else {
                tx.live_only();
            }
        })
        .child(fretboard);

    // Mini Chord Box Diagram (shown when `sg.current_chord_frets` is populated in Chord / Progression mode)
    let chord_box_el = if sg.current_chord_frets.len() >= 2 {
        // As the web UI's chordBox.ts: low string on the left (right for a left-handed player), from
        // the nut (above the capo) when the shape fits in the box, else from its lowest fret, x for
        // a muted string and o for an open one (at or below the capo).
        let frets = &sg.current_chord_frets;
        let nstr = frets.len();
        let capo = sg.capo.max(0);
        let fretted: Vec<i32> = frets.iter().copied().filter(|&f| f > capo).collect();
        let highest = fretted.iter().copied().max().unwrap_or(capo + 1);
        let base_f = if highest - capo <= 4 {
            capo + 1
        } else {
            fretted.iter().copied().min().unwrap_or(capo + 1)
        };
        let rows = (highest - base_f + 1).max(4);
        let cb_w = 104.0_f32;
        let cb_h = 92.0_f32;
        let mut csh = Shape::new().view_box(cb_w, cb_h);
        let x0 = 16.0_f32;
        let y0 = 18.0_f32;
        let gw = cb_w - 28.0;
        let gh = cb_h - 28.0;
        let sx = gw / (nstr - 1) as f32;
        let fy = gh / rows as f32;
        let at_nut = base_f == capo + 1;
        let string_x = |si: usize| x0 + (if sg.left_handed { nstr - 1 - si } else { si }) as f32 * sx;

        for si in 0..nstr {
            let x = string_x(si);
            csh = csh.line([x, y0], [x, y0 + gh], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.4));
        }

        for fi in 0..=rows {
            let y = y0 + fi as f32 * fy;
            let nut = fi == 0 && at_nut;
            csh = csh.line(
                [x0, y],
                [x0 + gw, y],
                if nut { 3.0 } else { 1.0 },
                LineCap::Butt,
                set_alpha(theme.text(), if nut { 0.8 } else { 0.3 }),
            );
        }

        for (si, &fr) in frets.iter().enumerate() {
            let x = string_x(si);

            if fr < 0 {
                let (c, r) = ([x, y0 - 8.0], 3.0_f32);
                let col = set_alpha(theme.text(), 0.7);
                csh = csh.line([c[0] - r, c[1] - r], [c[0] + r, c[1] + r], 1.4, LineCap::Round, col);
                csh = csh.line([c[0] - r, c[1] + r], [c[0] + r, c[1] - r], 1.4, LineCap::Round, col);
            } else if fr <= capo {
                csh = fill_circle(csh, [x, y0 - 8.0], 3.5, theme.info_col());
            } else {
                let y = y0 + ((fr - base_f) as f32 + 0.5) * fy;
                csh = fill_circle(csh, [x, y], (fy * 0.4).min(5.0), theme.accent());
            }
        }

        let base_f = if at_nut { 1 } else { base_f };
        col()
            .padding(6.0)
            .gap(2.0)
            .items_center()
            .radius(8.0)
            .fill(theme.input())
            .border(1.0, theme.border())
            .child(
                text(if base_f > 1 {
                    tr_args("jam.chordFr", &[("fret", &base_f)])
                } else {
                    tr("jam.chordBox").to_string()
                })
                .font(theme.ui_font(8.0, 700.0))
                .color(theme.text_muted()),
            )
            .child(canvas(csh).size(cb_w, cb_h))
    } else {
        el()
    };

    // 12-spoke Chromatic Live Chord Wheel (`chordWheel.ts`)
    let wheel_sz = 92.0_f32;
    let wcx = wheel_sz * 0.5;
    let wcy = wheel_sz * 0.5;
    let root_pc = sg.key_pitch_class() as usize;
    let mut wsh = Shape::new().view_box(wheel_sz, wheel_sz);
    wsh = fill_circle(wsh, [wcx, wcy], 18.0, set_alpha(theme.text(), 0.06));
    let total_e: f32 = sg.live_chroma.iter().sum::<f32>().max(0.001);

    for i in 0..12usize {
        let pc = (root_pc + i) % 12;
        let ang = (i as f32 / 12.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let share = (sg.live_chroma[pc] / total_e).clamp(0.0, 1.0);
        let len = 18.0 + (share / 0.30).clamp(0.0, 1.0) * 22.0;
        let col = if i == 0 {
            theme.accent()
        } else if share > 0.10 {
            theme.warning()
        } else {
            set_alpha(theme.text_muted(), 0.35)
        };
        wsh = wsh.line(
            [wcx + ang.cos() * 18.0, wcy + ang.sin() * 18.0],
            [wcx + ang.cos() * len, wcy + ang.sin() * len],
            if share > 0.08 { 2.8 } else { 1.4 },
            LineCap::Round,
            col,
        );
    }

    let chord_wheel = el()
        .size(wheel_sz, wheel_sz)
        .center()
        .child(canvas(wsh).size(wheel_sz, wheel_sz))
        .child(
            text(sg.key.as_str())
                .font(theme.ui_font(11.0, 800.0))
                .color(theme.accent()),
        );

    // Summary card, as the WebView's `sg-summary`: the root in a large badge, what is shown and
    // its tones, then its steps / chords / formula, then a quick reference.
    let root_name = sg.scale_notes.first().cloned().unwrap_or_else(|| sg.key.clone());
    let kind_lbl = if arp_mode {
        tr("common.arpeggio")
    } else if chord_mode {
        tr("common.chord")
    } else {
        tr("common.scale")
    };
    let shown_name = if !sg.summary_name.is_empty() {
        sg.summary_name.clone()
    } else {
        let (catalog, raw) = if scale_mode {
            (&sg.scales, &sg.scale)
        } else {
            (&sg.chords, &sg.chord)
        };
        catalog
            .iter()
            .find(|(id, _)| id == raw)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| raw.clone())
    };
    // A scale reads up to its octave; a chord is just its tones.
    let mut tone_names = sg.scale_notes.clone();

    if scale_mode && !tone_names.is_empty() {
        tone_names.push(root_name.clone());
    }

    let info_lbl = if !scale_mode {
        tr("common.formula")
    } else if !sg.diatonic_details.is_empty() {
        tr("common.chords")
    } else {
        tr("common.steps")
    };
    let mut info = row().w_full().gap(6.0).flex_wrap();

    if !scale_mode {
        for (i, n) in sg.scale_notes.iter().enumerate() {
            let iv = sg.tone_intervals.get(i).cloned().unwrap_or_default();
            info = info.child(
                row()
                    .px(8.0)
                    .h(24.0)
                    .gap(5.0)
                    .center_y()
                    .radius(12.0)
                    .fill(if i == 0 { theme.accent_tint() } else { theme.input() })
                    .border(1.0, if i == 0 { theme.accent() } else { theme.border() })
                    .child(text(iv).font(theme.ui_font(10.0, 800.0)).color(theme.text()))
                    .child(
                        text(n.as_str())
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.text_secondary()),
                    ),
            );
        }
    } else if !sg.diatonic_details.is_empty() {
        // Each of the scale's chords opens in Chords.
        for (idx, (cname, numeral, quality, root_pc)) in sg.diatonic_details.iter().enumerate() {
            let q_c = quality.clone();
            let pc = *root_pc;
            info = info.child(
                row()
                    .key(format!("sg/dia/{idx}"))
                    .role("button")
                    .focusable(true)
                    .px(10.0)
                    .h(26.0)
                    .center_y()
                    .radius(13.0)
                    .fill(if idx == 0 { theme.accent_tint() } else { theme.input() })
                    .border(1.0, if idx == 0 { theme.accent() } else { theme.border() })
                    .hover_border(theme.accent())
                    .cursor(Cursor::Pointer)
                    .help(tr_args("scaleGuide.openInChords", &[("numeral", &numeral)]))
                    .on_press(move |s: &mut AppState| {
                        let g = &mut s.client.ext.scale_guide;
                        g.mode = "chord".to_string();
                        g.set_key_pitch_class(pc);
                        g.chord = q_c.clone();
                        g.progression.clear();
                        sg_commit(s);
                    })
                    .child(
                        text(cname.as_str())
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text()),
                    ),
            );
        }
    } else {
        info = info.child(
            text(sg.steps.as_str())
                .font(theme.ui_font(15.0, 600.0).tracking(2.0))
                .color(theme.text()),
        );
    }

    let reference = if arp_mode {
        if !sg.arpeggio_advice.is_empty() {
            sg.arpeggio_advice.clone()
        } else {
            sg.summary_text.clone()
        }
    } else if chord_mode {
        if !sg.progression.is_empty() {
            tr_args(
                "jam.nextStepThroughEachChord",
                &[("progressionNext", &sg.progression_next)],
            )
        } else if sg.view_position > 0 {
            tr("jam.numbersAreFingersIsA").to_string()
        } else {
            tr("scaleGuide.pickAShapeToSeeOne").to_string()
        }
    } else if sg.steps.is_empty() {
        tr("jam.pickAPositionForOne").to_string()
    } else {
        tr_args("scaleGuide.stepsPickAPositionFor", &[("steps", &sg.steps)])
    };
    // With no room for its parts side by side, the card puts them on lines of their own.
    let roomy = avail >= 820.0;
    let divider = || roomy.then(|| el().w(1.0).h_full().min_h(56.0).fill(theme.border()));

    let mut summary_card = row()
        .w_full()
        .padding(12.0)
        .gap(16.0)
        .center_y()
        .flex_wrap()
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(
            el().key("sg/audition-root")
                .size(56.0, 56.0)
                .radius(28.0)
                .center()
                .fill(theme.accent())
                .cursor(Cursor::Pointer)
                .help(tr("jam.clickToAuditionCurrentScale"))
                .on_press(|s: &mut AppState| {
                    let g = &s.client.ext.scale_guide;

                    if g.play_busy() {
                        s.proto.stop_scale_guide();
                    } else {
                        s.proto.scale_guide_play(g);
                    }
                })
                .child(
                    text(root_name.as_str())
                        .font(theme.ui_font(26.0, 700.0))
                        .color(theme.on_accent()),
                ),
        )
        .child(
            col()
                .w(200.0)
                .gap(4.0)
                .child(label(kind_lbl))
                .child(
                    text(shown_name)
                        .font(theme.title_font(19.0))
                        .color(theme.text())
                        .w_full()
                        .wrap(),
                )
                .child(
                    text(tone_names.join("  "))
                        .font(theme.ui_font(12.0, 500.0).tracking(1.5))
                        .color(theme.text_secondary()),
                ),
        )
        .children(divider())
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(if roomy { 0.0 } else { 180.0 })
                .gap(8.0)
                .child(label(info_lbl))
                .child(info),
        )
        .child(chord_box_el);

    if sg.listen_enabled {
        summary_card = summary_card.children(divider()).child(
            row().gap(10.0).center_y().child(chord_wheel).child(
                col()
                    .w(140.0)
                    .gap(3.0)
                    .child(label(tr("jam.listening")))
                    .child(if !heard.heard_chord.is_empty() {
                        let (hc_root, hc_id) = (sg.heard_chord_root, sg.heard_chord_id.clone());
                        row()
                            .key("sg/heard-click")
                            .px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(theme.accent_tint())
                            .hover_border(theme.accent())
                            .cursor(Cursor::Pointer)
                            .help(tr("jam.clickToInspectThisDetected"))
                            .on_press(move |s: &mut AppState| {
                                // The chord as the engine heard it: its root and its chord id, not
                                // the name, whose spelling ("F♯m") Rune would have to parse back.
                                if let Some(root) = hc_root.filter(|_| !hc_id.is_empty()) {
                                    let g = &mut s.client.ext.scale_guide;
                                    g.mode = "chord".to_string();
                                    g.set_key_pitch_class(root);
                                    g.chord = hc_id.clone();
                                    g.progression.clear();
                                    sg_commit(s);
                                }
                            })
                            .child(
                                text(tr_args("jam.chord", &[("heardChord", &heard.heard_chord)]))
                                    .font(theme.ui_font(11.5, 700.0))
                                    .color(theme.accent()),
                            )
                    } else {
                        text(if heard.detected {
                            tr_args("jam.note", &[("noteName", &heard.note_name), ("octave", &heard.octave)])
                        } else {
                            tr("jam.playGuitarToDetect").to_string()
                        })
                        .font(theme.ui_font(11.5, 700.0))
                        .color(theme.text())
                    })
                    .child(if !heard.heard_key.is_empty() {
                        text(tr_args("jam.key", &[("heardKey", &heard.heard_key)]))
                            .font(theme.ui_font(10.0, 500.0))
                            .color(theme.accent())
                    } else {
                        el()
                    }),
            ),
        );
    }

    summary_card = summary_card.children(divider()).child(
        row()
            .w(250.0)
            .gap(12.0)
            .child(icon_el(&s.assets, "guitar", 22.0, theme.text_secondary()))
            .child(
                col()
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(4.0)
                    .child(label(tr("common.quickReference")))
                    .child(
                        text(reference)
                            .font(theme.ui_font(11.5, 400.0))
                            .color(theme.text_secondary())
                            .w_full()
                            .wrap(),
                    ),
            ),
    );

    let mut page = col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(14.0)
        .gap(10.0)
        .scroll(ScrollSpec::default())
        .child(header)
        .child(bar);

    if arp_own_row {
        page = page.child(arp_bar);
    }

    if !sg.progression_chords.is_empty() {
        page = page.child(steps_row);
    }

    if !scale_mode && s.sg_custom_prog_open {
        let degrees = ["I", "II", "III", "IV", "V", "VI", "VII"];
        let quals = ["", "m", "7", "maj7", "m7", "dim", "sus4", "5"];
        let deg_lbl = degrees.get(s.sg_custom_deg_idx).copied().unwrap_or("I");
        let qual_lbl = quals.get(s.sg_custom_qual_idx).copied().unwrap_or("");
        let qual_disp = if qual_lbl.is_empty() { "maj" } else { qual_lbl };
        let custom_card = col()
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .radius(8.0)
            .fill(theme.card())
            .border(1.0, theme.border())
            .child(fit_row(s, "sg/builder", || {
                row()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(tr("jam.chordBuilder"))
                            .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                            .color(theme.text_muted()),
                    )
                    .child(dropdown(
                        "sg/cp-deg",
                        s,
                        theme,
                        deg_lbl,
                        Some(58.0),
                        24.0,
                        degrees
                            .iter()
                            .enumerate()
                            .map(|(i, d)| DropdownItem::new(*d, i == s.sg_custom_deg_idx))
                            .collect(),
                        |s, i| s.sg_custom_deg_idx = i,
                    ))
                    .child(dropdown(
                        "sg/cp-qual",
                        s,
                        theme,
                        qual_disp,
                        Some(72.0),
                        24.0,
                        quals
                            .iter()
                            .enumerate()
                            .map(|(i, q)| {
                                DropdownItem::new(if q.is_empty() { "maj" } else { *q }, i == s.sg_custom_qual_idx)
                            })
                            .collect(),
                        |s, i| s.sg_custom_qual_idx = i,
                    ))
                    .child(skinned_button(
                        "sg/cp-add-chord",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-plus"),
                        Some(tr("jam.append")),
                        None,
                        24.0,
                        9.5,
                        false,
                        move |s| {
                            let d = degrees.get(s.sg_custom_deg_idx).copied().unwrap_or("I");
                            let q = quals.get(s.sg_custom_qual_idx).copied().unwrap_or("");

                            // As the web UI's romanToken writes them: "vi", "ii7", "vii°".
                            let token = match q {
                                "m" => d.to_lowercase(),
                                "m7" => format!("{}7", d.to_lowercase()),
                                "dim" => format!("{}°", d.to_lowercase()),
                                _ => format!("{d}{q}"),
                            };

                            let cur = s.sg_custom_prog_chords.text.trim().to_string();
                            let next = if cur.is_empty() {
                                token
                            } else {
                                format!("{cur}, {token}")
                            };
                            s.sg_custom_prog_chords = crate::text_field::TextEdit::new(&next);
                        },
                    ))
            }))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        row()
                            .w(160.0)
                            .h(28.0)
                            .px(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.sg_custom_prog_name, theme.ui_font(11.0, 500.0))
                                    .single_line()
                                    .label(tr("jam.progressionName"))
                                    .placeholder(tr("jam.progressionName2"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.sg_custom_prog_name),
                            ),
                    )
                    .child(
                        row()
                            .grow(1.0)
                            .h(28.0)
                            .px(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.sg_custom_prog_chords, theme.ui_font(11.0, 400.0))
                                    .single_line()
                                    .label(tr("jam.romanNumeralChords"))
                                    .placeholder(tr("jam.chordsEGIV"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.sg_custom_prog_chords),
                            ),
                    )
                    .child(skinned_button(
                        "sg/custom-prog-save",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-save"),
                        Some(tr("common.save")),
                        None,
                        28.0,
                        10.5,
                        s.sg_custom_prog_name.text.trim().is_empty() || s.sg_custom_prog_chords.text.trim().is_empty(),
                        |s| {
                            let name = s.sg_custom_prog_name.text.trim().to_string();
                            let chords: Vec<String> = s
                                .sg_custom_prog_chords
                                .text
                                .split(|c: char| c == ',' || c == '-' || c.is_whitespace())
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();

                            if !name.is_empty() && !chords.is_empty() {
                                let existing_ids: std::collections::HashSet<&str> = s
                                    .client
                                    .ext
                                    .scale_guide
                                    .user_progressions
                                    .iter()
                                    .map(|(id, _, _)| id.as_str())
                                    .collect();
                                let mut n = existing_ids.len() + 1;
                                let mut new_id = format!("p{n}");

                                while existing_ids.contains(new_id.as_str()) {
                                    n += 1;
                                    new_id = format!("p{n}");
                                }

                                // Persist the view selection first so the engine's scaleGuide.view
                                // already names `u:{new_id}` before scaleGuideProgressionAction
                                // writes scaleGuide.progressions and broadcasts appSettings.
                                s.client.ext.scale_guide.user_progressions.push((
                                    new_id.clone(),
                                    name.clone(),
                                    chords.clone(),
                                ));
                                s.client.ext.scale_guide.progression = format!("u:{new_id}");
                                s.client.ext.scale_guide.progression_step = 0;
                                s.client.ext.scale_guide.progression_anchor_step = 0;
                                sg_commit(s);
                                s.proto.scale_guide_progression_action(json!({
                                    "action": "save",
                                    "progression": {
                                        "id": new_id,
                                        "name": name,
                                        "chords": chords,
                                    }
                                }));
                            }

                            s.sg_custom_prog_name = crate::text_field::TextEdit::new("");
                            s.sg_custom_prog_chords = crate::text_field::TextEdit::new("");
                            s.sg_custom_prog_open = false;
                        },
                    ))
                    .child(if let Some(uid) = sg.progression.strip_prefix("u:") {
                        let del_id = uid.to_string();
                        skinned_button(
                            "sg/custom-prog-del",
                            theme,
                            &s.assets,
                            ButtonLook::Danger,
                            Some("ui-trash"),
                            Some(tr("jam.deleteCurrent")),
                            None,
                            28.0,
                            10.5,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("jam.deleteCurrent"),
                                    tr("jam.deleteCurrent"),
                                    tr("common.delete"),
                                    crate::app_state::ConfirmAction::DeleteScaleProgression(del_id.clone()),
                                );
                            },
                        )
                    } else {
                        el()
                    }),
            );
        page = page.child(custom_card);
    }

    let heard_bar = crate::ui::scale_guide::build_heard_match_bar(s, theme);
    let chord_boxes = crate::ui::scale_guide::build_chord_boxes_section(s, theme);
    let chord_tab = crate::ui::scale_guide::build_chord_tab_card(s, theme);
    let run_tab = crate::ui::scale_guide::build_run_tab_card(s, theme);
    let prog_tab = crate::ui::scale_guide::build_progression_tab_card(s, theme);

    let has_chord_boxes = chord_mode && (!sg.progression_chord_items.is_empty() || !sg.shapes.is_empty());
    let chord_row_or_stack = if has_chord_boxes && avail >= 860.0 {
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(el().grow(1.0).min_w(0.0).child(chord_boxes))
            .child(el().w(450.0).child(chord_tab))
    } else {
        col().w_full().gap(10.0).child(chord_boxes).child(chord_tab)
    };

    page.child(heard_bar)
        .child(neck_bar)
        .child(fretboard)
        .child(chord_row_or_stack)
        .child(run_tab)
        .child(prog_tab)
        .child(summary_card)
}

/// Re-asks the engine for the guide's view and stores its settings.
fn sg_commit(s: &mut AppState) {
    s.proto.scale_guide_view(&s.client.ext.scale_guide);
    s.proto.save_scale_guide_settings(&mut s.client);
}

/// The Scale Guide's instrument setup (tuning, capo, hand), under its button.
pub fn build_scale_setup_overlay(s: &AppState, theme: &Theme) -> El {
    let sg = &s.client.ext.scale_guide;
    let card_w = 280.0_f32;
    let [ax, ay, aw, ah] =
        s.anchor_rects
            .get("sg/setup")
            .copied()
            .unwrap_or([s.viewport[0] - 300.0, 200.0, 160.0, 34.0]);
    let x = (ax + aw - card_w).clamp(8.0, (s.viewport[0] - card_w - 8.0).max(8.0));
    let y = (ay + ah + 6.0).min(s.viewport[1] - 220.0).max(8.0);
    let label = |t: &str| {
        text(t.to_uppercase())
            .font(theme.ui_font(9.5, 700.0).tracking(0.9))
            .color(theme.modal_text_muted())
    };

    // Instrument-grouped tuning dropdown (6-String / Drop & Open / Extended & Bass)
    let tunings = sg.tunings.clone();
    let tun_lbl = tunings
        .iter()
        .find(|(id, _)| *id == sg.tuning)
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| sg.tuning.clone());
    let mut tun_items: Vec<DropdownItem> = Vec::new();
    let mut tun_map: Vec<Option<String>> = Vec::new();
    let mut grp_std = Vec::new();
    let mut grp_drop = Vec::new();
    let mut grp_ext = Vec::new();

    for (id, n) in &tunings {
        let nl = n.to_lowercase();

        if nl.contains("bass") || nl.contains("7-string") || nl.contains("8-string") || nl.contains("baritone") {
            grp_ext.push((id.clone(), n.clone()));
        } else if nl.contains("drop") || nl.contains("open") || nl.contains("dadgad") {
            grp_drop.push((id.clone(), n.clone()));
        } else {
            grp_std.push((id.clone(), n.clone()));
        }
    }

    for (hdr, list) in [
        (tr("jam.standardHalfStep"), grp_std),
        (tr("jam.dropAlternate"), grp_drop),
        (tr("jam.extendedBass"), grp_ext),
    ] {
        if !list.is_empty() {
            tun_items.push(DropdownItem::header(hdr));
            tun_map.push(None);

            for (id, n) in list {
                tun_items.push(DropdownItem::new(n, id == sg.tuning));
                tun_map.push(Some(id));
            }
        }
    }

    let tun_dd = dropdown(
        "sg/tuning",
        s,
        theme,
        &tun_lbl,
        Some(card_w - 28.0),
        32.0,
        tun_items,
        move |s, i| {
            if let Some(Some(id)) = tun_map.get(i) {
                s.client.ext.scale_guide.tuning = id.clone();
                sg_commit(s);
            }
        },
    );
    let capo_dd = dropdown(
        "sg/capo",
        s,
        theme,
        &if sg.capo == 0 {
            tr("common.none").to_string()
        } else {
            sg.capo.to_string()
        },
        Some(card_w - 28.0),
        32.0,
        (0..=12)
            .map(|f| {
                DropdownItem::new(
                    if f == 0 {
                        tr("common.none").to_string()
                    } else {
                        f.to_string()
                    },
                    sg.capo == f,
                )
            })
            .collect(),
        |s, i| {
            s.client.ext.scale_guide.capo = i as i32;
            sg_commit(s);
        },
    );
    let lh = sg.left_handed;
    let check = row()
        .key("sg/lh")
        .role("checkbox")
        .focusable(true)
        .gap(8.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.client.ext.scale_guide.left_handed = !s.client.ext.scale_guide.left_handed;
            s.proto.save_scale_guide_settings(&mut s.client);
        })
        .child(
            el().size(16.0, 16.0)
                .radius(4.0)
                .center()
                .fill(if lh { theme.accent() } else { theme.input() })
                .border(1.0, if lh { theme.accent() } else { theme.modal_border() })
                .child(if lh {
                    icon_el(&s.assets, "ui-check", 11.0, theme.on_accent())
                } else {
                    el()
                }),
        )
        .child(
            text(tr("common.leftHanded"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text()),
        );

    let all_pos = sg.listen_all_positions;
    let listen_all_check = row()
        .key("sg-setup/listen-all")
        .role("checkbox")
        .focusable(true)
        .gap(8.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(|s: &mut AppState| {
            s.client.ext.scale_guide.listen_all_positions = !s.client.ext.scale_guide.listen_all_positions;
            sg_commit(s);
        })
        .child(
            el().size(16.0, 16.0)
                .radius(4.0)
                .center()
                .fill(if all_pos { theme.accent() } else { theme.input() })
                .border(1.0, if all_pos { theme.accent() } else { theme.modal_border() })
                .child(if all_pos {
                    icon_el(&s.assets, "ui-check", 11.0, theme.on_accent())
                } else {
                    el()
                }),
        )
        .child(
            text(tr("jam.listenMarksTheWholeNeck"))
                .font(theme.ui_font(12.0, 500.0))
                .color(theme.modal_text()),
        );

    let card = col()
        .key("sg-setup/card")
        .w(s.fit_w(card_w))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(14.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(label(tr("jam.tuning")))
        .child(tun_dd)
        .child(label(tr("common.capo")))
        .child(capo_dd)
        .child(el().h(2.0))
        .child(check)
        .child(listen_all_check);

    el().key("sg-setup/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.sg_setup_open = false)
        .child(card.absolute(x, y))
}

fn compute_local_scale_dots(key: &str, scale: &str, mode: &str, chord: &str) -> Vec<ScaleGuideDot> {
    let root_pc = crate::model_ext::key_label_pitch_class(key).unwrap_or(4);
    let intervals: &[i32] = if mode == "chord" {
        match chord {
            "major" => &[0, 4, 7],
            "7" => &[0, 4, 7, 10],
            "maj7" => &[0, 4, 7, 11],
            "m7" => &[0, 3, 7, 10],
            "5" => &[0, 7],
            _ => &[0, 3, 7],
        }
    } else {
        match scale {
            "major_pentatonic" => &[0, 2, 4, 7, 9],
            "major" => &[0, 2, 4, 5, 7, 9, 11],
            "natural_minor" => &[0, 2, 3, 5, 7, 8, 10],
            "blues" => &[0, 3, 5, 6, 7, 10],
            "dorian" => &[0, 2, 3, 5, 7, 9, 10],
            "phrygian" => &[0, 1, 3, 5, 7, 8, 10],
            "lydian" => &[0, 2, 4, 6, 7, 9, 11],
            "mixolydian" => &[0, 2, 4, 5, 7, 9, 10],
            "harmonic_minor" => &[0, 2, 3, 5, 7, 8, 11],
            _ => &[0, 3, 5, 7, 10], // minor pentatonic
        }
    };
    let int_names = ["R", "b2", "2", "b3", "3", "4", "b5", "5", "b6", "6", "b7", "7"];
    // Standard tuning MIDI notes matching engine convention: string 0 = low E (40) .. string 5 = high e (64)
    let open_midi = [40, 45, 50, 55, 59, 64];
    let mut dots = Vec::new();

    for (st, &base) in open_midi.iter().enumerate() {
        for fret in 0..=24 {
            let midi = base + fret;
            let pc = midi % 12;
            let rel = (pc - root_pc + 12) % 12;

            if let Some(deg_idx) = intervals.iter().position(|&iv| iv == rel) {
                dots.push(ScaleGuideDot {
                    string: st as i32,
                    fret,
                    midi,
                    note: CHROMATIC[pc as usize].to_string(),
                    interval: int_names[rel as usize].to_string(),
                    degree: format!("{}", deg_idx + 1),
                    is_root: rel == 0,
                    is_chord_tone: false,
                    finger: 0,
                    order: deg_idx as i32,
                    in_position: true,
                });
            }
        }
    }

    dots
}

// ── Section 3: Riff Library (`jam-panel.html` + `riffLibrary.ts`) ──────────────

fn build_riff_library_section(s: &AppState, theme: &Theme) -> El {
    let q = s.jam_riff_search.text.to_lowercase();
    let tag_f = s.jam_riff_tag_filter.to_lowercase();
    let mut all_riff_tags: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();

    for r in &s.client.ext.riffs.riffs {
        for tg in &r.tags {
            if !tg.trim().is_empty() {
                all_riff_tags.insert(tg.trim().to_string());
            }
        }
    }

    use crate::app_state::RiffFilter;
    let filtered: Vec<_> = s
        .client
        .ext
        .riffs
        .riffs
        .iter()
        .filter(|r| match s.jam_riff_filter {
            RiffFilter::Favorites => r.favorite,
            RiffFilter::Unused => !r.used,
            RiffFilter::All => true,
        })
        .filter(|r| tag_f.is_empty() || r.tags.iter().any(|t| t.eq_ignore_ascii_case(&tag_f)))
        .filter(|r| {
            q.is_empty()
                || r.title.to_lowercase().contains(&q)
                || r.notes.to_lowercase().contains(&q)
                || r.tags.iter().any(|t| t.to_lowercase().contains(&q))
        })
        .collect();

    let fbtn = |filter: RiffFilter, lbl: &'static str| {
        skinned_button(
            &format!("riff/f/{}", filter.as_usize()),
            theme,
            &s.assets,
            if s.jam_riff_filter == filter {
                ButtonLook::Active
            } else {
                ButtonLook::Edged
            },
            None,
            Some(lbl),
            None,
            26.0,
            10.5,
            false,
            move |s| s.jam_riff_filter = filter,
        )
    };

    let use_riff_preset = s.client.ext.riffs.use_preset_on_playback;
    let mut list = col().w_full().gap(8.0);

    for r in &filtered {
        let active_take_id = s
            .client
            .ext
            .riffs
            .selected_takes
            .get(&r.id)
            .cloned()
            .filter(|tid| r.takes.iter().any(|t| &t.id == tid))
            .unwrap_or_else(|| r.take_id.clone());
        let playing = s.client.ext.riffs.playing_take_id == active_take_id;
        let tid_play = active_take_id.clone();
        let tid_edit = active_take_id.clone();
        let tid_loop = active_take_id.clone();
        let tid_exp = active_take_id.clone();
        let rid_fav = r.id.clone();
        let rid_used = r.id.clone();
        let rid_del = r.id.clone();
        let title_edit = r.title.clone();
        let notes_edit = r.notes.clone();
        let tags_edit = r.tags.join(", ");
        let fav = r.favorite;
        let used = r.used;

        let mut take_chips = row().gap(4.0).flex_wrap();

        if r.takes.len() > 1 {
            for (ti, tk) in r.takes.iter().enumerate() {
                let is_sel = tk.id == active_take_id;
                let rid_c = r.id.clone();
                let tid_c = tk.id.clone();
                take_chips = take_chips.child(skinned_button(
                    &format!("riff/tk/{}/{ti}", r.id),
                    theme,
                    &s.assets,
                    if is_sel { ButtonLook::Active } else { ButtonLook::Tool },
                    None,
                    Some(&tr_args("jam.take", &[("value", &(ti + 1))])),
                    None,
                    20.0,
                    9.0,
                    false,
                    move |s| {
                        s.client.ext.riffs.selected_takes.insert(rid_c.clone(), tid_c.clone());
                    },
                ));
            }
        }

        let looper_ok = s.looper_available();
        let rid_edit = r.id.clone();
        let song_edit = r.song_title.clone();
        let cat_edit = r.categories.join(", ");
        let pid_edit = r.preset_id.clone();
        let rtitle_del = r.title.clone();
        let rate = s.jam_riff_export_rate;

        let mut more_items: Vec<DropdownItem> = Vec::new();

        if looper_ok {
            more_items.push(DropdownItem::new(tr("riffs.addToLooper"), false));
        }

        more_items.push(DropdownItem::new(tr("jam.exportRenderedWav"), false));
        more_items.push(DropdownItem::new(tr("jam.exportDiWav"), false));
        more_items.push(DropdownItem::new(tr("common.deleteRiff"), false));

        let more_dd = dropdown(
            &format!("riff/more/{}", r.id),
            s,
            theme,
            tr("common.more3"),
            None,
            26.0,
            more_items,
            move |s, idx| {
                let adj = if looper_ok { idx } else { idx + 1 };

                match adj {
                    0 => {
                        s.proto.send("addRiffAsLooperLayer", json!({ "takeId": tid_loop }));
                        s.client.set_toast(tr("jam.sentRiffToLooper"));
                    }
                    1 => {
                        let mut p = json!({ "takeId": tid_exp, "mode": "rendered" });

                        if rate > 0 {
                            p["renderSampleRate"] = json!(rate);
                        }

                        s.proto.send("exportRiffTake", p);
                        s.client.set_toast(tr("jam.exportingRenderedWav"));
                    }
                    2 => {
                        let mut p = json!({ "takeId": tid_exp, "mode": "di" });

                        if rate > 0 {
                            p["renderSampleRate"] = json!(rate);
                        }

                        s.proto.send("exportRiffTake", p);
                        s.client.set_toast(tr("jam.exportingDiWav"));
                    }
                    3 => {
                        s.ask_confirm(
                            tr("jam.deleteRiff"),
                            tr_args("jam.permanentlyDeleteRiffAndAll", &[("rtitleDel", &rtitle_del)]),
                            tr("common.delete"),
                            ConfirmAction::DeleteRiff(rid_del.clone()),
                        );
                    }
                    _ => {}
                }
            },
        );

        let mut title_row = row().w_full().gap(6.0).center_y().child(
            text(r.title.as_str())
                .font(theme.title_font(13.0))
                .color(theme.text())
                .truncate(),
        );

        if used {
            title_row = title_row.child(
                el().px(6.0)
                    .py(1.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.success(), 0.16))
                    .child(
                        text(tr("common.used"))
                            .font(theme.ui_font(8.5, 700.0))
                            .color(theme.success()),
                    ),
            );
        }

        let preset_badge = if !r.preset_id.is_empty() {
            s.client.find_preset_summary(&r.preset_id).map(|p| p.name.as_str())
        } else {
            None
        };

        if let Some(pname) = preset_badge {
            title_row = title_row.child(
                el().px(6.0)
                    .py(1.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.text(), 0.07))
                    .child(
                        text(pname)
                            .font(theme.ui_font(8.5, 500.0))
                            .color(theme.text_secondary())
                            .truncate(),
                    ),
            );
        }

        list = list.child(
            col()
                .key(format!("riff/row/{}", r.id))
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, if playing { theme.accent() } else { theme.border() })
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(skinned_button(&format!("riff/play/{}", r.id), theme, &s.assets, if playing { ButtonLook::Active } else { ButtonLook::Primary }, Some(if playing { "ui-stop" } else { "ui-play" }), None, Some(30.0), 30.0, 12.0, false, move |s| {
                            if s.client.ext.riffs.playing_take_id == tid_play {
                                s.client.ext.riffs.playing_take_id.clear();
                                s.proto.stop_demo_audio();
                            } else {
                                s.client.ext.riffs.playing_take_id = tid_play.clone();
                                s.proto.send("previewRiffTake", json!({ "takeId": tid_play, "useRiffPreset": s.client.ext.riffs.use_preset_on_playback }));
                            }
                        }).help(if playing { tr("common.stopPreview") } else { tr("common.previewRiff") }))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(title_row)
                                .child(text(tr_args("jam.bpmS", &[("tempoBpm", &format!("{:.0}", r.tempo_bpm)), ("timeSigNum", &r.time_sig_num), ("timeSigDen", &r.time_sig_den), ("durationSec", &format!("{:.1}", r.duration_sec)), ("count", &(if r.takes.len() > 1 { tr_args("common.takes", &[("count", &r.takes.len())]) } else { String::new() }))])).font(theme.ui_font(10.0, 500.0)).color(theme.text_muted())),
                        )
                        .child(skinned_button(&format!("riff/fav/{}", r.id), theme, &s.assets, if fav { ButtonLook::Active } else { ButtonLook::Tool }, Some(if fav { "ui-star-filled" } else { "ui-star" }), None, Some(26.0), 26.0, 11.5, false, move |s| {
                            s.proto.send("setRiffFavorite", json!({ "riffId": rid_fav, "favorite": !fav }));
                        }).help(if fav { tr("common.removeFromFavourites") } else { tr("jam.addToFavouritesAvailableIn") }))
                        .child(skinned_button(&format!("riff/used/{}", r.id), theme, &s.assets, if used { ButtonLook::Active } else { ButtonLook::Tool }, Some("ui-check"), None, Some(26.0), 26.0, 11.0, false, move |s| {
                            s.proto.send("markRiffUsed", json!({ "riffId": rid_used, "used": !used, "songTitle": "" }));
                        }).help(if used { tr("riffs.markAsUnused") } else { tr("common.markAsUsed") }))
                        .child(skinned_button(&format!("riff/edit/{}", r.id), theme, &s.assets, ButtonLook::Tool, Some("ui-edit"), None, Some(26.0), 26.0, 11.0, false, move |s| {
                            s.client.ext.riffs.capture.editing_riff_id = rid_edit.clone();
                            s.client.ext.riffs.capture.editing_take_id = tid_edit.clone();
                            s.jam_riff_save_title = crate::text_field::TextEdit::new(&title_edit);
                            s.riff_save_tags = crate::text_field::TextEdit::new("");
                            s.riff_save_tag_list = tags_edit
                                .split(',')
                                .map(|x| x.trim().to_string())
                                .filter(|x| !x.is_empty())
                                .collect();
                            s.riff_save_notes = crate::text_field::TextEdit::new(&notes_edit);
                            s.jam_riff_edit_categories = crate::text_field::TextEdit::new(&cat_edit);
                            s.jam_riff_edit_favorite = fav;
                            s.jam_riff_edit_used = used;
                            s.jam_riff_edit_song = crate::text_field::TextEdit::new(&song_edit);
                            s.jam_riff_edit_preset_id = pid_edit.clone();
                            s.proto.send("loadRiffTakeForEdit", json!({ "takeId": tid_edit }));
                            s.jam_riff_capture_open = true;
                        }).help(tr("common.editRiff")))
                        .child(more_dd),
                )
                .child(if !r.tags.is_empty() || !r.notes.trim().is_empty() {
                    let mut tr = row().w_full().gap(5.0).center_y().flex_wrap();

                    for tg in &r.tags {
                        let tg_c = tg.clone();
                        tr = tr.child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(set_alpha(theme.text(), 0.07))
                                .hover_fill(theme.accent_tint())
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut AppState| s.jam_riff_tag_filter = tg_c.clone())
                                .child(text(format!("#{tg}")).font(theme.ui_font(9.0, 500.0)).color(theme.text_secondary())),
                        );
                    }

                    if !r.notes.trim().is_empty() {
                        tr = tr.child(text(r.notes.trim()).font(theme.ui_font(10.0, 400.0)).color(theme.text_muted()).truncate());
                    }

                    tr
                } else {
                    el()
                })
                .child(if r.takes.len() > 1 { take_chips } else { el() }),
        );
    }

    if filtered.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(22.0)
                .gap(6.0)
                .center()
                .radius(8.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    text(if s.client.ext.riffs.riffs.is_empty() {
                        tr("riffs.noRiffsYet")
                    } else {
                        tr("riffs.noMatchingRiffs")
                    })
                    .font(theme.ui_font(12.5, 700.0))
                    .color(theme.text()),
                )
                .child(
                    text(tr("riffs.clickNewRiffToRecord"))
                        .font(theme.ui_font(11.5, 400.0))
                        .color(theme.text_secondary())
                        .max_w(s.viewport[0] - 80.0)
                        .wrap(),
                ),
        );
    }

    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .child(fit_row(s, "riff/head", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr("jam.riffLibrary"))
                        .font(theme.title_font(15.5))
                        .color(theme.text()),
                )
                .child(spacer())
                .child(
                    row()
                        .key("riff/new")
                        .role("button")
                        .focusable(true)
                        .h(30.0)
                        .px(12.0)
                        .gap(6.0)
                        .center_y()
                        .radius(8.0)
                        .fill(theme.tab_bg())
                        .border(1.0, theme.border_medium())
                        .hover_fill(set_alpha(theme.text(), 0.08))
                        .cursor(Cursor::Pointer)
                        .help(tr("jam.recordANewRiff"))
                        .on_press(|s: &mut AppState| {
                            s.client.ext.riffs.capture.editing_riff_id.clear();
                            s.client.ext.riffs.capture.editing_take_id.clear();
                            s.jam_riff_save_title = crate::text_field::TextEdit::new(tr("common.newRiff"));
                            s.riff_save_tags = crate::text_field::TextEdit::new("");
                            s.riff_save_tag_list.clear();
                            s.riff_save_notes = crate::text_field::TextEdit::new("");
                            s.jam_riff_edit_preset_id.clear();
                            s.jam_riff_capture_open = true;
                        })
                        .child(icon_el(&s.assets, "ui-dot", 9.0, theme.error()))
                        .child(
                            text(tr("common.newRiff"))
                                .font(theme.ui_font(11.5, 600.0))
                                .color(theme.text()),
                        ),
                )
                .child(
                    skinned_button(
                        "riff/import",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-folder"),
                        Some(tr("common.import2")),
                        None,
                        30.0,
                        11.5,
                        false,
                        |s| {
                            s.proto.send(
                                "browseRiffImportFile",
                                json!({ "tempoBpm": s.client.ext.metronome.bpm, "timeSigNum": 4, "timeSigDen": 4 }),
                            );
                        },
                    )
                    .help(tr("jam.importAWavAiffOr")),
                )
                .child(
                    skinned_button(
                        "riff/refresh",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-refresh"),
                        None,
                        Some(30.0),
                        30.0,
                        12.0,
                        false,
                        |s| {
                            s.proto.get_riff_library();
                        },
                    )
                    .help(tr("common.refresh")),
                )
        }))
        .child({
            let tag_list: Vec<String> = all_riff_tags.iter().cloned().collect();
            let tag_cur = tag_list
                .iter()
                .position(|t| t.eq_ignore_ascii_case(&s.jam_riff_tag_filter));
            let tags_for_pick = tag_list.clone();
            let mut tag_items = vec![DropdownItem::new(tr("common.allTags"), tag_cur.is_none())];
            tag_items.extend(
                tag_list
                    .iter()
                    .enumerate()
                    .map(|(i, t)| DropdownItem::new(format!("#{t}"), tag_cur == Some(i))),
            );
            let tags_dd = dropdown(
                "riff/tags",
                s,
                theme,
                &tag_cur
                    .map(|i| format!("#{}", tag_list[i]))
                    .unwrap_or_else(|| tr("common.tags").to_string()),
                None,
                28.0,
                tag_items,
                move |s, i| {
                    s.jam_riff_tag_filter = if i == 0 {
                        String::new()
                    } else {
                        tags_for_pick[i - 1].clone()
                    };
                },
            );
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .flex_wrap()
                .child(
                    row()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(150.0)
                        .max_w(400.0)
                        .h(28.0)
                        .px(10.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.jam_riff_search, theme.ui_font(11.5, 400.0))
                                .single_line()
                                .label(tr("jam.searchRiffs"))
                                .placeholder(tr("jam.searchRiffsTagsNotes"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_riff_search),
                        ),
                )
                .child(tags_dd)
                .child(fbtn(RiffFilter::All, tr("common.all")))
                .child(fbtn(RiffFilter::Favorites, tr("common.favourites")))
                .child(fbtn(RiffFilter::Unused, tr("common.unused")))
                .child(
                    row()
                        .key("riff/use-p")
                        .role("checkbox")
                        .focusable(true)
                        .h(26.0)
                        .px(8.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .border(1.0, theme.border())
                        .cursor(Cursor::Pointer)
                        .help(tr("jam.playRiffsBackThroughThe"))
                        .on_press(move |s: &mut AppState| {
                            let next = !use_riff_preset;
                            s.client.ext.riffs.use_preset_on_playback = next;
                            s.proto.set_app_setting(
                                &mut s.client,
                                app_config::RIFF_LIBRARY_USE_PRESET_ON_PLAYBACK,
                                json!(next),
                            );
                        })
                        .child(
                            el().size(14.0, 14.0)
                                .radius(3.0)
                                .center()
                                .fill(if use_riff_preset { theme.accent() } else { theme.input() })
                                .border(
                                    1.5,
                                    if use_riff_preset {
                                        theme.accent()
                                    } else {
                                        set_alpha(theme.text(), 0.55)
                                    },
                                )
                                .child(if use_riff_preset {
                                    icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(tr("jam.useRiffPreset"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_secondary()),
                        ),
                )
        })
        .child(
            text(tr("jam.tipStarFavouriteARiff"))
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
}

fn activate_practice_loop(s: &mut AppState, i: usize) -> bool {
    let Some((start, end, settings)) = s
        .client
        .ext
        .practice
        .saved_loops
        .get(i)
        .map(|l| (l.start_sec, l.end_sec, l.settings))
    else {
        return false;
    };

    // The loop's own gain, balance, speed and pitch go first so the engine's
    // restart computes at this loop's speed (matching WebView & Nano Q).
    match settings {
        Some(st) => {
            let pr = &mut s.client.ext.practice;
            pr.gain = st.gain;
            pr.balance = st.balance;
            pr.speed = st.speed;
            pr.pitch_st = st.pitch_semitones.round() as i32;
            s.proto.set_practice_tool_gain(st.gain);
            s.proto.set_practice_tool_balance(st.balance);
            s.proto
                .practice_cmd("setPracticeToolSpeed", json!({ "ratio": st.speed }));
            s.proto.practice_cmd(
                "setPracticeToolPitch",
                json!({ "semitones": st.pitch_semitones.round() as i32 }),
            );
        }
        None => {
            let pr = &mut s.client.ext.practice;
            let st = crate::model_ext::PracticeLoopSettings::of(pr);

            if let Some(l) = pr.saved_loops.get_mut(i) {
                l.settings = Some(st);
            }

            s.proto.save_practice_loops(&mut s.client);
        }
    }

    let pr = &mut s.client.ext.practice;
    pr.active_loop_idx = Some(i);
    pr.looping = true;
    pr.loop_start_sec = start;
    pr.loop_end_sec = end;
    pr.position_sec = start;
    s.pt_last_click_sec = None;
    s.proto.practice_cmd(
        "setPracticeToolLoopRegion",
        json!({ "startSec": start, "endSec": end, "restart": true }),
    );
    true
}

fn play_practice_loop_from_start(s: &mut AppState, i: usize) {
    if s.client.ext.practice.duration_sec <= 0.0 {
        return;
    }

    s.pt_editing_loop_idx = None;

    if activate_practice_loop(s, i) {
        s.proto
            .practice_cmd("setPracticeToolTransport", json!({ "action": "play" }));
    }
}

/// The WebView Practice Tool's project bar (`practiceTool/projectsPanel.ts`): pick a saved
/// project, delete it, or save the loaded track, its loops and settings under a name.
fn practice_project_bar(s: &AppState, theme: &Theme) -> El {
    let projects = crate::practice_projects::list(s);
    let has_track = !s.client.ext.practice.file_path.is_empty();
    let sel = projects.iter().position(|p| p.id == s.pt_project_sel);

    let label = match sel {
        Some(i) => projects[i].name.clone(),
        None if projects.is_empty() => tr("jam.noSavedProjects").to_string(),
        None => tr("jam.chooseAProject").to_string(),
    };

    let ids: Vec<String> = projects.iter().map(|p| p.id.clone()).collect();
    let items: Vec<DropdownItem> = projects
        .iter()
        .enumerate()
        .map(|(i, p)| {
            DropdownItem::new(
                if p.has_preset {
                    format!("{} ♪", p.name)
                } else {
                    p.name.clone()
                },
                sel == Some(i),
            )
        })
        .collect();
    let picker = dropdown("pt/proj", s, theme, &label, Some(170.0), 26.0, items, move |s, i| {
        if let Some(id) = ids.get(i) {
            let id = id.clone();
            s.recall_practice_project(&id);
        }
    });
    let sel_id = s.pt_project_sel.clone();
    let sel_name = sel.map(|i| projects[i].name.clone()).unwrap_or_default();
    let include = s.pt_project_include_preset;
    let hint = if sel.is_some() {
        tr("jam.recallsThisTrackItsLoops")
    } else if has_track {
        tr("practice.saveTheLoadedTrackIts")
    } else {
        tr("practice.loadATrackToSave")
    };
    col()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.card())
        .border(1.0, theme.border())
        .child(fit_row(s, "pt/project-bar", || {
            row()
                .center_y()
                .gap(8.0)
                .child(
                    text(tr_upper("common.practiceTool"))
                        .font(theme.ui_font(12.5, 800.0))
                        .color(theme.text()),
                )
                .child(picker)
                .child(skinned_button(
                    "pt/proj-del",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-trash"),
                    Some(tr("common.delete")),
                    None,
                    26.0,
                    10.5,
                    sel.is_none(),
                    move |s| {
                        s.ask_confirm(
                            tr("jam.deleteProject"),
                            tr_args("jam.deleteThePracticeProjectThe", &[("selName", &sel_name)]),
                            tr("common.delete"),
                            ConfirmAction::DeletePracticeProject(sel_id.clone()),
                        );
                    },
                ))
                .child(spacer())
                .child(
                    row()
                        .w(150.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .child(
                            text_input(&s.pt_project_name, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.projectName"))
                                .placeholder(tr("common.projectName"), theme.text_muted())
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.pt_project_name),
                        ),
                )
                .child(
                    row()
                        .key("pt/proj-preset")
                        .role("checkbox")
                        .focusable(true)
                        .h(26.0)
                        .gap(5.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .help(tr("jam.alsoRecallTheSelectedPreset"))
                        .on_press(move |s: &mut AppState| s.pt_project_include_preset = !include)
                        .child(
                            el().size(14.0, 14.0)
                                .radius(3.0)
                                .center()
                                .fill(if include { theme.accent() } else { theme.input() })
                                .border(
                                    1.5,
                                    if include {
                                        theme.accent()
                                    } else {
                                        set_alpha(theme.text(), 0.55)
                                    },
                                )
                                .child(if include {
                                    icon_el(&s.assets, "ui-check", 10.0, theme.on_accent())
                                } else {
                                    el()
                                }),
                        )
                        .child(
                            text(tr("common.preset"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_secondary()),
                        ),
                )
                .child(skinned_button(
                    "pt/proj-save",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    narrow_icon("ui-save"),
                    Some(tr("common.save")),
                    None,
                    26.0,
                    10.5,
                    !has_track,
                    |s| {
                        let name = s.pt_project_name.text.trim().to_string();
                        let exists = !name.is_empty()
                            && crate::practice_projects::list(s)
                                .iter()
                                .any(|p| p.name.eq_ignore_ascii_case(&name));

                        if exists {
                            s.ask_confirm(
                                tr("practice.overwriteProject"),
                                tr_args("practice.overwriteTheSavedProject", &[("name", &name)]),
                                tr("effects.overwrite"),
                                ConfirmAction::OverwritePracticeProject,
                            );
                        } else {
                            s.save_practice_project();
                        }
                    },
                ))
        }))
        .child(
            text(hint)
                .font(theme.ui_font(10.5, 400.0))
                .color(theme.text_muted())
                .w_full()
                .wrap(),
        )
}

// ── Section 4: Practice Tool (Waveform, Speed/Pitch, Stems, Smart Metronome) ───

fn build_practice_tool_section(s: &AppState, theme: &Theme) -> El {
    let pt = &s.client.ext.practice;
    let playing = pt.transport == "playing";

    // Waveform canvas (responsive width + continuous seek + drag-to-select loop A/B)
    let ww = s.dynamic_widths.get("pt_wave").copied().unwrap_or(780.0).max(320.0);
    let wh = 92.0_f32;
    let mid = wh * 0.5;
    let mut sh = Shape::new().view_box(ww, wh);
    sh = sh.line([0.0, mid], [ww, mid], 1.0, LineCap::Butt, set_alpha(theme.text(), 0.14));

    if !pt.waveform_peaks.is_empty() {
        let n = pt.waveform_peaks.len().max(1);

        for (i, &pk) in pt.waveform_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * ww;
            let amp = pk.clamp(0.0, 1.0) * (wh * 0.44);
            sh = sh.line([x, mid - amp], [x, mid + amp], 1.6, LineCap::Butt, theme.accent());
        }
    }

    if pt.duration_sec > 0.01 {
        if pt.loop_end_sec > pt.loop_start_sec {
            let ax = ((pt.loop_start_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
            let bx = ((pt.loop_end_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
            sh = sh.fill(
                vec![[ax, 0.0], [bx, 0.0], [bx, wh], [ax, wh]],
                set_alpha(theme.accent(), 0.20),
            );
            sh = sh.line([ax, 0.0], [ax, wh], 2.0, LineCap::Butt, theme.accent());
            sh = sh.line([bx, 0.0], [bx, wh], 2.0, LineCap::Butt, theme.accent());
        }

        let px = ((pt.position_sec / pt.duration_sec).clamp(0.0, 1.0) as f32) * ww;
        sh = sh.line([px, 0.0], [px, wh], 2.0, LineCap::Butt, Color::WHITE);
    }

    let speed_chip = |ratio: f64, lbl: &'static str| {
        let active = (pt.speed - ratio).abs() < 0.02;
        skinned_button(
            &format!("pt/spd/{lbl}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(lbl),
            None,
            24.0,
            10.0,
            false,
            move |s| {
                s.client.ext.practice.speed = ratio;
                s.proto.practice_cmd("setPracticeToolSpeed", json!({ "ratio": ratio }));
            },
        )
    };

    use crate::app_state::PracticeTab;
    let sub_tab = |tab: PracticeTab, icon: &'static str, lbl: &'static str| {
        let active = s.jam_practice_tab == tab;
        row()
            .key(format!("pt/sub/{}", tab.as_usize()))
            .role("tab")
            .focusable(true)
            .h(28.0)
            .px(10.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { theme.input() })
            .border(1.0, if active { theme.accent() } else { theme.border() })
            .hover_border(theme.accent())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.jam_practice_tab = tab;
                s.sync_practice_tab_bounds();
            })
            .child(icon_el(
                &s.assets,
                icon,
                12.0,
                if active { theme.accent() } else { theme.text_muted() },
            ))
            .child(
                text(lbl)
                    .font(theme.ui_font(11.0, if active { 700.0 } else { 500.0 }))
                    .color(if active { theme.text() } else { theme.text_secondary() }),
            )
    };

    let sub_body = match s.jam_practice_tab {
        PracticeTab::Loops => {
            // Loop A/B creation, activation, editing, and persistence
            let has_file = !pt.file_path.is_empty() && pt.duration_sec > 0.25;
            let a_sec = pt.loop_start_sec;
            let b_sec = pt.loop_end_sec;
            let mut lcol = col().w_full().gap(8.0).child(fit_row(s, "pt/loop-bar", || {
                row()
                    .padding(10.0)
                    .gap(6.0)
                    .center_y()
                    .radius(8.0)
                    .fill(theme.card())
                    .border(1.0, theme.border())
                    .child(skinned_button(
                        "pt/set-a",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(&tr_args("jam.setAS", &[("aSec", &format!("{:.1}", a_sec))])),
                        None,
                        24.0,
                        10.0,
                        !has_file,
                        |s| {
                            let pos = s.client.ext.practice.position_sec;
                            let dur = s.client.ext.practice.duration_sec;
                            s.client.ext.practice.loop_start_sec = pos;

                            if s.client.ext.practice.loop_end_sec <= pos + 0.25 {
                                s.client.ext.practice.loop_end_sec = (pos + 8.0).min(dur);
                            }

                            let a = s.client.ext.practice.loop_start_sec;
                            let b = s.client.ext.practice.loop_end_sec;

                            if b > a + 0.25 {
                                s.client.ext.practice.looping = true;
                                s.proto.practice_cmd(
                                    "setPracticeToolLoopRegion",
                                    json!({ "startSec": a, "endSec": b, "restart": false }),
                                );
                                s.proto
                                    .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                            }
                        },
                    ))
                    .child(skinned_button(
                        "pt/set-b",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(&tr_args("jam.setBS", &[("bSec", &format!("{:.1}", b_sec))])),
                        None,
                        24.0,
                        10.0,
                        !has_file,
                        |s| {
                            let pos = s.client.ext.practice.position_sec;

                            if pos > s.client.ext.practice.loop_start_sec + 0.25 {
                                s.client.ext.practice.loop_end_sec = pos;
                                let a = s.client.ext.practice.loop_start_sec;
                                s.client.ext.practice.looping = true;
                                s.proto.practice_cmd(
                                    "setPracticeToolLoopRegion",
                                    json!({ "startSec": a, "endSec": pos, "restart": false }),
                                );
                                s.proto
                                    .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                            }
                        },
                    ))
                    .child(skinned_button(
                        "pt/clr-ab",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        narrow_icon("ui-close"),
                        Some(tr("jam.clearAB")),
                        None,
                        24.0,
                        10.0,
                        b_sec <= a_sec,
                        |s| {
                            s.client.ext.practice.loop_start_sec = 0.0;
                            s.client.ext.practice.loop_end_sec = 0.0;
                            s.client.ext.practice.active_loop_idx = None;
                            s.client.ext.practice.looping = false;
                            s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                            s.proto
                                .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                        },
                    ))
                    .child(
                        row()
                            .w(140.0)
                            .h(24.0)
                            .px(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.practice_loop_name, theme.ui_font(11.0, 400.0))
                                    .single_line()
                                    .label(tr("common.loopName"))
                                    .placeholder(tr("jam.loopName"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.practice_loop_name),
                            ),
                    )
                    .child(skinned_button(
                        "pt/save-ab",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(tr("common.saveLoop")),
                        None,
                        24.0,
                        10.0,
                        !has_file || b_sec <= a_sec + 0.25,
                        |s| {
                            let name = s.practice_loop_name.text.trim().to_string();
                            let label = if name.is_empty() {
                                tr_args("jam.loop", &[("count", &(s.client.ext.practice.saved_loops.len() + 1))])
                            } else {
                                name
                            };
                            let a = s.client.ext.practice.loop_start_sec;
                            let b = s.client.ext.practice.loop_end_sec;
                            let pr = &mut s.client.ext.practice;
                            let id = crate::model_ext::new_practice_loop_id(&pr.saved_loops);
                            let settings = Some(crate::model_ext::PracticeLoopSettings::of(pr));
                            pr.saved_loops.push(PracticeLoopItem {
                                id,
                                name: label,
                                start_sec: a,
                                end_sec: b,
                                settings,
                            });
                            s.proto.save_practice_loops(&mut s.client);
                            s.client.set_toast(tr("jam.savedPracticeLoop").to_string());
                        },
                    ))
            }));
            // Quick loop name templates
            lcol = lcol.child(
                row()
                    .w_full()
                    .gap(5.0)
                    .center_y()
                    .flex_wrap()
                    .child(
                        text(tr("jam.templates"))
                            .font(theme.ui_font(8.5, 700.0).tracking(0.6))
                            .color(theme.text_muted()),
                    )
                    .child(skinned_button(
                        "pt/tpl/intro",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("jam.intro")),
                        None,
                        20.0,
                        9.0,
                        false,
                        |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.intro")),
                    ))
                    .child(skinned_button(
                        "pt/tpl/verse",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("jam.verse")),
                        None,
                        20.0,
                        9.0,
                        false,
                        |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.verse")),
                    ))
                    .child(skinned_button(
                        "pt/tpl/chorus",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("jam.chorus")),
                        None,
                        20.0,
                        9.0,
                        false,
                        |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.chorus")),
                    ))
                    .child(skinned_button(
                        "pt/tpl/solo",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("common.solo")),
                        None,
                        20.0,
                        9.0,
                        false,
                        |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("common.solo")),
                    ))
                    .child(skinned_button(
                        "pt/tpl/bridge",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("jam.bridge")),
                        None,
                        20.0,
                        9.0,
                        false,
                        |s| s.practice_loop_name = crate::text_field::TextEdit::new(tr("jam.bridge")),
                    )),
            );

            for (i, lp) in pt.saved_loops.iter().enumerate() {
                let start = lp.start_sec;
                let end = lp.end_sec;
                let is_active = pt.active_loop_idx == Some(i) && pt.looping;
                let is_renaming = s.pt_editing_loop_idx == Some(i);
                let lp_name_init = lp.name.clone();
                let name_widget = if is_renaming {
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
                            text_input(&s.pt_editing_loop_name, theme.ui_font(11.0, 600.0))
                                .single_line()
                                .label(tr("jam.renameLoop"))
                                .color(theme.text())
                                .grow(1.0)
                                .min_w(0.0)
                                .autofocus()
                                .on_edit(|s: &mut AppState| &mut s.pt_editing_loop_name)
                                .on_submit(move |s: &mut AppState, _tx| {
                                    let nn = s.pt_editing_loop_name.text.trim().to_string();

                                    if !nn.is_empty() {
                                        if let Some(l) = s.client.ext.practice.saved_loops.get_mut(i) {
                                            l.name = nn;
                                        }

                                        s.proto.save_practice_loops(&mut s.client);
                                    }

                                    s.pt_editing_loop_idx = None;
                                }),
                        )
                } else {
                    text(lp.name.as_str())
                        .font(theme.ui_font(11.5, 600.0))
                        .color(if is_active { theme.accent() } else { theme.text() })
                        .grow(1.0)
                };
                let main_widget = if is_renaming {
                    row().grow(1.0).min_w(0.0).gap(8.0).center_y().child(name_widget).child(
                        text(format!("{start:.1}s – {end:.1}s"))
                            .font(theme.ui_font(10.5, 500.0))
                            .color(theme.text_muted()),
                    )
                } else {
                    row()
                        .key(format!("pt/lp-main/{i}"))
                        .grow(1.0)
                        .min_w(0.0)
                        .py(4.0)
                        .gap(8.0)
                        .center_y()
                        .cursor(Cursor::Pointer)
                        .on_double_press(move |s: &mut AppState| play_practice_loop_from_start(s, i))
                        .child(name_widget)
                        .child(
                            text(format!("{start:.1}s – {end:.1}s"))
                                .font(theme.ui_font(10.5, 500.0))
                                .color(theme.text_muted()),
                        )
                };
                lcol = lcol.child(
                    row()
                        .key(format!("pt/lp/{i}"))
                        .w_full()
                        .px(10.0)
                        .py(if is_renaming { 6.0 } else { 2.0 })
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(if is_active { theme.accent_tint() } else { theme.card() })
                        .border(1.0, if is_active { theme.accent() } else { theme.border() })
                        .child(main_widget)
                        .child(
                            skinned_button(
                                &format!("pt/lp-ren/{i}"),
                                theme,
                                &s.assets,
                                ButtonLook::Tool,
                                Some(if is_renaming { "ui-check" } else { "ui-pencil" }),
                                None,
                                Some(22.0),
                                22.0,
                                10.0,
                                false,
                                move |s| {
                                    if s.pt_editing_loop_idx == Some(i) {
                                        let nn = s.pt_editing_loop_name.text.trim().to_string();

                                        if !nn.is_empty() {
                                            if let Some(l) = s.client.ext.practice.saved_loops.get_mut(i) {
                                                l.name = nn;
                                            }

                                            s.proto.save_practice_loops(&mut s.client);
                                        }

                                        s.pt_editing_loop_idx = None;
                                    } else {
                                        s.pt_editing_loop_idx = Some(i);
                                        s.pt_editing_loop_name = crate::text_field::TextEdit::new(&lp_name_init);
                                    }
                                },
                            )
                            .help(tr("jam.renameLoop")),
                        )
                        .child(skinned_button(
                            &format!("pt/lp-go/{i}"),
                            theme,
                            &s.assets,
                            if is_active {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Primary
                            },
                            Some(if is_active { "ui-stop" } else { "ui-play" }),
                            Some(if is_active {
                                tr("common.active")
                            } else {
                                tr("common.loop")
                            }),
                            None,
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                if is_active {
                                    s.client.ext.practice.active_loop_idx = None;
                                    s.client.ext.practice.looping = false;
                                    s.proto.practice_cmd("setPracticeToolLoopRegion", json!({}));
                                    s.proto
                                        .practice_cmd("setPracticeToolLooping", json!({ "enabled": false }));
                                } else {
                                    activate_practice_loop(s, i);
                                }
                            },
                        ))
                        .child(skinned_button(
                            &format!("pt/lp-del/{i}"),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-trash"),
                            None,
                            Some(22.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                let name = s
                                    .client
                                    .ext
                                    .practice
                                    .saved_loops
                                    .get(i)
                                    .map(|l| l.name.clone())
                                    .unwrap_or_default();
                                s.ask_confirm(
                                    tr("common.deleteLoop"),
                                    format!("{} \"{name}\"?", tr("common.deleteLoop")),
                                    tr("common.delete"),
                                    ConfirmAction::DeletePracticeLoop(i),
                                );
                            },
                        )),
                );
            }

            if pt.saved_loops.is_empty() {
                lcol = lcol.child(
                    text(tr("jam.setABPointsDuring"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted()),
                );
            }

            lcol
        }
        PracticeTab::Tablature => {
            let staves = pt.tab_staves.as_str();
            let has_tab = !pt.tab_data_base64.is_empty();
            let mut toolbar = row().w_full().center_y().gap(8.0).flex_wrap().child(skinned_button(
                "pt/open-tab",
                theme,
                &s.assets,
                ButtonLook::Primary,
                Some("ui-folder"),
                Some(tr("common.openTab")),
                None,
                26.0,
                11.0,
                false,
                |s| {
                    s.proto.practice_cmd("browsePracticeToolTab", json!({}));
                },
            ));

            if has_tab && pt.tab_tracks.len() > 1 {
                let track_label = pt
                    .tab_tracks
                    .get(pt.tab_track_idx)
                    .cloned()
                    .unwrap_or_else(|| tr("practice.track1").to_string());
                let items: Vec<DropdownItem> = pt
                    .tab_tracks
                    .iter()
                    .enumerate()
                    .map(|(i, name)| DropdownItem::new(name.clone(), i == pt.tab_track_idx))
                    .collect();
                toolbar = toolbar.child(dropdown(
                    "pt/tab-track",
                    s,
                    theme,
                    &track_label,
                    Some(170.0),
                    26.0,
                    items,
                    |s, idx| {
                        s.client.ext.practice.tab_track_idx = idx;
                    },
                ));
            }

            let stave_btn = |key: &str, mode: &'static str, lbl: &'static str| {
                skinned_button(
                    key,
                    theme,
                    &s.assets,
                    if staves == mode {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(lbl),
                    None,
                    24.0,
                    10.0,
                    false,
                    move |s| {
                        s.client.ext.practice.tab_staves = mode.to_string();
                        s.proto
                            .set_app_setting(&mut s.client, app_config::PRACTICE_TOOL_TAB_STAVES, json!(mode));
                    },
                )
            };
            toolbar = toolbar
                .child(stave_btn("pt/st-tab", "tab", tr("common.tab")))
                .child(stave_btn("pt/st-both", "scoretab", tr("jam.scoreTab")))
                .child(stave_btn("pt/st-score", "score", tr("jam.score")));

            if has_tab {
                toolbar = toolbar
                    .child(
                        text(pt.tab_file_name.as_str())
                            .font(theme.ui_font(11.0, 500.0))
                            .color(theme.text_secondary())
                            .truncate()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(
                        skinned_button(
                            "pt/close-tab",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-close"),
                            None,
                            Some(26.0),
                            26.0,
                            10.5,
                            false,
                            |s| {
                                let p = &mut s.client.ext.practice;
                                p.tab_id.clear();
                                p.tab_file_name.clear();
                                p.tab_data_base64.clear();
                                p.tab_data_len = 0;
                                p.tab_tracks.clear();
                                p.tab_track_idx = 0;
                                p.tab_error.clear();
                                s.practice_tab_sync.viewport = None;
                                s.sync_practice_tab_bounds();
                            },
                        )
                        .help(tr("practice.closeTablature")),
                    );
            }

            let mut tab_col = col().w_full().gap(10.0).child(toolbar);

            if !pt.tab_error.is_empty() {
                tab_col = tab_col.child(
                    text(pt.tab_error.as_str())
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.error())
                        .w_full()
                        .wrap(),
                );
            }

            if has_tab {
                let tab_h = (s.viewport[1] - 430.0).clamp(340.0, 540.0);
                let fallback_msg = if pt.tab_webview_unavailable {
                    tr("jam.theScoreItsPlaybackCursor").to_string()
                } else {
                    tr_args("practice.loading", &[("fileName", &pt.tab_file_name)])
                };
                let slot = el()
                    .key("pt/tab-viewport")
                    .w_full()
                    .h(tab_h)
                    .center()
                    .radius(8.0)
                    .fill(argb(0xFFFDFDFB))
                    .border(1.0, theme.border())
                    .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
                        s.practice_tab_sync.viewport = Some(r);
                        s.sync_practice_tab_bounds();
                        tx.live_only();
                    })
                    .child(
                        text(fallback_msg)
                            .font(theme.ui_font(12.0, 500.0))
                            .color(argb(0xFF505864))
                            .wrap(),
                    );
                tab_col = tab_col.child(slot);
            } else {
                tab_col = tab_col.child(
                    row()
                        .w_full()
                        .padding(12.0)
                        .radius(8.0)
                        .fill(set_alpha(theme.text(), 0.04))
                        .child(
                            text(tr("practice.openAGuitarProGp"))
                                .font(theme.ui_font(11.0, 400.0))
                                .color(theme.text_muted())
                                .w_full()
                                .wrap(),
                        ),
                );
            }

            tab_col
        }
        PracticeTab::StemsAndBeat => {
            // Stems & Beat (Smart Metronome + Quick Mix Macros + 6 Horizontal Stem Rows with Waveforms)
            let sm = &pt.smart_metro;
            let any_solo = pt.stems.iter().any(|x| x.solo);
            let stem_wave_w = s
                .dynamic_widths
                .get("pt_stem_wave")
                .copied()
                .unwrap_or(560.0)
                .max(200.0);
            let stem_wave_h = 30.0_f32;
            let dur = pt.duration_sec;

            // Detect active quick mix preset (matching core/ui/ts/practiceTool/stems.ts)
            let active_preset = {
                let by_name = |nm: &str| pt.stems.iter().find(|x| x.name.eq_ignore_ascii_case(nm));
                let all_unmuted = pt.stems.iter().all(|x| !x.muted);

                if !any_solo && all_unmuted && pt.stems.iter().all(|x| (x.gain - 1.0).abs() < 0.02) {
                    Some("full")
                } else if by_name("guitar").is_some_and(|g| g.solo)
                    && pt
                        .stems
                        .iter()
                        .all(|x| x.name.eq_ignore_ascii_case("guitar") || !x.solo)
                {
                    Some("guitar-only")
                } else if !any_solo
                    && by_name("guitar").is_some_and(|g| g.muted)
                    && pt
                        .stems
                        .iter()
                        .all(|x| x.name.eq_ignore_ascii_case("guitar") || !x.muted)
                {
                    Some("no-guitar")
                } else if !any_solo
                    && by_name("drums").is_some_and(|d| !d.muted)
                    && by_name("bass").is_some_and(|b| !b.muted)
                    && pt
                        .stems
                        .iter()
                        .all(|x| x.name.eq_ignore_ascii_case("drums") || x.name.eq_ignore_ascii_case("bass") || x.muted)
                {
                    Some("rhythm")
                } else {
                    None
                }
            };

            let stems_ready = pt.stems_status == "ready";
            let mut stems_rows = col().w_full().gap(4.0);

            for (idx, st) in pt.stems.iter().enumerate() {
                let name = st.name.clone();
                let key = name.to_lowercase();
                let muted = st.muted;
                let solo = st.solo;
                let gain = st.gain;
                let audible = !muted && (!any_solo || solo);
                let k1 = key.clone();
                let k2 = key.clone();
                let k3 = key.clone();

                // Distinct per-stem accent tint (matching WebView stems.css)
                let stem_col = match key.as_str() {
                    "guitar" => theme.accent(),
                    "drums" => argb(0xFFE06C75),
                    "bass" => argb(0xFF61AFEF),
                    "vocals" => argb(0xFFC678DD),
                    "piano" => argb(0xFF98C379),
                    _ => argb(0xFF56B6C2),
                };

                // Build horizontal stem waveform canvas (stem peaks when ready, loop highlight, live playhead)
                let peaks: &[f32] = if !st.waveform_peaks.is_empty() {
                    &st.waveform_peaks
                } else if !pt.waveform_peaks.is_empty() && stems_ready {
                    &pt.waveform_peaks
                } else {
                    &[]
                };
                let mut wsh = Shape::new().view_box(stem_wave_w, stem_wave_h);
                let mid = stem_wave_h * 0.5;
                // Center axis
                wsh = wsh.line(
                    [0.0, mid],
                    [stem_wave_w, mid],
                    1.0,
                    LineCap::Butt,
                    set_alpha(theme.text_muted(), 0.22),
                );

                // Loop region tint
                if dur > 0.01 && pt.loop_end_sec > pt.loop_start_sec + 0.05 {
                    let lx = ((pt.loop_start_sec / dur).clamp(0.0, 1.0) as f32) * stem_wave_w;
                    let rx = ((pt.loop_end_sec / dur).clamp(0.0, 1.0) as f32) * stem_wave_w;
                    wsh = wsh.rect(
                        [lx, 0.0, (rx - lx).max(2.0), stem_wave_h],
                        set_alpha(theme.accent(), 0.16),
                    );
                }

                if !peaks.is_empty() {
                    let bar_col = set_alpha(stem_col, if audible { 0.85 } else { 0.25 });
                    let gain_scale = (gain as f32).clamp(0.1, 1.5);
                    let bars = (stem_wave_w / 3.0).floor().clamp(32.0, 260.0) as usize;
                    let step = stem_wave_w / bars as f32;

                    for b in 0..bars {
                        let pi = (b * peaks.len()) / bars;
                        let amp = (peaks[pi].abs() * gain_scale).clamp(0.03, 1.0);
                        let half_h = (amp * (mid - 3.0)).max(1.0);
                        let x = (b as f32 + 0.5) * step;
                        wsh = wsh.line(
                            [x, mid - half_h],
                            [x, mid + half_h],
                            (step * 0.62).clamp(1.2, 2.4),
                            LineCap::Round,
                            bar_col,
                        );
                    }
                }

                // Live playhead
                if dur > 0.01 {
                    let px = ((pt.position_sec / dur).clamp(0.0, 1.0) as f32) * stem_wave_w;
                    wsh = wsh.line([px, 0.0], [px, stem_wave_h], 1.5, LineCap::Butt, Color::WHITE);
                }

                let mut wave_box = el()
                    .key(format!("pt/sw/{key}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .h(stem_wave_h)
                    .radius(5.0)
                    .fill(theme.input())
                    .border(1.0, theme.border())
                    .cursor(if dur > 0.01 { Cursor::Pointer } else { Cursor::Default })
                    .help(tr("jam.clickToSeek"))
                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                        if dur <= 0.01 {
                            return;
                        }

                        if matches!(d.phase, Phase::Down | Phase::Move) {
                            let t = (d.x / d.w.max(1.0)).clamp(0.0, 1.0) as f64;
                            let sec = t * dur;
                            s.client.ext.practice.position_sec = sec;
                            s.proto.practice_cmd("seekPracticeToolFile", json!({ "seconds": sec }));
                        }
                    })
                    .child(canvas(wsh).w_full().h(stem_wave_h));

                if idx == 0 {
                    wave_box = wave_box.on_layout_tx(|s: &mut AppState, r, tx| {
                        let mw = r[2].max(200.0);

                        if (s.dynamic_widths.get("pt_stem_wave").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                            s.dynamic_widths.insert("pt_stem_wave".to_string(), mw);
                        } else {
                            tx.live_only();
                        }
                    });
                }

                if peaks.is_empty() {
                    wave_box = wave_box.child(
                        el().absolute(0.0, 0.0).w_full().h(stem_wave_h).center().child(
                            text(if pt.file_path.is_empty() {
                                tr("jam.loadATrackSplitStems")
                            } else {
                                tr("jam.splitInto6StemsTo")
                            })
                            .font(theme.ui_font(9.5, 400.0))
                            .color(set_alpha(theme.text_muted(), 0.7)),
                        ),
                    );
                }

                stems_rows = stems_rows.child(
                    row()
                        .key(format!("pt/stem/{key}"))
                        .w_full()
                        .h(40.0)
                        .px(10.0)
                        .gap(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(theme.surface())
                        .border(
                            1.0,
                            if solo {
                                set_alpha(theme.accent(), 0.65)
                            } else {
                                theme.border()
                            },
                        )
                        .child(el().w(3.0).h(22.0).radius(2.0).fill(if audible {
                            stem_col
                        } else {
                            set_alpha(theme.text_muted(), 0.35)
                        }))
                        .child(text(name).w(54.0).font(theme.ui_font(11.0, 700.0)).color(if audible {
                            theme.text()
                        } else {
                            theme.text_muted()
                        }))
                        .child(skinned_button(
                            &format!("pt/sm/{key}"),
                            theme,
                            &s.assets,
                            if muted { ButtonLook::Unsaved } else { ButtonLook::Tool },
                            None,
                            Some("M"),
                            Some(24.0),
                            22.0,
                            9.5,
                            !stems_ready,
                            move |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolStem", json!({ "stem": k1, "muted": !muted }));
                            },
                        ))
                        .child(skinned_button(
                            &format!("pt/ss/{key}"),
                            theme,
                            &s.assets,
                            if solo { ButtonLook::Active } else { ButtonLook::Tool },
                            None,
                            Some("S"),
                            Some(24.0),
                            22.0,
                            9.5,
                            !stems_ready,
                            move |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolStem", json!({ "stem": k2, "solo": !solo }));
                            },
                        ))
                        .child(h_slider(
                            &format!("pt/sg/{key}"),
                            theme,
                            84.0,
                            (gain / 2.0).clamp(0.0, 1.0) as f32,
                            0.5,
                            move |s, norm| {
                                let next = ((norm as f64) * 2.0).clamp(0.0, 2.0);

                                if let Some(st) = s
                                    .client
                                    .ext
                                    .practice
                                    .stems
                                    .iter_mut()
                                    .find(|x| x.name.eq_ignore_ascii_case(&k3))
                                {
                                    st.gain = next;
                                }

                                s.proto
                                    .practice_cmd("setPracticeToolStem", json!({ "stem": k3, "gain": next }));
                            },
                        ))
                        .child(
                            el().w(36.0).justify_end().child(
                                text(format!("{:.0}%", gain * 100.0))
                                    .font(theme.ui_font(10.0, 600.0))
                                    .color(if audible { theme.accent() } else { theme.text_muted() }),
                            ),
                        )
                        .child(wave_box),
                );
            }

            let stems_busy = matches!(pt.stems_status.as_str(), "separating" | "downloading" | "running");
            let bpm_readout = if !sm.valid {
                if pt.file_path.is_empty() {
                    tr("practice.loadABackingTrackTo").to_string()
                } else {
                    tr("practice.couldNotDetectASteady").to_string()
                }
            } else {
                let speed_diff = (pt.speed - 1.0).abs() > 0.005;
                let bpm_part = if speed_diff {
                    tr_args(
                        "common.bpmBpm",
                        &[
                            ("bpm", &format!("{:.0}", sm.bpm.round())),
                            ("effectiveBpm", &format!("{:.0}", sm.effective_bpm.round())),
                        ],
                    )
                } else {
                    tr_args("common.bpm", &[("tempo", &format!("{:.0}", sm.bpm.round()))])
                };
                let src_tag = if sm.from_drums { tr("common.drumsStem") } else { "" };
                format!("{bpm_part} · {}/{}{src_tag}", sm.time_sig_num, sm.time_sig_den)
            };

            let mut stems_col = col()
                .w_full()
                .gap(10.0)
                .child(
                    row()
                        .key("pt/metro-bar")
                        .w_full()
                        .padding(10.0)
                        .gap(8.0)
                        .center_y()
                        .flex_wrap()
                        .radius(8.0)
                        .fill(theme.surface())
                        .border(1.0, theme.border())
                        .child(
                            text(tr_upper("common.smartMetronome"))
                                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                                .color(theme.text_secondary()),
                        )
                        .child(skinned_button(
                            "pt/sm-on",
                            theme,
                            &s.assets,
                            if sm.enabled {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            Some("ui-metronome"),
                            Some(if sm.enabled {
                                tr("practice.syncedToTrack")
                            } else {
                                tr("practice.syncMetronomeFx")
                            }),
                            None,
                            24.0,
                            9.5,
                            pt.file_path.is_empty() || !sm.valid,
                            |s| {
                                if !s.client.ext.practice.smart_metro.valid {
                                    return;
                                }

                                let en = !s.client.ext.practice.smart_metro.enabled;
                                s.proto
                                    .practice_cmd("setPracticeToolSmartMetronome", json!({ "enabled": en }));
                            },
                        ))
                        .child(text(bpm_readout).font(theme.ui_font(11.0, 600.0)).color(if sm.valid {
                            theme.accent()
                        } else {
                            theme.text_muted()
                        }))
                        .child(skinned_button(
                            "pt/sm-half",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("½×"),
                            None,
                            22.0,
                            9.5,
                            !sm.valid,
                            |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolSmartMetronome", json!({ "halfTime": true }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/sm-dbl",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some("2×"),
                            None,
                            22.0,
                            9.5,
                            !sm.valid,
                            |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolSmartMetronome", json!({ "doubleTime": true }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/sm-n-",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(tr("jam.1Beat")),
                            None,
                            22.0,
                            9.5,
                            !sm.valid,
                            |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolSmartMetronome", json!({ "nudgeBeats": -1 }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/sm-n+",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(tr("common.1Beat")),
                            None,
                            22.0,
                            9.5,
                            !sm.valid,
                            |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolSmartMetronome", json!({ "nudgeBeats": 1 }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/sm-ts",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(&format!("{}/{}", sm.time_sig_num, sm.time_sig_den)),
                            None,
                            22.0,
                            9.5,
                            !sm.valid,
                            |s| {
                                let cur = (
                                    s.client.ext.practice.smart_metro.time_sig_num,
                                    s.client.ext.practice.smart_metro.time_sig_den,
                                );

                                let (nn, nd) = match cur {
                                    (4, 4) => (3, 4),
                                    (3, 4) => (6, 8),
                                    (6, 8) => (5, 4),
                                    (5, 4) => (7, 8),
                                    _ => (4, 4),
                                };

                                s.client.ext.practice.smart_metro.time_sig_num = nn;
                                s.client.ext.practice.smart_metro.time_sig_den = nd;
                                s.proto.practice_cmd(
                                    "setPracticeToolSmartMetronome",
                                    json!({ "timeSigNum": nn, "timeSigDen": nd }),
                                );
                            },
                        ))
                        .child(skinned_button(
                            "pt/sm-re",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(tr("common.reDetect")),
                            None,
                            22.0,
                            9.5,
                            pt.file_path.is_empty(),
                            |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolSmartMetronome", json!({ "reanalyze": true }));
                            },
                        ))
                        .child(spacer())
                        .child(if stems_busy {
                            skinned_button(
                                "pt/cancel-stems",
                                theme,
                                &s.assets,
                                ButtonLook::Unsaved,
                                None,
                                Some(tr("common.cancel")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto.practice_cmd("cancelPracticeToolStems", json!({}));
                                },
                            )
                        } else if !stems_ready {
                            let split_lbl = if pt.stems_cached_available {
                                tr("practice.loadCachedStems")
                            } else if !pt.stems_model_downloaded {
                                tr("practice.downloadModelSplit55Mb")
                            } else {
                                tr("jam.splitInto6Stems")
                            };
                            skinned_button(
                                "pt/split-stems",
                                theme,
                                &s.assets,
                                ButtonLook::Primary,
                                None,
                                Some(split_lbl),
                                None,
                                26.0,
                                10.5,
                                pt.file_path.is_empty(),
                                |s| {
                                    s.proto.practice_cmd("separatePracticeToolStems", json!({}));
                                },
                            )
                        } else {
                            el()
                        })
                        .child(if stems_ready {
                            skinned_button(
                                "pt/reset-stems",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some(tr("common.resetMix")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                                },
                            )
                        } else {
                            el()
                        }),
                )
                .child(if !pt.stems_error.is_empty() {
                    text(tr_args("jam.stemsError", &[("stemsError", &pt.stems_error)]))
                        .font(theme.ui_font(10.5, 600.0))
                        .color(theme.error())
                } else {
                    el()
                })
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .flex_wrap()
                        .child(
                            text(tr("jam.quickMix"))
                                .font(theme.ui_font(9.0, 700.0))
                                .color(theme.text_muted()),
                        )
                        .child(skinned_button(
                            "pt/qm-nogtr",
                            theme,
                            &s.assets,
                            if active_preset == Some("no-guitar") && stems_ready {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("jam.playAlongNoGuitar")),
                            None,
                            22.0,
                            9.5,
                            !stems_ready,
                            |s| {
                                s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                                s.proto
                                    .practice_cmd("setPracticeToolStem", json!({ "stem": "guitar", "muted": true }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/qm-gtr",
                            theme,
                            &s.assets,
                            if active_preset == Some("guitar-only") && stems_ready {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("common.isolateGuitar")),
                            None,
                            22.0,
                            9.5,
                            !stems_ready,
                            |s| {
                                s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                                s.proto
                                    .practice_cmd("setPracticeToolStem", json!({ "stem": "guitar", "solo": true }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/qm-rhy",
                            theme,
                            &s.assets,
                            if active_preset == Some("rhythm") && stems_ready {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("jam.drumsBass")),
                            None,
                            22.0,
                            9.5,
                            !stems_ready,
                            |s| {
                                for st in ["guitar", "vocals", "piano", "other"] {
                                    s.proto.practice_cmd(
                                        "setPracticeToolStem",
                                        json!({ "stem": st, "muted": true, "solo": false }),
                                    );
                                }

                                for st in ["drums", "bass"] {
                                    s.proto.practice_cmd(
                                        "setPracticeToolStem",
                                        json!({ "stem": st, "muted": false, "solo": false }),
                                    );
                                }
                            },
                        ))
                        .child(skinned_button(
                            "pt/qm-full",
                            theme,
                            &s.assets,
                            if active_preset == Some("full") && stems_ready {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("common.fullMix")),
                            None,
                            22.0,
                            9.5,
                            !stems_ready,
                            |s| {
                                s.proto.practice_cmd("resetPracticeToolStems", json!({}));
                            },
                        )),
                );

            if stems_busy {
                let pct = (pt.stems_progress.clamp(0.0, 1.0) * 100.0) as i32;
                stems_col = stems_col.child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text(if pt.stems_stage.is_empty() {
                                tr_args("jam.separatingStems", &[("pct", &pct)])
                            } else {
                                format!("{} ({pct}%)", pt.stems_stage)
                            })
                            .font(theme.ui_font(10.5, 600.0))
                            .color(theme.accent()),
                        )
                        .child({
                            let bar_w = s.dynamic_widths.get("pt_stems_bar").copied().unwrap_or(280.0).max(80.0);
                            el().grow(1.0)
                                .h(6.0)
                                .radius(3.0)
                                .fill(theme.input())
                                .on_layout_tx(|s: &mut AppState, r, tx| {
                                    let mw = r[2].max(80.0);

                                    if (s.dynamic_widths.get("pt_stems_bar").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                                        s.dynamic_widths.insert("pt_stems_bar".to_string(), mw);
                                    } else {
                                        tx.live_only();
                                    }
                                })
                                .child(
                                    el().w((pt.stems_progress.clamp(0.0, 1.0) as f32) * bar_w)
                                        .h(6.0)
                                        .radius(3.0)
                                        .fill(theme.accent()),
                                )
                        }),
                );
            }

            stems_col.child(stems_rows)
        }
        PracticeTab::Links => {
            // Per-project Practice Links stored inside `practiceTool.projects[].links` (synced with WebView/Nano Q)
            let proj_links = crate::practice_projects::selected_project_links(s);
            let has_proj = !s.pt_project_sel.is_empty();
            let mut lcol = col().w_full().gap(8.0).child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        row()
                            .w(180.0)
                            .h(26.0)
                            .px(8.0)
                            .center_y()
                            .radius(5.0)
                            .fill(theme.input())
                            .border(1.0, theme.border())
                            .child(
                                text_input(&s.jam_practice_link_title, theme.ui_font(11.0, 400.0))
                                    .single_line()
                                    .label(tr("jam.linkTitle"))
                                    .placeholder(tr("jam.titleEGLessonTab"), theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.jam_practice_link_title),
                            ),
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
                                text_input(&s.jam_practice_link_url, theme.ui_font(11.0, 400.0))
                                    .single_line()
                                    .label(tr("jam.linkUrl"))
                                    .placeholder("https://…", theme.text_muted())
                                    .color(theme.text())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .on_edit(|s: &mut AppState| &mut s.jam_practice_link_url),
                            ),
                    )
                    .child(skinned_button(
                        "pt/lnk-add",
                        theme,
                        &s.assets,
                        ButtonLook::Primary,
                        Some("ui-plus"),
                        Some(tr("common.addLink")),
                        None,
                        26.0,
                        10.0,
                        !has_proj || s.jam_practice_link_url.text.trim().is_empty(),
                        |s| {
                            let raw_url = s.jam_practice_link_url.text.trim().to_string();

                            if !raw_url.is_empty() {
                                let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
                                    raw_url
                                } else {
                                    format!("https://{raw_url}")
                                };
                                let title = s.jam_practice_link_title.text.trim().to_string();
                                let title = if title.is_empty() { url.clone() } else { title };
                                s.add_practice_project_link(title, url);
                                s.jam_practice_link_title = crate::text_field::TextEdit::new("");
                                s.jam_practice_link_url = crate::text_field::TextEdit::new("");
                            }
                        },
                    )),
            );

            for (i, (lid, t, u)) in proj_links.iter().enumerate() {
                let u_open = u.clone();
                let t_rm = t.clone();
                let lid_rm = lid.clone();
                lcol = lcol.child(
                    row()
                        .key(format!("pt/lnk/{i}"))
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.card())
                        .border(1.0, theme.border())
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(t.as_str())
                                        .font(theme.ui_font(11.5, 600.0))
                                        .color(theme.text())
                                        .truncate(),
                                )
                                .child(
                                    text(u.as_str())
                                        .font(theme.ui_font(9.5, 400.0))
                                        .color(theme.text_muted())
                                        .truncate(),
                                ),
                        )
                        .child(skinned_button(
                            &format!("pt/lnk-open/{i}"),
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(tr("common.open3")),
                            None,
                            22.0,
                            10.0,
                            false,
                            move |s| s.proto.open_url(&u_open),
                        ))
                        .child(skinned_button(
                            &format!("pt/lnk-rm/{i}"),
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-trash"),
                            None,
                            Some(22.0),
                            22.0,
                            10.0,
                            false,
                            move |s| {
                                s.ask_confirm(
                                    tr("common.delete"),
                                    tr_args("practice.removeTheLinkFromThis", &[("link", &t_rm)]),
                                    tr("common.delete"),
                                    ConfirmAction::DeletePracticeLink(lid_rm.clone()),
                                );
                            },
                        )),
                );
            }

            if !has_proj {
                lcol = lcol.child(
                    text(tr("jam.saveOrSelectAPractice"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted()),
                );
            } else if proj_links.is_empty() {
                lcol = lcol.child(
                    text(tr("jam.pinReferenceVideosChordCharts"))
                        .font(theme.ui_font(11.0, 400.0))
                        .color(theme.text_muted()),
                );
            }

            lcol
        }
    };

    col()
        .key("pt/scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .padding(16.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .on_layout_tx(|s: &mut AppState, r, tx: &mut Tx| {
            s.practice_tab_sync.scroll_viewport = Some(r);
            s.sync_practice_tab_bounds();
            tx.live_only();
        })
        .child(practice_project_bar(s, theme))
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .radius(10.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            el().px(8.0)
                                .py(3.0)
                                .radius(6.0)
                                .fill(set_alpha(theme.text(), 0.06))
                                .child(
                                    text(if pt.title.is_empty() {
                                        tr("jam.noFileLoaded")
                                    } else {
                                        pt.title.as_str()
                                    })
                                    .font(theme.ui_font(11.0, 500.0))
                                    .color(theme.text_secondary())
                                    .truncate(),
                                ),
                        )
                        .child(spacer())
                        .child(skinned_button(
                            "pt/browse",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(tr("common.browseFile")),
                            None,
                            28.0,
                            11.0,
                            false,
                            |s| {
                                if !s.client.ext.practice.file_path.is_empty()
                                    && !s.client.ext.practice.saved_loops.is_empty()
                                {
                                    s.ask_confirm(
                                        tr("common.browseFile"),
                                        tr("common.discardUnsavedChanges"),
                                        tr("common.browseFile"),
                                        ConfirmAction::BrowsePracticeFile,
                                    );
                                } else {
                                    s.proto.practice_cmd("browsePracticeToolFile", json!({}));
                                }
                            },
                        )),
                )
                .child({
                    let dur = pt.duration_sec;
                    let mut wf = el()
                        .key("pt/waveform")
                        .w_full()
                        .h(wh)
                        .radius(8.0)
                        .fill(theme.input())
                        .border(1.0, theme.border())
                        .cursor(if dur > 0.01 { Cursor::Pointer } else { Cursor::Default })
                        .help(tr("jam.clickToSeekDragAcross"))
                        .on_layout_tx(|s: &mut AppState, r, tx| {
                            let mw = r[2].max(320.0);

                            if (s.dynamic_widths.get("pt_wave").copied().unwrap_or(0.0) - mw).abs() > 1.0 {
                                s.dynamic_widths.insert("pt_wave".to_string(), mw);
                            } else {
                                tx.live_only();
                            }
                        })
                        .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| {
                            if dur <= 0.01 {
                                return;
                            }

                            let w_now = d.w.max(1.0);

                            match d.phase {
                                Phase::Down => {
                                    let t = (d.x / w_now).clamp(0.0, 1.0) as f64;
                                    let sec = t * dur;
                                    d.data = d.x;
                                    s.pt_last_click_sec = Some(sec);
                                    s.client.ext.practice.position_sec = sec;
                                    s.proto.practice_cmd("seekPracticeToolFile", json!({ "seconds": sec }));
                                }
                                Phase::Move => {
                                    if (d.x - d.data).abs() > 8.0 {
                                        let t0 = (d.data.min(d.x) / w_now).clamp(0.0, 1.0) as f64;
                                        let t1 = (d.data.max(d.x) / w_now).clamp(0.0, 1.0) as f64;
                                        s.client.ext.practice.loop_start_sec = t0 * dur;
                                        s.client.ext.practice.loop_end_sec = t1 * dur;
                                    }
                                }
                                Phase::Up => {
                                    if (d.x - d.data).abs() > 8.0 {
                                        let a = s.client.ext.practice.loop_start_sec;
                                        let b = s.client.ext.practice.loop_end_sec;

                                        if b > a + 0.25 {
                                            s.client.ext.practice.looping = true;
                                            s.proto.practice_cmd(
                                                "setPracticeToolLoopRegion",
                                                json!({ "startSec": a, "endSec": b, "restart": false }),
                                            );
                                            s.proto
                                                .practice_cmd("setPracticeToolLooping", json!({ "enabled": true }));
                                        }
                                    }
                                }
                            }
                        })
                        .child(canvas(sh).w_full().h(wh));

                    if dur <= 0.01 {
                        wf = wf.child(
                            el().absolute(0.0, 0.0).w_full().h(wh).center().child(
                                text(tr("practice.dropAWavAiffOr"))
                                    .font(theme.ui_font(11.5, 400.0))
                                    .color(theme.text_muted()),
                            ),
                        );
                    }

                    if dur > 0.01
                        && let Some(mark_sec) = s.pt_last_click_sec
                    {
                        let mx = ((mark_sec / dur).clamp(0.0, 1.0) as f32) * ww;
                        wf = wf.child(
                            el().absolute((mx - 1.0).clamp(0.0, ww - 2.0), 0.0)
                                .w(2.0)
                                .h(wh)
                                .fill(set_alpha(theme.warning(), 0.75)),
                        );
                    }

                    if dur > 0.01 && pt.loop_end_sec > pt.loop_start_sec + 0.25 {
                        let ax = ((pt.loop_start_sec / dur).clamp(0.0, 1.0) as f32) * ww;
                        let bx = ((pt.loop_end_sec / dur).clamp(0.0, 1.0) as f32) * ww;
                        let a0 = pt.loop_start_sec;
                        let b0 = pt.loop_end_sec;
                        wf = wf
                            .child(
                                el().key("pt/loop-a-h")
                                    .absolute((ax - 6.0).clamp(0.0, ww - 12.0), 0.0)
                                    .size(12.0, wh)
                                    .cursor(Cursor::ResizeEw)
                                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                                        Phase::Down => d.data = a0 as f32,
                                        Phase::Move => {
                                            let hi = (s.client.ext.practice.loop_end_sec - 0.25).max(0.0);
                                            let na = ((d.data as f64) + (d.dx as f64 / ww.max(1.0) as f64) * dur)
                                                .clamp(0.0, hi);
                                            s.client.ext.practice.loop_start_sec = na;
                                        }
                                        Phase::Up => {
                                            let a = s.client.ext.practice.loop_start_sec;
                                            let b = s.client.ext.practice.loop_end_sec;
                                            s.proto.practice_cmd(
                                                "setPracticeToolLoopRegion",
                                                json!({ "startSec": a, "endSec": b, "restart": false }),
                                            );
                                        }
                                    }),
                            )
                            .child(
                                el().key("pt/loop-b-h")
                                    .absolute((bx - 6.0).clamp(0.0, ww - 12.0), 0.0)
                                    .size(12.0, wh)
                                    .cursor(Cursor::ResizeEw)
                                    .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                                        Phase::Down => d.data = b0 as f32,
                                        Phase::Move => {
                                            let lo = (s.client.ext.practice.loop_start_sec + 0.25).min(dur.max(0.0));
                                            let hi = dur.max(lo);
                                            let nb = ((d.data as f64) + (d.dx as f64 / ww.max(1.0) as f64) * dur)
                                                .clamp(lo, hi);
                                            s.client.ext.practice.loop_end_sec = nb;
                                        }
                                        Phase::Up => {
                                            let a = s.client.ext.practice.loop_start_sec;
                                            let b = s.client.ext.practice.loop_end_sec;
                                            s.proto.practice_cmd(
                                                "setPracticeToolLoopRegion",
                                                json!({ "startSec": a, "endSec": b, "restart": false }),
                                            );
                                        }
                                    }),
                            );
                    }

                    wf
                })
                .child(fit_row(s, "pt/transport", || {
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(skinned_button(
                            "pt/play",
                            theme,
                            &s.assets,
                            if playing {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Primary
                            },
                            Some(if playing { "ui-stop" } else { "ui-play" }),
                            Some(if playing { tr("common.pause") } else { tr("common.play") }),
                            None,
                            28.0,
                            11.0,
                            pt.file_path.is_empty(),
                            move |s| {
                                s.proto.practice_cmd(
                                    "setPracticeToolTransport",
                                    json!({ "action": if playing { "pause" } else { "play" } }),
                                );
                            },
                        ))
                        .child(skinned_button(
                            "pt/stop",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            Some("ui-stop"),
                            None,
                            Some(28.0),
                            28.0,
                            11.0,
                            pt.file_path.is_empty(),
                            |s| {
                                s.proto
                                    .practice_cmd("setPracticeToolTransport", json!({ "action": "stop" }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/back5",
                            theme,
                            &s.assets,
                            ButtonLook::Tool,
                            None,
                            Some(if pt.looping && pt.loop_end_sec > pt.loop_start_sec {
                                "↺ Loop Start"
                            } else if s.pt_last_click_sec.is_some() {
                                "↺ Jump Mark"
                            } else {
                                "↺ -5s"
                            }),
                            None,
                            26.0,
                            10.0,
                            pt.file_path.is_empty(),
                            |s| {
                                let target = if s.client.ext.practice.looping
                                    && s.client.ext.practice.loop_end_sec > s.client.ext.practice.loop_start_sec
                                {
                                    s.client.ext.practice.loop_start_sec
                                } else if let Some(m) = s.pt_last_click_sec {
                                    m
                                } else {
                                    let jump = s.client.ext.practice.jump_back_sec.max(1.0);
                                    (s.client.ext.practice.position_sec - jump).max(0.0)
                                };
                                s.client.ext.practice.position_sec = target;
                                s.proto
                                    .practice_cmd("seekPracticeToolFile", json!({ "seconds": target }));
                            },
                        ))
                        .child(skinned_button(
                            "pt/loop",
                            theme,
                            &s.assets,
                            if pt.looping {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            Some("ui-loop"),
                            Some(tr("common.loop")),
                            None,
                            26.0,
                            10.5,
                            pt.file_path.is_empty(),
                            |s| {
                                let en = !s.client.ext.practice.looping;
                                s.client.ext.practice.looping = en;
                                s.proto.practice_cmd("setPracticeToolLooping", json!({ "enabled": en }));
                            },
                        ))
                        .child(
                            text(format!(
                                "{} / {}",
                                fmt_mm_ss(pt.position_sec),
                                fmt_mm_ss(pt.duration_sec)
                            ))
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            skinned_button(
                                "pt/mix-btn",
                                theme,
                                &s.assets,
                                if s.pt_mix_open || pt.eq_enabled {
                                    ButtonLook::Active
                                } else {
                                    ButtonLook::Edged
                                },
                                Some("ui-sliders"),
                                Some(tr("common.mix")),
                                None,
                                26.0,
                                10.5,
                                false,
                                |s| {
                                    s.pt_mix_open = !s.pt_mix_open;
                                },
                            )
                            .help(tr("jam.backingTrackVolumeBalanceAnd")),
                        )
                        .child(skinned_button(
                            "pt/eq-btn",
                            theme,
                            &s.assets,
                            if pt.eq_enabled {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            Some("ui-eq-bars"),
                            Some(tr("common.eq")),
                            None,
                            26.0,
                            10.5,
                            false,
                            |s| {
                                s.practice_eq_modal_open = true;
                            },
                        ))
                }))
                .child(if s.pt_mix_open {
                    row()
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(16.0)
                        .center_y()
                        .flex_wrap()
                        .radius(6.0)
                        .fill(theme.surface())
                        .border(1.0, theme.border())
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(
                                    text(tr("jam.vol"))
                                        .font(theme.ui_font(9.0, 700.0))
                                        .color(theme.text_muted()),
                                )
                                .child(h_slider(
                                    "pt/vol",
                                    theme,
                                    110.0,
                                    PRACTICE_VOLUME.position(pt.gain),
                                    PRACTICE_VOLUME.position(PRACTICE_VOLUME.default),
                                    |s, n| {
                                        let g = PRACTICE_VOLUME.value_at(n);
                                        s.client.ext.practice.gain = g;
                                        s.proto.set_practice_tool_gain(g);
                                    },
                                ))
                                .child(
                                    text(format!("{:.0}%", pt.gain * 100.0))
                                        .font(theme.ui_font(10.0, 600.0))
                                        .color(theme.text_secondary()),
                                ),
                        )
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(
                                    text(tr("jam.bal"))
                                        .font(theme.ui_font(9.0, 700.0))
                                        .color(theme.text_muted()),
                                )
                                .child(h_slider(
                                    "pt/bal",
                                    theme,
                                    100.0,
                                    PRACTICE_BALANCE.position(pt.balance),
                                    PRACTICE_BALANCE.position(PRACTICE_BALANCE.default),
                                    |s, n| {
                                        let b = PRACTICE_BALANCE.value_at(n);
                                        s.client.ext.practice.balance = b;
                                        s.proto.set_practice_tool_balance(b);
                                    },
                                ))
                                .child(
                                    text(format!("{:+.0}%", pt.balance * 100.0))
                                        .font(theme.ui_font(10.0, 600.0))
                                        .color(theme.text_secondary()),
                                ),
                        )
                } else {
                    el()
                })
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .flex_wrap()
                        .child(
                            text(tr_args("jam.speed2", &[("speed", &format!("{:.0}", pt.speed * 100.0))]))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.accent()),
                        )
                        .child(h_slider(
                            "pt/spd-sl",
                            theme,
                            120.0,
                            PRACTICE_SPEED.position(pt.speed),
                            PRACTICE_SPEED.position(PRACTICE_SPEED.default),
                            |s, n| {
                                let r = (PRACTICE_SPEED.value_at(n) * 20.0).round() / 20.0;
                                s.client.ext.practice.speed = r;
                                s.proto.practice_cmd("setPracticeToolSpeed", json!({ "ratio": r }));
                            },
                        ))
                        .child(speed_chip(0.5, "50%"))
                        .child(speed_chip(0.75, "75%"))
                        .child(speed_chip(0.85, "85%"))
                        .child(speed_chip(1.0, "100%"))
                        .child(spacer())
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(
                                    text(tr_args(
                                        "jam.pitchSt",
                                        &[("ptPitchFine", &format!("{:+.1}", pt.pitch_st as f64 + s.pt_pitch_fine))],
                                    ))
                                    .font(theme.ui_font(9.5, 700.0))
                                    .color(theme.text_secondary()),
                                )
                                .child(skinned_button(
                                    "pt/p-",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("−1"),
                                    Some(24.0),
                                    24.0,
                                    10.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) - 1.0)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = ((clamped - clamped.trunc()) * 10.0).round() / 10.0;
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                ))
                                .child(skinned_button(
                                    "pt/pf-",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("-.1"),
                                    Some(26.0),
                                    24.0,
                                    9.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) - 0.1)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = clamped - clamped.trunc();
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                ))
                                .child(h_slider(
                                    "pt/pitch-sl",
                                    theme,
                                    86.0,
                                    PRACTICE_PITCH.position(pt.pitch_st as f64 + s.pt_pitch_fine),
                                    PRACTICE_PITCH.position(PRACTICE_PITCH.default),
                                    |s, n| {
                                        let p = PRACTICE_PITCH.value_at(n).round() as i32;
                                        s.pt_pitch_fine = 0.0;

                                        if p != s.client.ext.practice.pitch_st {
                                            s.client.ext.practice.pitch_st = p;
                                            s.proto.practice_cmd("setPracticeToolPitch", json!({ "semitones": p }));
                                        }
                                    },
                                ))
                                .child(skinned_button(
                                    "pt/pf+",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("+.1"),
                                    Some(26.0),
                                    24.0,
                                    9.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) + 0.1)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = clamped - clamped.trunc();
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                ))
                                .child(skinned_button(
                                    "pt/p+",
                                    theme,
                                    &s.assets,
                                    ButtonLook::Tool,
                                    None,
                                    Some("+1"),
                                    Some(24.0),
                                    24.0,
                                    10.0,
                                    false,
                                    |s| {
                                        let total = (((s.client.ext.practice.pitch_st as f64 + s.pt_pitch_fine) + 1.0)
                                            * 10.0)
                                            .round()
                                            / 10.0;
                                        let clamped = PRACTICE_PITCH.clamp(total);
                                        s.client.ext.practice.pitch_st = clamped.trunc() as i32;
                                        s.pt_pitch_fine = ((clamped - clamped.trunc()) * 10.0).round() / 10.0;
                                        s.proto
                                            .practice_cmd("setPracticeToolPitch", json!({ "semitones": clamped }));
                                    },
                                )),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .radius(10.0)
                .fill(theme.card())
                .border(1.0, theme.border())
                .child({
                    let mut sub_row = row()
                        .gap(6.0)
                        .child(sub_tab(PracticeTab::Loops, "ui-loop", tr("common.loops")))
                        .child(sub_tab(PracticeTab::Tablature, "ui-waveform", tr("common.tablature")));

                    if s.client.ext.feature_enabled("practiceStems") {
                        sub_row =
                            sub_row.child(sub_tab(PracticeTab::StemsAndBeat, "ui-sliders", tr("common.stemsBeat")));
                    }

                    sub_row.child(sub_tab(PracticeTab::Links, "ui-external", tr("common.links")))
                })
                .child(el().w_full().h(1.0).fill(theme.border()))
                .child(sub_body),
        )
}

/// Practice Tool 4-Band Backing Track EQ Modal (`practice-tool-eq-modal.html`), aligned with
/// the shared 920px `EqPanelBinding` layout of Global EQ (interactive curve + Q wings + 4 horizontal band cards).
pub fn build_practice_eq_modal_overlay(s: &AppState, theme: &Theme) -> El {
    if !s.practice_eq_modal_open {
        return el();
    }

    let pt = &s.client.ext.practice;
    let band_meta: [(&str, f64, f64, f64, f64); 4] = [
        (tr("common.low"), 20.0, 500.0, 100.0, 0.707),
        (tr("common.lowMid2"), 100.0, 2000.0, 400.0, 1.0),
        (tr("common.highMid2"), 500.0, 8000.0, 2000.0, 1.0),
        (tr("common.high"), 2000.0, 16000.0, 8000.0, 0.707),
    ];
    let card_w = s.fit_w(920.0);
    let narrow = s.is_narrow();
    let mut bands_row = row().w_full().justify_around().gap(8.0);

    if card_w < 860.0 {
        bands_row = bands_row.flex_wrap();
    }

    for (i, &(lbl, fmin, fmax, fdef, q_def)) in band_meta.iter().enumerate() {
        let g = pt.eq_bands_db[i];
        let f = pt.eq_freqs[i];
        let q = pt.eq_qs[i];
        let fn_ = ((f.max(fmin) / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let f_def_norm = ((fdef / fmin).ln() / (fmax / fmin).ln()).clamp(0.0, 1.0) as f32;
        let qn = ((q - 0.1) / 9.9).clamp(0.0, 1.0) as f32;
        let q_def_norm = ((q_def - 0.1) / 9.9).clamp(0.0, 1.0) as f32;
        let freq_txt = if f >= 1000.0 {
            format!("{:.1}kHz", f / 1000.0)
        } else {
            tr_args("app.hz", &[("freqHz", &format!("{:.0}", f))])
        };

        let knobs = row()
            .gap(8.0)
            .justify_center()
            .child(rotary_knob_editable(
                s,
                &format!("pteq/g/{i}"),
                theme,
                34.0,
                ((g + 12.0) / 24.0).clamp(0.0, 1.0) as f32,
                0.5,
                tr("common.gain"),
                &format!("{g:+.1}dB"),
                format!("{g:.1}"),
                None,
                move |s, n| {
                    s.client.ext.practice.eq_bands_db[i] = (-12.0 + (n as f64) * 24.0).clamp(-12.0, 12.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
                move |s, v| {
                    s.client.ext.practice.eq_bands_db[i] = v.clamp(-12.0, 12.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
            ))
            .child(rotary_knob_editable(
                s,
                &format!("pteq/f/{i}"),
                theme,
                28.0,
                fn_,
                f_def_norm,
                tr("common.freq"),
                &freq_txt,
                format!("{f:.0}"),
                None,
                move |s, n| {
                    s.client.ext.practice.eq_freqs[i] = fmin * (fmax / fmin).powf(n as f64);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
                move |s, v| {
                    s.client.ext.practice.eq_freqs[i] = v.clamp(fmin, fmax);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
            ))
            .child(rotary_knob_editable(
                s,
                &format!("pteq/q/{i}"),
                theme,
                26.0,
                qn,
                q_def_norm,
                "Q",
                &format!("{q:.2}"),
                format!("{q:.2}"),
                None,
                move |s, n| {
                    s.client.ext.practice.eq_qs[i] = (0.1 + (n as f64) * 9.9).clamp(0.1, 10.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
                move |s, v| {
                    s.client.ext.practice.eq_qs[i] = v.clamp(0.1, 10.0);
                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
            ));

        let mut head = row().w_full().h(28.0).center_y().justify_center().gap(8.0).child(
            text(lbl.to_uppercase())
                .font(theme.ui_font(10.5, 700.0).tracking(0.8))
                .color(theme.text_secondary()),
        );

        if i == 0 || i == 3 {
            let is_low = i == 0;
            let shape_val = if is_low { pt.eq_low_shape } else { pt.eq_high_shape };
            head = head.child(dropdown(
                &format!("pteq/sh/{i}"),
                s,
                theme,
                if shape_val >= 1 {
                    tr("common.bell")
                } else {
                    tr("common.shelf")
                },
                Some(90.0),
                26.0,
                vec![
                    DropdownItem::new(tr("common.shelf"), shape_val < 1),
                    DropdownItem::new(tr("common.bell"), shape_val >= 1),
                ],
                move |s, pick| {
                    let next = if pick == 1 { 1 } else { 0 };

                    if is_low {
                        s.client.ext.practice.eq_low_shape = next;
                    } else {
                        s.client.ext.practice.eq_high_shape = next;
                    }

                    s.proto.send_practice_eq(&s.client.ext.practice);
                },
            ));
        }

        let band_col = col()
            .items_center()
            .gap(10.0)
            .padding(10.0)
            .radius(8.0)
            .fill(theme.surface())
            .border(1.0, theme.border())
            .opacity(if pt.eq_enabled { 1.0 } else { 0.55 })
            .child(head)
            .child(el().w_full().h(1.0).fill(theme.border()))
            .child(knobs);

        bands_row = bands_row.child(if narrow {
            band_col.w_full()
        } else if card_w >= 860.0 {
            band_col.grow(1.0).min_w(0.0)
        } else {
            band_col
        });
    }

    let card = col()
        .key("pteq/card")
        .w(card_w)
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    text(tr("common.backingTrackEq"))
                        .font(theme.title_font(15.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "pteq/flat",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.resetFlat")),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.client.ext.practice.eq_bands_db = [0.0; 4];
                        s.client.ext.practice.eq_freqs = [100.0, 400.0, 2000.0, 8000.0];
                        s.client.ext.practice.eq_qs = [0.707, 1.0, 1.0, 0.707];
                        s.client.ext.practice.eq_low_shape = 0;
                        s.client.ext.practice.eq_high_shape = 0;
                        s.proto.send_practice_eq(&s.client.ext.practice);
                        s.proto.practice_project_action(json!({ "action": "resetEq" }));
                    },
                ))
                .child(toggle_switch("pteq/en", theme, pt.eq_enabled, true, |s| {
                    s.client.ext.practice.eq_enabled = !s.client.ext.practice.eq_enabled;
                    s.proto.send_practice_eq(&s.client.ext.practice);
                }))
                .child(skinned_button(
                    "pteq/x",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    14.0,
                    false,
                    |s| {
                        s.practice_eq_modal_open = false;
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text(tr_upper("common.eqCurve"))
                                .font(theme.ui_font(9.5, 700.0).tracking(0.8))
                                .color(theme.modal_text_secondary()),
                        )
                        .child(spacer())
                        .child(
                            text("±12 dB")
                                .font(theme.ui_font(9.5, 600.0))
                                .color(theme.modal_text_muted()),
                        ),
                )
                .child(crate::ui::plots::build_practice_eq_plot(s, theme)),
        )
        .child(
            col()
                .w_full()
                .gap(10.0)
                .padding(12.0)
                .radius(10.0)
                .fill(theme.modal_bg_raised())
                .border(1.0, theme.modal_border())
                .items_center()
                .child(
                    text(tr_upper("common.parametricEq"))
                        .font(theme.ui_font(11.0, 700.0).tracking(1.1))
                        .color(theme.modal_text()),
                )
                .child(bands_row),
        );

    el().key("pteq/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| s.practice_eq_modal_open = false)
        .child(card)
}

/// Riff Capture & Trim Modal (`riff-capture-modal.html`).
pub fn build_riff_capture_modal_overlay(s: &AppState, theme: &Theme) -> El {
    let c = &s.client.ext.riffs.capture;
    let is_editing = !c.editing_riff_id.is_empty();
    let wf_w = s.fit_w(520.0) - 36.0;
    let wf_h = 68.0_f32;
    let mid = wf_h * 0.5;
    let sr = c.start_ratio.clamp(0.0, 0.99);
    let er = c.end_ratio.clamp(sr + 0.01, 1.0);
    let sx = (sr as f32) * wf_w;
    let ex = (er as f32) * wf_w;

    let mut wsh = Shape::new().view_box(wf_w, wf_h);
    wsh = wsh.line(
        [0.0, mid],
        [wf_w, mid],
        1.0,
        LineCap::Butt,
        set_alpha(theme.text(), 0.14),
    );

    if !c.waveform_peaks.is_empty() {
        let n = c.waveform_peaks.len().max(1);

        for (i, &pk) in c.waveform_peaks.iter().enumerate() {
            let x = (i as f32 / n as f32) * wf_w;
            let amp = pk.clamp(0.0, 1.0) * (wf_h * 0.44);
            let inside = x >= sx && x <= ex;
            wsh = wsh.line(
                [x, mid - amp],
                [x, mid + amp],
                1.6,
                LineCap::Butt,
                if inside {
                    theme.accent()
                } else {
                    set_alpha(theme.text_muted(), 0.32)
                },
            );
        }
    }

    if sx > 0.5 {
        wsh = wsh.fill(vec![[0.0, 0.0], [sx, 0.0], [sx, wf_h], [0.0, wf_h]], argb(0x66000000));
    }

    if ex < wf_w - 0.5 {
        wsh = wsh.fill(vec![[ex, 0.0], [wf_w, 0.0], [wf_w, wf_h], [ex, wf_h]], argb(0x66000000));
    }

    wsh = wsh.line([sx, 0.0], [sx, wf_h], 2.0, LineCap::Butt, theme.accent());
    wsh = wsh.line([ex, 0.0], [ex, wf_h], 2.0, LineCap::Butt, theme.accent());

    let trim_wf = el()
        .w(wf_w)
        .h(wf_h)
        .radius(6.0)
        .clip_rounded(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(canvas(wsh).size(wf_w, wf_h))
        .child(
            el().key("rcap/trim-start")
                .absolute((sx - 6.0).clamp(0.0, wf_w - 12.0), 0.0)
                .size(12.0, wf_h)
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        d.data = sr as f32;
                    }
                    Phase::Move => {
                        let hi = (s.client.ext.riffs.capture.end_ratio - 0.01).max(0.0);
                        let nr = (d.data as f64 + (d.dx / wf_w.max(1.0)) as f64).clamp(0.0, hi);
                        s.client.ext.riffs.capture.start_ratio = nr;
                    }
                    Phase::Up => {
                        let sr_now = s.client.ext.riffs.capture.start_ratio;
                        let er_now = s.client.ext.riffs.capture.end_ratio;
                        let rep = s.jam_riff_repeat;
                        s.proto.send(
                            "setRiffPreviewRegion",
                            json!({ "startRatio": sr_now, "endRatio": er_now, "repeat": rep }),
                        );
                    }
                })
                .child(
                    el().absolute(4.0, 4.0)
                        .size(4.0, wf_h - 8.0)
                        .radius(2.0)
                        .fill(theme.accent()),
                ),
        )
        .child(
            el().key("rcap/trim-end")
                .absolute((ex - 6.0).clamp(0.0, wf_w - 12.0), 0.0)
                .size(12.0, wf_h)
                .cursor(Cursor::ResizeEw)
                .on_drag(move |s: &mut AppState, d: &mut Drag, _tx: &mut Tx| match d.phase {
                    Phase::Down => {
                        d.data = er as f32;
                    }
                    Phase::Move => {
                        let lo = (s.client.ext.riffs.capture.start_ratio + 0.01).min(1.0);
                        let nr = (d.data as f64 + (d.dx / wf_w.max(1.0)) as f64).clamp(lo, 1.0);
                        s.client.ext.riffs.capture.end_ratio = nr;
                    }
                    Phase::Up => {
                        let sr_now = s.client.ext.riffs.capture.start_ratio;
                        let er_now = s.client.ext.riffs.capture.end_ratio;
                        let rep = s.jam_riff_repeat;
                        s.proto.send(
                            "setRiffPreviewRegion",
                            json!({ "startRatio": sr_now, "endRatio": er_now, "repeat": rep }),
                        );
                    }
                })
                .child(
                    el().absolute(4.0, 4.0)
                        .size(4.0, wf_h - 8.0)
                        .radius(2.0)
                        .fill(theme.accent()),
                ),
        );

    let trim_sec_a = sr * c.full_duration_sec;
    let trim_sec_b = er * c.full_duration_sec;

    let card = col()
        .key("riff-cap/card")
        .w(s.fit_w(520.0))
        .max_h(s.dialog_room())
        .scroll(ScrollSpec::default())
        .padding(18.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(14.0, 36.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(if is_editing {
                        tr("common.editRiff")
                    } else {
                        tr("jam.recordNewRiff")
                    })
                    .font(theme.title_font(14.5))
                    .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "rcap/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(26.0),
                    26.0,
                    13.0,
                    false,
                    |s| {
                        if s.client.ext.riffs.capture.active || s.client.ext.riffs.capture.armed {
                            s.proto.send("stopRiffCapture", json!({ "canceled": true }));
                        }

                        s.proto.stop_demo_audio();
                        s.close_all_popovers();
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .flex_wrap()
                .child(
                    skinned_button(
                        "rcap/sync-metro",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        narrow_icon("ui-metronome"),
                        Some("↩ Metro"),
                        None,
                        24.0,
                        9.5,
                        false,
                        |s| {
                            let m = &s.client.ext.metronome;
                            s.client.ext.riffs.capture.tempo_bpm = m.bpm.clamp(30.0, 300.0);
                            s.client.ext.riffs.capture.time_sig_num = m.time_sig_num.max(1);
                            s.client.ext.riffs.capture.time_sig_den = m.time_sig_den.max(1);
                            s.client.set_toast(tr("jam.syncedTempoMeterFromMetronome"));
                        },
                    )
                    .help(tr("jam.copyBpmAndTimeSignature")),
                )
                .child(
                    text("BPM")
                        .font(theme.ui_font(9.5, 700.0))
                        .color(theme.modal_text_muted()),
                )
                .child(skinned_button(
                    "rcap/bpm-",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("−5"),
                    Some(28.0),
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.client.ext.riffs.capture.tempo_bpm =
                            (s.client.ext.riffs.capture.tempo_bpm - 5.0).clamp(30.0, 300.0);
                    },
                ))
                .child({
                    let bk = "rcap/bpm-num".to_string();

                    if s.editing_knob.as_ref().is_some_and(|k| k.key == bk) {
                        let ed = &s.editing_knob.as_ref().unwrap().edit;
                        el().w(48.0)
                            .h(22.0)
                            .px(4.0)
                            .center_y()
                            .radius(4.0)
                            .fill(theme.input())
                            .border(1.0, theme.accent())
                            .child(
                                text_input(ed, theme.ui_font(11.0, 700.0))
                                    .single_line()
                                    .label(tr("jam.exactCaptureBpm"))
                                    .color(theme.accent())
                                    .w(40.0)
                                    .autofocus()
                                    .on_edit(|s: &mut AppState| {
                                        if let Some(k) = &mut s.editing_knob {
                                            &mut k.edit
                                        } else {
                                            &mut s.knob_edit_dummy
                                        }
                                    })
                                    .on_submit(|s: &mut AppState, _tx| {
                                        if let Some(k) = s.editing_knob.take()
                                            && let Ok(v) = k.edit.text.trim().parse::<f64>()
                                            && v.is_finite()
                                        {
                                            s.client.ext.riffs.capture.tempo_bpm = v.clamp(30.0, 300.0);
                                        }
                                    })
                                    .on_focus_lost(|s: &mut AppState, _tx| {
                                        if let Some(k) = s.editing_knob.take()
                                            && let Ok(v) = k.edit.text.trim().parse::<f64>()
                                            && v.is_finite()
                                        {
                                            s.client.ext.riffs.capture.tempo_bpm = v.clamp(30.0, 300.0);
                                        }
                                    }),
                            )
                    } else {
                        let cur_b = format!("{:.0}", c.tempo_bpm);
                        el().key("rcap/bpm-disp")
                            .px(4.0)
                            .py(2.0)
                            .radius(4.0)
                            .hover_fill(set_alpha(theme.modal_text(), 0.08))
                            .cursor(Cursor::Text)
                            .help(tr("jam.clickToTypeExactBpm"))
                            .on_press(move |s: &mut AppState| {
                                s.editing_knob = Some(crate::app_state::KnobValueEdit {
                                    key: bk.clone(),
                                    edit: crate::text_field::TextEdit::new(&cur_b),
                                });
                            })
                            .child(
                                text(format!("{:.0}", c.tempo_bpm))
                                    .font(theme.ui_font(12.0, 700.0))
                                    .color(theme.accent()),
                            )
                    }
                })
                .child(skinned_button(
                    "rcap/bpm+",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("+5"),
                    Some(28.0),
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.client.ext.riffs.capture.tempo_bpm =
                            (s.client.ext.riffs.capture.tempo_bpm + 5.0).clamp(30.0, 300.0);
                    },
                ))
                .child(if !is_editing {
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(tr_upper("common.countIn"))
                                .font(theme.ui_font(9.5, 700.0))
                                .color(theme.modal_text_muted()),
                        )
                        .child(skinned_button(
                            "rcap/ci",
                            theme,
                            &s.assets,
                            ButtonLook::Edged,
                            None,
                            Some(&format!("{}", c.count_in_bars)),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.client.ext.riffs.capture.count_in_bars =
                                    (s.client.ext.riffs.capture.count_in_bars + 1) % 3;
                            },
                        ))
                        .child(skinned_button(
                            "rcap/click",
                            theme,
                            &s.assets,
                            if c.click_enabled {
                                ButtonLook::Active
                            } else {
                                ButtonLook::Edged
                            },
                            None,
                            Some(tr("common.click")),
                            None,
                            24.0,
                            10.0,
                            false,
                            |s| {
                                s.client.ext.riffs.capture.click_enabled = !s.client.ext.riffs.capture.click_enabled;
                            },
                        ))
                        .child(
                            skinned_button(
                                "rcap/pat",
                                theme,
                                &s.assets,
                                ButtonLook::Edged,
                                None,
                                Some(if s.riff_cap_pattern_type == "drum" {
                                    tr("jam.drum")
                                } else {
                                    tr("common.metronome")
                                }),
                                None,
                                24.0,
                                9.5,
                                false,
                                |s| {
                                    s.riff_cap_pattern_type = if s.riff_cap_pattern_type == "drum" {
                                        "click".to_string()
                                    } else {
                                        "drum".to_string()
                                    };
                                },
                            )
                            .help(tr("jam.toggleClickVsDrumRhythm")),
                        )
                } else {
                    el()
                })
                .child(skinned_button(
                    "rcap/ts",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(&format!("{}/{}", c.time_sig_num, c.time_sig_den)),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        let cur = (
                            s.client.ext.riffs.capture.time_sig_num,
                            s.client.ext.riffs.capture.time_sig_den,
                        );

                        let (nn, nd) = match cur {
                            (4, 4) => (3, 4),
                            (3, 4) => (6, 8),
                            (6, 8) => (5, 4),
                            (5, 4) => (7, 8),
                            (7, 8) => (12, 8),
                            _ => (4, 4),
                        };

                        s.client.ext.riffs.capture.time_sig_num = nn;
                        s.client.ext.riffs.capture.time_sig_den = nd;
                    },
                ))
                .child(skinned_button(
                    "rcap/rep",
                    theme,
                    &s.assets,
                    if s.jam_riff_repeat {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    Some("ui-loop"),
                    Some(tr("common.repeat")),
                    None,
                    24.0,
                    10.0,
                    false,
                    |s| {
                        s.jam_riff_repeat = !s.jam_riff_repeat;
                    },
                )),
        )
        .child(trim_wf)
        .child(fit_row(s, "rcap/trim", || {
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(tr_args(
                        "jam.trimSS",
                        &[
                            ("start", &format!("{:.2}", trim_sec_a)),
                            ("end", &format!("{:.2}", trim_sec_b)),
                            ("startPercent", &format!("{:.0}", sr * 100.0)),
                            ("endPercent", &format!("{:.0}", er * 100.0)),
                        ],
                    ))
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.modal_text_secondary()),
                )
                .child(spacer())
                .child(if !is_editing {
                    skinned_button(
                        "rcap/trim-apply",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("jam.cropAudio")),
                        None,
                        22.0,
                        9.5,
                        !c.has_audio || (sr <= 0.001 && er >= 0.999),
                        move |s| {
                            s.proto
                                .send("trimCapturedRiff", json!({ "startRatio": sr, "endRatio": er }));
                        },
                    )
                } else {
                    el()
                })
                .child(skinned_button(
                    "rcap/trim-rst",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some(tr("jam.resetTrim")),
                    None,
                    22.0,
                    9.5,
                    false,
                    |s| {
                        s.client.ext.riffs.capture.start_ratio = 0.0;
                        s.client.ext.riffs.capture.end_ratio = 1.0;
                    },
                ))
        }))
        .child(fit_row(s, "rcap/transport", || {
            let edit_tid = c.editing_take_id.clone();
            row()
                .gap(8.0)
                .center_y()
                .child(if !is_editing {
                    skinned_button(
                        "rcap/rec",
                        theme,
                        &s.assets,
                        if c.active || c.armed {
                            ButtonLook::Unsaved
                        } else {
                            ButtonLook::Primary
                        },
                        None,
                        Some(if c.active {
                            "■ Stop"
                        } else if c.armed {
                            tr("jam.armed")
                        } else {
                            "● Record"
                        }),
                        None,
                        28.0,
                        11.5,
                        false,
                        |s| {
                            let active = s.client.ext.riffs.capture.active || s.client.ext.riffs.capture.armed;

                            if active {
                                s.proto.send("stopRiffCapture", json!({ "canceled": false }));
                            } else {
                                let c = &s.client.ext.riffs.capture;
                                s.proto.send(
                                    "armRiffCapture",
                                    json!({
                                        "tempoBpm": c.tempo_bpm,
                                        "timeSigNum": c.time_sig_num,
                                        "timeSigDen": c.time_sig_den,
                                        "bars": 64,
                                        "countInBars": c.count_in_bars,
                                        "metronomeClickEnabled": c.click_enabled,
                                        "patternType": s.riff_cap_pattern_type,
                                    }),
                                );
                            }
                        },
                    )
                } else {
                    let rates = ui_shared::RENDER_SAMPLE_RATES;
                    let cur_sr = s.jam_riff_export_rate;
                    let cur = rates.iter().find(|r| r.value == cur_sr).unwrap_or(&rates[0]);
                    let cur_lbl = tr_args("jam.export", &[("label", &tr_text(cur.label))]);
                    dropdown(
                        "rcap/exp-sr",
                        s,
                        theme,
                        &cur_lbl,
                        Some(164.0),
                        28.0,
                        rates
                            .iter()
                            .map(|r| {
                                DropdownItem::new(
                                    tr_args("jam.export", &[("label", &tr_text(r.label))]),
                                    r.value == cur.value,
                                )
                            })
                            .collect(),
                        move |s, i| {
                            s.jam_riff_export_rate = rates.get(i).map_or(0, |r| r.value);
                        },
                    )
                })
                .child(spacer())
                .child(skinned_button(
                    "rcap/prev",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-play"),
                    Some(tr("common.preview")),
                    None,
                    28.0,
                    11.0,
                    !c.has_audio && !is_editing,
                    move |s| {
                        let rep = s.jam_riff_repeat;

                        if is_editing && !edit_tid.is_empty() {
                            s.client.ext.riffs.playing_take_id = edit_tid.clone();
                            s.proto.send(
                                "previewRiffTake",
                                json!({
                                    "takeId": edit_tid,
                                    "useRiffPreset": s.client.ext.riffs.use_preset_on_playback,
                                    "startRatio": sr,
                                    "endRatio": er,
                                    "repeat": rep,
                                }),
                            );
                        } else {
                            s.proto.send(
                                "previewCapturedRiff",
                                json!({ "startRatio": sr, "endRatio": er, "repeat": rep }),
                            );
                        }
                    },
                ))
        }))
        .child(
            row()
                .w_full()
                .h(30.0)
                .px(10.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.jam_riff_save_title, theme.ui_font(12.0, 500.0))
                        .single_line()
                        .label(tr("jam.riffTitle"))
                        .placeholder(tr("jam.riffTitle2"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.jam_riff_save_title),
                ),
        )
        .child({
            let mut sug: Vec<String> = vec![
                "riff".to_string(),
                "solo".to_string(),
                "clean".to_string(),
                "heavy".to_string(),
                "acoustic".to_string(),
                "blues".to_string(),
                "metal".to_string(),
                "groove".to_string(),
            ];

            for r in &s.client.ext.riffs.riffs {
                for t in &r.tags {
                    if !sug.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                        sug.push(t.clone());
                    }
                }
            }

            tag_pill_input(
                "rcap/tags",
                theme,
                &s.assets,
                &s.riff_save_tag_list,
                &sug,
                &s.riff_save_tags,
                tr("jam.addTagPressEnter"),
                |s| &mut s.riff_save_tags,
                |s, tag| {
                    if !s.riff_save_tag_list.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                        s.riff_save_tag_list.push(tag);
                    }
                },
                |s, tag| {
                    s.riff_save_tag_list.retain(|t| !t.eq_ignore_ascii_case(&tag));
                },
            )
        })
        .child(
            row()
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.riff_save_notes, theme.ui_font(11.0, 400.0))
                        .single_line()
                        .label(tr("jam.riffNotes"))
                        .placeholder(tr("jam.notes"), theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.riff_save_notes),
                ),
        )
        .child({
            let cur_pid = if !s.jam_riff_edit_preset_id.is_empty() {
                s.jam_riff_edit_preset_id.clone()
            } else {
                s.client.active_preset_id.clone()
            };
            let pname = s
                .client
                .preset_list
                .iter()
                .find(|p| p.id == cur_pid)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| {
                    if cur_pid.is_empty() {
                        tr("jam.noPresetLinked").to_string()
                    } else {
                        cur_pid.clone()
                    }
                });
            let preset_ids: Vec<String> = s.client.preset_list.iter().map(|p| p.id.clone()).collect();
            let preset_items: Vec<DropdownItem> = s
                .client
                .preset_list
                .iter()
                .map(|p| DropdownItem::new(p.name.as_str(), p.id == cur_pid))
                .collect();
            let pid_load = cur_pid.clone();
            let pname_load = pname.clone();
            fit_row(s, "rcap/preset", || {
                row()
                    .px(8.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(
                        text(tr_upper("common.preset"))
                            .font(theme.ui_font(8.5, 700.0))
                            .color(theme.modal_text_muted()),
                    )
                    .child(dropdown(
                        "rcap/preset-dd",
                        s,
                        theme,
                        &pname,
                        Some(210.0),
                        24.0,
                        preset_items,
                        move |s, i| {
                            if let Some(pid) = preset_ids.get(i) {
                                s.jam_riff_edit_preset_id = pid.clone();
                            }
                        },
                    ))
                    .child(skinned_button(
                        "rcap/use-active",
                        theme,
                        &s.assets,
                        ButtonLook::Tool,
                        None,
                        Some(tr("common.useActive")),
                        None,
                        22.0,
                        9.5,
                        s.client.active_preset_id.is_empty(),
                        |s| {
                            s.jam_riff_edit_preset_id = s.client.active_preset_id.clone();
                        },
                    ))
                    .child(spacer())
                    .child(skinned_button(
                        "rcap/load-preset",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        Some("ui-play"),
                        Some(tr("common.load")),
                        None,
                        22.0,
                        9.5,
                        pid_load.is_empty(),
                        move |s| {
                            s.proto.load_preset(&pid_load);
                            s.client
                                .set_toast(tr_args("jam.loadedPreset", &[("pnameLoad", &pname_load)]));
                        },
                    ))
            })
        })
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.jam_riff_edit_categories, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("common.categories"))
                                .placeholder(tr("jam.categoriesEGVerseChorus"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_riff_edit_categories),
                        ),
                )
                .child(
                    row()
                        .grow(1.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.jam_riff_edit_song, theme.ui_font(11.0, 400.0))
                                .single_line()
                                .label(tr("jam.songTitle"))
                                .placeholder(tr("jam.usedInSong"), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .grow(1.0)
                                .min_w(0.0)
                                .on_edit(|s: &mut AppState| &mut s.jam_riff_edit_song),
                        ),
                )
                .child(skinned_button(
                    "rcap/fav-t",
                    theme,
                    &s.assets,
                    if s.jam_riff_edit_favorite {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Tool
                    },
                    Some(if s.jam_riff_edit_favorite {
                        "ui-heart-filled"
                    } else {
                        "ui-heart"
                    }),
                    None,
                    Some(26.0),
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.jam_riff_edit_favorite = !s.jam_riff_edit_favorite;
                    },
                ))
                .child(skinned_button(
                    "rcap/used-t",
                    theme,
                    &s.assets,
                    if s.jam_riff_edit_used {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Edged
                    },
                    None,
                    Some(if s.jam_riff_edit_used {
                        tr("common.used")
                    } else {
                        tr("common.unused")
                    }),
                    None,
                    26.0,
                    9.5,
                    false,
                    |s| {
                        s.jam_riff_edit_used = !s.jam_riff_edit_used;
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(skinned_button(
                    "rcap/cancel",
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
                        if s.client.ext.riffs.capture.active || s.client.ext.riffs.capture.armed {
                            s.proto.send("stopRiffCapture", json!({ "canceled": true }));
                        }

                        s.proto.stop_demo_audio();
                        s.close_all_popovers();
                    },
                ))
                .child(skinned_button(
                    "rcap/save",
                    theme,
                    &s.assets,
                    ButtonLook::Primary,
                    Some("ui-save"),
                    Some(if is_editing {
                        tr("jam.updateRiff")
                    } else {
                        tr("common.saveRiff")
                    }),
                    None,
                    28.0,
                    11.5,
                    !c.has_audio && !is_editing,
                    move |s| {
                        let title = s.jam_riff_save_title.text.trim().to_string();
                        let mut tags = s.riff_save_tag_list.clone();

                        for extra in s
                            .riff_save_tags
                            .text
                            .split(',')
                            .map(|x| x.trim())
                            .filter(|x| !x.is_empty())
                        {
                            if !tags.iter().any(|t| t.eq_ignore_ascii_case(extra)) {
                                tags.push(extra.to_string());
                            }
                        }

                        let cats: Vec<String> = s
                            .jam_riff_edit_categories
                            .text
                            .split(',')
                            .map(|x| x.trim().to_string())
                            .filter(|x| !x.is_empty())
                            .collect();
                        let notes = s.riff_save_notes.text.trim().to_string();
                        let song = s.jam_riff_edit_song.text.trim().to_string();
                        let fav = s.jam_riff_edit_favorite;
                        let used = s.jam_riff_edit_used || !song.is_empty();
                        let chosen_pid = if !s.jam_riff_edit_preset_id.is_empty() {
                            s.jam_riff_edit_preset_id.clone()
                        } else {
                            s.client.active_preset_id.clone()
                        };
                        let chosen_pname = s
                            .client
                            .preset_list
                            .iter()
                            .find(|p| p.id == chosen_pid)
                            .map(|p| p.name.clone())
                            .unwrap_or_else(|| s.client.preset_title());
                        let cap = &s.client.ext.riffs.capture;

                        if !cap.editing_riff_id.is_empty() {
                            s.proto.send(
                                "updateRiff",
                                json!({
                                    "riffId": cap.editing_riff_id,
                                    "takeId": cap.editing_take_id,
                                    "title": if title.is_empty() { "Untitled Riff" } else { &title },
                                    "categories": cats,
                                    "tags": tags,
                                    "notes": notes,
                                    "favorite": fav,
                                    "used": used,
                                    "usedSongTitle": song,
                                    "tempoBpm": cap.tempo_bpm,
                                    "timeSigNum": cap.time_sig_num,
                                    "timeSigDen": cap.time_sig_den,
                                    "presetId": chosen_pid,
                                    "presetName": chosen_pname,
                                    "trimStartRatio": cap.start_ratio,
                                    "trimEndRatio": cap.end_ratio,
                                }),
                            );
                        } else {
                            s.proto.send(
                                "saveRiffTake",
                                json!({
                                    "title": if title.is_empty() { "New Riff" } else { &title },
                                    "categories": cats,
                                    "tags": tags,
                                    "notes": notes,
                                    "favorite": fav,
                                    "used": used,
                                    "usedSongTitle": song,
                                    "tempoBpm": cap.tempo_bpm,
                                    "timeSigNum": cap.time_sig_num,
                                    "timeSigDen": cap.time_sig_den,
                                    "bars": 64,
                                    "metronomeClickEnabled": cap.click_enabled,
                                    "presetId": chosen_pid,
                                    "presetName": chosen_pname,
                                    "trimStartRatio": cap.start_ratio,
                                    "trimEndRatio": cap.end_ratio,
                                }),
                            );
                        }

                        s.close_all_popovers();
                    },
                )),
        );

    el().key("riff-cap/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(argb(0xB3000000))
        .on_press(|s: &mut AppState| {
            let cap = &s.client.ext.riffs.capture;
            let has_unsaved = !cap.editing_riff_id.is_empty()
                || !cap.take_id.is_empty()
                || !s.jam_riff_save_title.text.trim().is_empty()
                || !s.jam_riff_edit_categories.text.trim().is_empty();

            if has_unsaved {
                s.ask_confirm(
                    tr("common.unsavedChanges"),
                    tr("common.discardUnsavedChanges"),
                    tr("common.discard"),
                    crate::app_state::ConfirmAction::DiscardRiffEdit,
                );
            } else {
                if cap.active || cap.armed {
                    s.proto.send("stopRiffCapture", json!({ "canceled": true }));
                }

                s.proto.stop_demo_audio();
                s.close_all_popovers();
            }
        })
        .child(card)
}

#[cfg(test)]
mod practice_loop_tests {
    use super::*;

    #[test]
    fn play_practice_loop_from_start_activates_and_rewinds_loop() {
        let mut s = AppState::for_tests();
        {
            let pt = &mut s.client.ext.practice;
            pt.file_path = "C:/Music/song.wav".into();
            pt.duration_sec = 120.0;
            pt.position_sec = 42.0;
            pt.saved_loops.push(PracticeLoopItem {
                id: "loop-1".into(),
                name: "Solo".into(),
                start_sec: 12.5,
                end_sec: 24.0,
                settings: Some(crate::model_ext::PracticeLoopSettings {
                    gain: 1.2,
                    balance: -0.25,
                    speed: 0.75,
                    pitch_semitones: -2.0,
                }),
            });
        }
        s.pt_last_click_sec = Some(30.0);
        s.pt_editing_loop_idx = Some(0);

        play_practice_loop_from_start(&mut s, 0);

        let pt = &s.client.ext.practice;
        assert_eq!(pt.active_loop_idx, Some(0));
        assert!(pt.looping);
        assert!((pt.loop_start_sec - 12.5).abs() < 1e-6);
        assert!((pt.loop_end_sec - 24.0).abs() < 1e-6);
        assert!((pt.position_sec - 12.5).abs() < 1e-6);
        assert!((pt.speed - 0.75).abs() < 1e-6);
        assert_eq!(pt.pitch_st, -2);
        assert!(s.pt_last_click_sec.is_none());
        assert!(s.pt_editing_loop_idx.is_none());
    }
}

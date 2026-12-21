use super::*;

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

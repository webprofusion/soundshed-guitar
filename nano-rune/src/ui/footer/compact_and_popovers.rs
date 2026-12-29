use super::*;
use crate::ui::{presets::menu_row, scroll_bar::ScrollBar};

/// Compact 36 px footer.
pub fn build_compact_footer(s: &AppState, theme: &Theme) -> El {
    let choices = demo_clip_choices(s);
    let ids: Vec<String> = choices.iter().map(|(id, _)| id.clone()).collect();
    let bpm_label = tr_args("common.bpm", &[("tempo", &fmt_bpm(s.client.ext.metronome.bpm))]);
    let fit = CompactFit::new(
        s.compact_strip_width(),
        !s.has_nav_rail(),
        s.footer_record_shown(),
        label_width(&bpm_label) + 20.0,
        label_width(tr("app.options")) + 20.0,
    );
    let clip_dd = dropdown(
        "cft/demo-clip",
        s,
        theme,
        &demo_clip_label(s),
        Some(fit.clip_w),
        24.0,
        choices
            .iter()
            .map(|(id, l)| DropdownItem::new(l.as_str(), *id == s.client.active_demo_clip_id))
            .collect(),
        move |s, i| {
            if let Some(id) = ids.get(i) {
                select_demo_clip(s, id.clone());
            }
        },
    )
    .help(tr("presets.selectDemoAudio"));

    let bar = row()
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(clip_dd)
        .child(
            skinned_button(
                "cft/play",
                theme,
                &s.assets,
                if s.client.demo_playing {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some(demo_play_face(s).0),
                None,
                Some(24.0),
                24.0,
                11.5,
                false,
                |s| s.proto.toggle_demo_play(&mut s.client),
            )
            .help(demo_play_face(s).1),
        )
        .children(fit.has(CompactItem::Undo).then(|| {
            skinned_button(
                "cft/undo",
                theme,
                &s.assets,
                ButtonLook::Tool,
                Some("ui-undo"),
                None,
                Some(24.0),
                24.0,
                11.5,
                s.client.chain_history.undo_stack.is_empty(),
                |s| s.undo_chain(),
            )
            .help(s.undo_help())
        }))
        // Riff capture is part of the Riff Library, so it goes when that feature is off (as the full footer).
        .children(fit.has(CompactItem::Record).then(|| {
            record_anchor(
                skinned_button(
                    "cft/rec",
                    theme,
                    &s.assets,
                    if s.jam_riff_capture_open {
                        ButtonLook::Unsaved
                    } else if s.record_menu_open {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Tool
                    },
                    Some(super::record_menu::icon(s)),
                    None,
                    Some(24.0),
                    24.0,
                    11.0,
                    false,
                    |s| s.press_footer_record(),
                )
                .help(s.footer_record_help()),
                super::record_menu::ANCHOR,
            )
        }))
        .children(fit.has(CompactItem::Setlists).then(|| {
            skinned_button(
                "cft/setlists",
                theme,
                &s.assets,
                if s.page == Page::Setlist {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some("ui-pads"),
                None,
                Some(24.0),
                24.0,
                12.0,
                false,
                |s| {
                    s.close_all_popovers();
                    s.page = if s.page == Page::Setlist {
                        Page::Chain
                    } else {
                        Page::Setlist
                    };
                },
            )
            .help(tr("app.tipSetlists"))
        }))
        .child(spacer())
        .children(fit.has(CompactItem::Tempo).then(|| {
            let metro_editable = s.client.ext.metronome.editable;
            record_anchor(
                skinned_button(
                    "cft/bpm",
                    theme,
                    &s.assets,
                    if s.bpm_popover_open {
                        ButtonLook::Active
                    } else {
                        ButtonLook::Tool
                    },
                    None,
                    Some(&bpm_label),
                    None,
                    24.0,
                    10.5,
                    !metro_editable,
                    |s| {
                        let open = !s.bpm_popover_open;
                        s.close_all_popovers();

                        if open {
                            let cur_bpm = s.client.ext.metronome.bpm.round().clamp(30.0, 300.0);
                            s.metronome_bpm_edit = crate::text_field::TextEdit::new(format!("{cur_bpm:.0}"));
                        }

                        s.bpm_popover_open = open;
                    },
                )
                .help(tr("app.setBpm")),
                "anchor/bpm",
            )
        }))
        .children(fit.has(CompactItem::Metronome).then(|| {
            let metro_editable = s.client.ext.metronome.editable;
            skinned_button(
                "cft/metronome",
                theme,
                &s.assets,
                if s.client.ext.metronome.enabled {
                    ButtonLook::Active
                } else {
                    ButtonLook::Tool
                },
                Some(if s.client.ext.metronome.enabled {
                    "ui-stop"
                } else {
                    "ui-play"
                }),
                None,
                Some(24.0),
                24.0,
                12.0,
                !metro_editable,
                |s| s.proto.toggle_metronome(&mut s.client),
            )
            .help(if s.client.ext.metronome.enabled {
                tr("common.stopMetronome")
            } else {
                tr("common.startMetronome")
            })
        }))
        .child(record_anchor(
            skinned_button(
                "cft/options",
                theme,
                &s.assets,
                if s.options_sheet_open {
                    ButtonLook::Active
                } else {
                    ButtonLook::Edged
                },
                (!fit.options_label).then_some("ui-more"),
                fit.options_label.then_some(tr("app.options")),
                (!fit.options_label).then_some(24.0),
                24.0,
                13.0,
                false,
                |s| {
                    let open = !s.options_sheet_open;
                    s.close_all_popovers();
                    s.options_sheet_open = open;
                },
            )
            .help(tr("app.tipOptions")),
            "anchor/options",
        ));

    dressed(theme, &s.assets, theme.footer(), &theme.skin.backdrops.footer, 0.0, bar)
        .w_full()
        .h(36.0)
}

/// Inline BPM quick popover above the footer.
pub fn build_bpm_popover_overlay(s: &AppState, theme: &Theme) -> El {
    let bpm = s.client.ext.metronome.bpm;
    let card = col()
        .key("bpm-pop/card")
        .w(s.fit_w(240.0))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(12.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 26.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(tr_upper("common.tempo"))
                        .font(theme.ui_font(11.0, 700.0).tracking(0.8))
                        .color(theme.modal_text_muted()),
                )
                .child(spacer())
                .child(
                    text(tr_args("common.bpm", &[("tempo", &format!("{:.0}", bpm.round()))]))
                        .font(theme.title_font(15.0))
                        .color(theme.accent()),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(
                    text("30")
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_muted()),
                )
                .child(
                    crate::ui::widgets::h_slider(
                        "bpm/slider",
                        theme,
                        (s.fit_w(240.0) - 68.0).max(80.0),
                        ((bpm - 30.0) / 270.0).clamp(0.0, 1.0) as f32,
                        (120.0 - 30.0) / 270.0,
                        |s, n| {
                            let b = (30.0 + (n as f64) * 270.0).round().clamp(30.0, 300.0);
                            s.proto.set_metronome_bpm(&mut s.client, b);
                        },
                    )
                    .help(tr("app.setBpm")),
                )
                .child(
                    text("300")
                        .font(theme.ui_font(11.0, 500.0))
                        .color(theme.modal_text_muted()),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .gap(4.0)
                .child(skinned_button(
                    "bpm/-10",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("-10"),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        let b = s.client.ext.metronome.bpm - 10.0;
                        s.proto.set_metronome_bpm(&mut s.client, b);
                    },
                ))
                .child(skinned_button(
                    "bpm/-1",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("-1"),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        let b = s.client.ext.metronome.bpm - 1.0;
                        s.proto.set_metronome_bpm(&mut s.client, b);
                    },
                ))
                .child(skinned_button(
                    "bpm/+1",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("+1"),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        let b = s.client.ext.metronome.bpm + 1.0;
                        s.proto.set_metronome_bpm(&mut s.client, b);
                    },
                ))
                .child(skinned_button(
                    "bpm/+10",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    None,
                    Some("+10"),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        let b = s.client.ext.metronome.bpm + 10.0;
                        s.proto.set_metronome_bpm(&mut s.client, b);
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    el().grow(1.0)
                        .h(26.0)
                        .px(8.0)
                        .center_y()
                        .radius(5.0)
                        .fill(theme.input())
                        .border(1.0, theme.modal_border())
                        .child(
                            text_input(&s.metronome_bpm_edit, theme.ui_font(11.5, 600.0))
                                .single_line()
                                .label(tr("common.tempo"))
                                .help(tr("common.tempo"))
                                .placeholder(format!("{:.0}", bpm.round()), theme.modal_text_muted())
                                .color(theme.modal_text())
                                .w_full()
                                .on_edit(|s: &mut AppState| &mut s.metronome_bpm_edit)
                                .on_submit(|s: &mut AppState, _tx| {
                                    if let Ok(v) = s.metronome_bpm_edit.text.trim().parse::<f64>()
                                        && v.is_finite()
                                    {
                                        s.proto.set_metronome_bpm(&mut s.client, v.round().clamp(30.0, 300.0));
                                    }
                                }),
                        ),
                )
                .child(skinned_button(
                    "bpm/set",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    None,
                    Some(tr("common.set")),
                    None,
                    26.0,
                    10.0,
                    s.metronome_bpm_edit.text.trim().is_empty(),
                    |s| {
                        if let Ok(v) = s.metronome_bpm_edit.text.trim().parse::<f64>()
                            && v.is_finite()
                        {
                            s.proto.set_metronome_bpm(&mut s.client, v.round().clamp(30.0, 300.0));
                        }
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    skinned_button(
                        "bpm/tap",
                        theme,
                        &s.assets,
                        ButtonLook::Edged,
                        None,
                        Some(tr("app.tapTempo")),
                        None,
                        26.0,
                        11.0,
                        !s.client.ext.metronome.editable,
                        |s| {
                            if let Some(bpm) = s.client.ext.metronome.record_tap() {
                                s.proto.set_metronome_bpm(&mut s.client, bpm);
                            }
                        },
                    )
                    .help(tr("app.tipTapTempo")),
                )
                .child(skinned_button(
                    "bpm/open-metro",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-metronome"),
                    Some(tr("app.metronomeSettings")),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| {
                        s.bpm_popover_open = false;
                        s.metronome_modal_open = true;
                    },
                )),
        );

    let (x, y) = anchored_popover_pos(
        s,
        "anchor/bpm",
        240.0,
        156.0,
        true,
        (s.viewport[0] - 360.0).max(16.0),
        (s.viewport[1] - 184.0).max(40.0),
    );
    el().key("bpm-pop/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.bpm_popover_open = false)
        .child(card.absolute(x, y))
}

/// Theme Flyout (`themeFlyout.ts`): Zoom selector + 4×2 visual theme tiles + Layout density selector.
pub fn build_theme_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let card_w = s.fit_w(432.0);
    // A phone held upright has two tiles to a row, across the card.
    let narrow = s.is_narrow();
    let per_row = if narrow { 2 } else { 3 };
    let tile_w = (card_w - 22.0 - 8.0 * (per_row - 1) as f32) / per_row as f32;
    let make_tile = |tinfo: &'static crate::theme::ThemeInfo| {
        let active = s.client.theme == tinfo.id;
        let tid = tinfo.id;
        let thumb_rel = format!("images/themes/thumbnails/{tid}.jpg");
        let mut preview = el().w(tile_w).h(tile_w).fill(argb(tinfo.tokens.bg_primary));

        if let Some(px) = s.assets.image_sized(&thumb_rel, 160.0, 2.0) {
            preview = preview.pixels_fit(&px, SurfaceFit::Fill);
        }

        col()
            .key(format!("flyout/theme/{tid}"))
            .w(tile_w)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(
                if active { 2.0 } else { 1.0 },
                if active { theme.accent() } else { theme.modal_border() },
            )
            .clip_rounded(8.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.proto.set_theme(&mut s.client, tid);
            })
            .child(preview)
            .child(
                row()
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .child(
                        text(tinfo.label)
                            .font(theme.ui_font(11.0, 600.0))
                            .color(theme.modal_text()),
                    )
                    .children(active.then(|| icon_el(&s.assets, "ui-check", 12.0, theme.accent()))),
            )
    };

    let mut grid = col().w_full().gap(8.0);

    for chunk in THEMES.chunks(per_row) {
        let mut r = row().w_full().gap(8.0);

        for tinfo in chunk {
            r = r.child(make_tile(tinfo));
        }

        grid = grid.child(r);
    }

    // Zoom as a dropdown and Layout as joined segments; the WebView's flyout has the same zoom
    // select (Layout is Rune's own density switch).
    let zooms = ui_shared::ZOOM_LEVELS;
    let zoom_cur = zooms.iter().position(|z| (s.client.zoom - z).abs() < 0.02);
    let zoom_lbl = zoom_cur
        .map(|i| format!("{:.0}%", zooms[i] * 100.0))
        .unwrap_or_else(|| format!("{:.0}%", s.client.zoom * 100.0));
    let zoom_items: Vec<DropdownItem> = zooms
        .iter()
        .enumerate()
        .map(|(i, z)| DropdownItem::new(format!("{:.0}%", z * 100.0), zoom_cur == Some(i)))
        .collect();
    let zoom_dd = dropdown(
        "flyout/zoom",
        s,
        theme,
        &zoom_lbl,
        Some(96.0),
        30.0,
        zoom_items,
        move |s, i| {
            if let Some(&z) = zooms.get(i) {
                s.proto.set_ui_zoom(&mut s.client, z);
            }
        },
    )
    .help(tr("app.uiZoomLevel"));
    let densities = [
        (DensityMode::Auto, "auto"),
        (DensityMode::Full, "full"),
        (DensityMode::Compact, "compact"),
    ];
    let density_seg = segmented(
        "flyout/density",
        theme,
        &[
            tr("common.auto").to_string(),
            tr("common.full").to_string(),
            tr("common.compact").to_string(),
        ],
        densities.iter().position(|(m, _)| s.client.density == *m),
        30.0,
        move |s, i| {
            s.client.density = densities[i].0;
            s.proto
                .set_app_setting(&mut s.client, app_config::UI_DENSITY, json!(densities[i].1));
        },
    );

    let show_app_ui = s.client.ext.environment.native_editor && !s.client.ext.environment.native_editor_only;
    let is_native = s.client.ext.setting_bool(app_config::UI_NATIVE_EDITOR, true);
    let section = |t: &str| {
        text(t)
            .font(theme.ui_font(10.0, 700.0).tracking(1.0))
            .color(theme.modal_text_secondary())
    };

    // Above its button, scrolling when the window is shorter than the pictures.
    let above = s
        .anchor_rects
        .get("anchor/theme")
        .map_or(s.dialog_room(), |r| (r[1] - 14.0).max(160.0));
    let rows = THEMES.len().div_ceil(per_row) as f32;
    let card_h = (rows * (tile_w + 34.0) + 96.0 + if show_app_ui { 90.0 } else { 0.0 }).min(above);

    let mut card = col()
        .key("theme-flyout/card")
        .w(card_w)
        .h(card_h)
        .scroll_with_bar(theme)
        .padding(10.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(section(tr_upper("common.theme")))
                .child(spacer())
                .child(
                    text(tr("app.zoom"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_secondary()),
                )
                .child(zoom_dd),
        )
        .child(grid)
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(section(tr_upper("common.layout")))
                .child(spacer())
                .child(density_seg),
        );

    if show_app_ui {
        card = card
            .child(
                row()
                    .w_full()
                    .center_y()
                    .gap(8.0)
                    .child(section(tr_upper("app.appUi")))
                    .child(spacer())
                    .child(segmented(
                        "flyout/app-ui",
                        theme,
                        &[tr("common.standard").to_string(), tr("app.nativeNano").to_string()],
                        Some(if is_native { 1 } else { 0 }),
                        30.0,
                        |s, i| {
                            if i == 0 {
                                s.theme_flyout_open = false;
                            }

                            s.proto
                                .set_app_setting(&mut s.client, app_config::UI_NATIVE_EDITOR, json!(i == 1));
                        },
                    ))
                    .child(
                        el().px(6.0).py(2.0).radius(4.0).border(1.0, theme.accent()).child(
                            text(tr_upper("app.beta"))
                                .font(theme.ui_font(11.0, 700.0).tracking(0.6))
                                .color(theme.accent()),
                        ),
                    ),
            )
            .child(
                text(if s.client.ext.environment.standalone {
                    tr("settings.nativeNanoDrawsTheApp")
                } else {
                    tr("settings.nativeNanoDrawsThePlugin")
                })
                .font(theme.ui_font(11.0, 400.0))
                .color(theme.modal_text_secondary())
                .w_full()
                .wrap(),
            );
    }

    let (tx, ty) = anchored_popover_pos(
        s,
        "anchor/theme",
        card_w,
        card_h,
        true,
        s.viewport[0] - card_w - 8.0,
        s.viewport[1] - FOOTER_H - card_h - 6.0,
    );
    el().key("theme-flyout/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.theme_flyout_open = false)
        .child(card.absolute(tx, ty))
}

/// Demo audio actions popover (`demoAudio.ts` `footer-demo-audio-actions-menu`): the render
/// sample rate and Render WAV. The clip itself is picked in the footer select.
/// The sample rate the demo clip is rendered at.
pub(super) fn render_rate(key: &str, s: &AppState, theme: &Theme, w: f32) -> El {
    let rates = ui_shared::RENDER_SAMPLE_RATES;
    let sr_cur = rates.iter().position(|r| s.client.demo_render_sample_rate == r.value);
    let cur_lbl = tr_text(rates[sr_cur.unwrap_or(0)].label);
    dropdown(
        key,
        s,
        theme,
        cur_lbl,
        Some(w),
        28.0,
        rates
            .iter()
            .enumerate()
            .map(|(i, r)| DropdownItem::new(tr_text(r.label), sr_cur == Some(i)))
            .collect(),
        move |s, i| {
            let sr = rates.get(i).map_or(0, |r| r.value);
            s.client.demo_render_sample_rate = sr as _;
            s.proto
                .set_app_setting(&mut s.client, app_config::DEMO_AUDIO_RENDER_SAMPLE_RATE, json!(sr));
        },
    )
    .help(tr("audio.renderSampleRate"))
}

pub fn build_demo_clip_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let card = col()
        .key("demo-menu/card")
        .w(s.fit_w(280.0))
        .max_h(s.dialog_room())
        .scroll_with_bar(theme)
        .padding(10.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            menu_row(
                theme,
                "demo-menu/repeat".into(),
                tr("common.repeatDemoAudio"),
                String::new(),
                0,
                false,
            )
            .checked(s.client.demo_repeat)
            .cursor(Cursor::Pointer)
            .children(
                s.client
                    .demo_repeat
                    .then(|| icon_el(&s.assets, "ui-check", 11.0, theme.accent())),
            )
            .on_press(|s: &mut AppState| s.client.demo_repeat = !s.client.demo_repeat),
        )
        .child(
            row()
                .w_full()
                .px(8.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(tr("common.rate"))
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text())
                        .grow(1.0),
                )
                .child(render_rate("demo-menu/sr", s, theme, 140.0)),
        )
        .child(skinned_button(
            "demo-menu/render",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some(tr("common.renderWav")),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.proto.render_demo_audio(&s.client);
                s.demo_clip_menu_open = false;
            },
        ));

    let (dx, dy) = anchored_popover_pos(
        s,
        "anchor/demo-more",
        s.fit_w(280.0),
        130.0,
        true,
        300.0,
        (s.viewport[1] - FOOTER_H - 150.0).max(40.0),
    );
    el().key("demo-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.demo_clip_menu_open = false)
        .child(card.absolute(dx, dy))
}

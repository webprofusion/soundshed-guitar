#![allow(dead_code)]

use crate::app_state::{AppState, PresetFilter};
use crate::model::DensityMode;
use crate::theme::{THEMES, Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, dressed, icon_el, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};

/// Full footer bar (`WideFrame.cpp`: Undo/Redo, A/B, Demo Clip + Play/Repeat, Tempo + Metronome, Theme button).
pub fn build_wide_footer(s: &AppState, theme: &Theme) -> El {
    let clip_name = s
        .client
        .demo_clips
        .iter()
        .find(|c| c.id == s.client.active_demo_clip_id)
        .map(|c| c.name.as_str())
        .unwrap_or("Guitar Riff 01");

    let vdiv = || el().w(1.0).h(16.0).fill(set_alpha(theme.text(), 0.14));

    let history_group = row()
        .center_y()
        .gap(4.0)
        .child(skinned_button(
            "ft/undo",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-undo"),
            None,
            Some(26.0),
            24.0,
            13.0,
            s.client.chain_history.undo_stack.is_empty(),
            |s| s.undo_chain(),
        ))
        .child(skinned_button(
            "ft/redo",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-redo"),
            None,
            Some(26.0),
            24.0,
            13.0,
            s.client.chain_history.redo_stack.is_empty(),
            |s| s.redo_chain(),
        ))
        .child(skinned_button(
            "ft/ab",
            theme,
            &s.assets,
            if s.client.chain_history.active_slot_b { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(if s.client.chain_history.active_slot_b { "B" } else { "A" }),
            Some(28.0),
            24.0,
            12.0,
            false,
            |s| s.toggle_ab(),
        ))
        .child(skinned_button(
            "ft/ab-copy",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-swap"),
            None,
            Some(26.0),
            24.0,
            12.0,
            false,
            |s| s.copy_a_to_b(),
        ));

    let demo_group = row()
        .center_y()
        .gap(6.0)
        .child(
            row()
                .key("ft/demo-clip")
                .h(24.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    if s.client.demo_clips.len() > 1 {
                        let cur = s
                            .client
                            .demo_clips
                            .iter()
                            .position(|c| c.id == s.client.active_demo_clip_id)
                            .unwrap_or(0);
                        let next = (cur + 1) % s.client.demo_clips.len();
                        s.client.active_demo_clip_id = s.client.demo_clips[next].id.clone();
                    }
                })
                .child(text(clip_name).font(theme.ui_font(11.0, 500.0)).color(theme.text()))
                .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted())),
        )
        .child(skinned_button(
            "ft/demo-play",
            theme,
            &s.assets,
            if s.client.demo_playing { ButtonLook::Active } else { ButtonLook::Tool },
            Some(if s.client.demo_playing { "ui-stop" } else { "ui-play" }),
            None,
            Some(26.0),
            24.0,
            12.0,
            false,
            |s| s.proto.toggle_demo_play(&mut s.client),
        ))
        .child(skinned_button(
            "ft/demo-loop",
            theme,
            &s.assets,
            if s.client.demo_repeat { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-loop"),
            None,
            Some(26.0),
            24.0,
            12.0,
            false,
            |s| s.client.demo_repeat = !s.client.demo_repeat,
        ));

    let right_group = row()
        .center_y()
        .gap(8.0)
        .child(
            text(format!("{:.1} BPM", s.client.metronome_bpm))
                .font(theme.ui_font(11.0, 700.0))
                .color(theme.text_secondary()),
        )
        .child(skinned_button(
            "ft/metronome",
            theme,
            &s.assets,
            if s.client.metronome_enabled { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-metronome"),
            None,
            Some(26.0),
            24.0,
            13.0,
            false,
            |s| s.proto.toggle_metronome(&mut s.client),
        ))
        .child(vdiv())
        .child(skinned_button(
            "ft/theme",
            theme,
            &s.assets,
            if s.theme_flyout_open { ButtonLook::Active } else { ButtonLook::Edged },
            Some("ui-theme"),
            Some(theme.label()),
            None,
            24.0,
            13.0,
            false,
            |s| {
                let open = !s.theme_flyout_open;
                s.close_all_popovers();
                s.theme_flyout_open = open;
            },
        ));

    let bar = row()
        .w_full()
        .h(34.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .child(history_group)
        .child(vdiv())
        .child(demo_group)
        .child(spacer())
        .child(right_group);

    dressed(
        theme,
        &s.assets,
        theme.footer(),
        &theme.skin.backdrops.footer,
        0.0,
        bar,
    )
    .w_full()
    .h(34.0)
}

/// Compact 34 px footer (`nq-ref-dark.png`: Demo clip + Play, Pads, Tempo + Metronome, Theme / OPTIONS).
pub fn build_compact_footer(s: &AppState, theme: &Theme) -> El {
    let clip_name = s
        .client
        .demo_clips
        .iter()
        .find(|c| c.id == s.client.active_demo_clip_id)
        .map(|c| c.name.as_str())
        .unwrap_or("Guitar Riff 01");

    let bar = row()
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .child(
            row()
                .key("cft/demo-clip")
                .h(24.0)
                .px(10.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .child(text(clip_name).font(theme.ui_font(11.0, 500.0)).color(theme.text()))
                .child(icon_el(&s.assets, "ui-chevron-down", 10.0, theme.text_muted())),
        )
        .child(skinned_button(
            "cft/play",
            theme,
            &s.assets,
            if s.client.demo_playing { ButtonLook::Active } else { ButtonLook::Tool },
            Some(if s.client.demo_playing { "ui-stop" } else { "ui-play" }),
            None,
            Some(24.0),
            24.0,
            12.0,
            false,
            |s| s.proto.toggle_demo_play(&mut s.client),
        ))
        .child(skinned_button(
            "cft/undo",
            theme,
            &s.assets,
            ButtonLook::Tool,
            Some("ui-undo"),
            None,
            Some(24.0),
            24.0,
            12.0,
            s.client.chain_history.undo_stack.is_empty(),
            |s| s.undo_chain(),
        ))
        .child(spacer())
        .child(
            text(format!("{:.1} BPM", s.client.metronome_bpm))
                .font(theme.ui_font(11.0, 700.0))
                .color(theme.text_secondary()),
        )
        .child(skinned_button(
            "cft/metronome",
            theme,
            &s.assets,
            if s.client.metronome_enabled { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-metronome"),
            None,
            Some(24.0),
            24.0,
            13.0,
            false,
            |s| s.proto.toggle_metronome(&mut s.client),
        ))
        .child(skinned_button(
            "cft/options",
            theme,
            &s.assets,
            if s.options_sheet_open { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("OPTIONS"),
            None,
            24.0,
            12.0,
            false,
            |s| {
                let open = !s.options_sheet_open;
                s.close_all_popovers();
                s.options_sheet_open = open;
            },
        ));

    dressed(
        theme,
        &s.assets,
        theme.footer(),
        &theme.skin.backdrops.footer,
        0.0,
        bar,
    )
    .w_full()
    .h(34.0)
}

/// Theme Flyout (`ThemeFlyout.cpp`): all 8 themes in a crisp 4×2 grid with real thumbnail images + Density selector.
pub fn build_theme_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let make_tile = |tinfo: &'static crate::theme::ThemeInfo| {
        let active = s.client.theme == tinfo.id;
        let tid = tinfo.id;
        let thumb_rel = format!("images/themes/thumbnails/{tid}.jpg");
        let mut preview = el().w(122.0).h(58.0).fill(argb(tinfo.tokens.bg_primary));
        if let Some(px) = s.assets.image(&thumb_rel) {
            preview = preview.pixels_fit(&px, SurfaceFit::Fill);
        }
        col()
            .key(format!("flyout/theme/{tid}"))
            .w(122.0)
            .radius(8.0)
            .fill(theme.modal_bg_raised())
            .border(if active { 2.0 } else { 1.0 }, if active { theme.accent() } else { theme.modal_border() })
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
                    .center_y()
                    .child(text(tinfo.label).font(theme.ui_font(11.0, 600.0)).color(theme.modal_text()))
                    .child(spacer())
                    .child(if active {
                        icon_el(&s.assets, "ui-check", 12.0, theme.accent())
                    } else {
                        el().size(12.0, 12.0)
                    }),
            )
    };

    let mut grid = col().w_full().gap(8.0);
    for chunk in THEMES.chunks(4) {
        let mut r = row().w_full().gap(8.0);
        for tinfo in chunk {
            r = r.child(make_tile(tinfo));
        }
        grid = grid.child(r);
    }

    let density_chip = |label: &'static str, mode: DensityMode| {
        let active = s.client.density == mode;
        skinned_button(
            &format!("flyout/density/{label}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            24.0,
            11.0,
            false,
            move |s| s.client.density = mode,
        )
    };

    let card = col()
        .key("theme-flyout/card")
        .w(540.0)
        .padding(14.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(text("THEME").font(theme.ui_font(10.5, 700.0).tracking(1.0)).color(theme.modal_text_secondary()))
                .child(spacer())
                .child(text("LAYOUT").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(density_chip("Auto", DensityMode::Auto))
                .child(density_chip("Full", DensityMode::Full))
                .child(density_chip("Compact", DensityMode::Compact)),
        )
        .child(grid);

    let x = (s.viewport[0] - 556.0).max(12.0);
    let y = (s.viewport[1] - 280.0).max(40.0);

    el().key("theme-flyout/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.theme_flyout_open = false)
        .child(card.absolute(x, y))
}

/// Compact Options sheet (opens Theme flyout, switches density, toggles mute/chain wrap).
pub fn build_options_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let card = col()
        .key("options/card")
        .w(340.0)
        .padding(16.0)
        .gap(12.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("Options").font(theme.title_font(14.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button(
                    "options/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    13.0,
                    false,
                    |s| s.options_sheet_open = false,
                )),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .child(text("Theme").font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button(
                    "options/theme",
                    theme,
                    &s.assets,
                    ButtonLook::Edged,
                    Some("ui-theme"),
                    Some(theme.label()),
                    None,
                    28.0,
                    13.0,
                    false,
                    |s| {
                        s.options_sheet_open = false;
                        s.theme_flyout_open = true;
                    },
                )),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(text("Layout").font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()))
                .child(spacer())
                .child(skinned_button(
                    "options/auto",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Auto { ButtonLook::Active } else { ButtonLook::Edged },
                    None,
                    Some("Auto"),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| s.client.density = DensityMode::Auto,
                ))
                .child(skinned_button(
                    "options/full",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Full { ButtonLook::Active } else { ButtonLook::Edged },
                    None,
                    Some("Full"),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| s.client.density = DensityMode::Full,
                ))
                .child(skinned_button(
                    "options/compact",
                    theme,
                    &s.assets,
                    if s.client.density == DensityMode::Compact { ButtonLook::Active } else { ButtonLook::Edged },
                    None,
                    Some("Compact"),
                    None,
                    26.0,
                    11.0,
                    false,
                    |s| s.client.density = DensityMode::Compact,
                )),
        );

    let x = (s.viewport[0] - 356.0).max(12.0);
    let y = (s.viewport[1] - 200.0).max(40.0);

    el().key("options/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.options_sheet_open = false)
        .child(card.absolute(x, y))
}

/// Searchable Preset Chooser popover (`PresetChooser.cpp`).
pub fn build_preset_chooser_overlay(s: &AppState, theme: &Theme) -> El {
    let query = s.preset_search.text.to_lowercase();
    let filtered: Vec<_> = s
        .client
        .preset_list
        .iter()
        .filter(|p| {
            let match_filter = match s.preset_filter {
                PresetFilter::All => true,
                PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
                PresetFilter::Factory => p.source == "factory",
                PresetFilter::User => p.source != "factory",
            };
            if !match_filter {
                return false;
            }
            if query.is_empty() {
                return true;
            }
            p.name.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .take(120)
        .collect();

    let chip = |label: &'static str, f: PresetFilter| {
        let active = s.preset_filter == f;
        skinned_button(
            &format!("pc/filter/{label}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            24.0,
            11.0,
            false,
            move |s| s.preset_filter = f,
        )
    };

    let mut list = col().w_full().gap(2.0);
    for p in &filtered {
        let active = p.id == s.client.active_preset_id;
        let fav = s.client.favorite_preset_ids.contains(&p.id);
        let pid_load = p.id.clone();
        let pid_fav = p.id.clone();

        let row_el = row()
            .key(format!("pc/row/{}", p.id))
            .w_full()
            .h(34.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.5) } else { Color::TRANSPARENT })
            .hover_fill(if active { theme.accent_tint() } else { set_alpha(theme.modal_text(), 0.06) })
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.proto.load_preset(&pid_load);
                s.preset_chooser_open = false;
            })
            .child(
                el().size(20.0, 20.0)
                    .center()
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav);
                    })
                    .child(icon_el(
                        &s.assets,
                        if fav { "ui-heart-filled" } else { "ui-heart" },
                        12.0,
                        if fav { theme.preset_favorite() } else { theme.modal_text_muted() },
                    )),
            )
            .child(
                text(p.name.as_str())
                    .font(theme.ui_font(12.0, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.modal_text() })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(if !p.category.is_empty() && !p.category.eq_ignore_ascii_case(&p.source) {
                text(p.category.as_str())
                    .font(theme.ui_font(10.0, 500.0))
                    .color(theme.modal_text_muted())
            } else {
                el()
            })
            .child(
                el().px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(set_alpha(theme.modal_text(), 0.07))
                    .child(
                        text(if p.source == "factory" { "Factory" } else { "User" })
                            .font(theme.ui_font(9.0, 600.0))
                            .color(theme.modal_text_secondary()),
                    ),
            );
        list = list.child(row_el);
    }

    if filtered.is_empty() {
        list = list.child(
            el().w_full()
                .py(24.0)
                .center()
                .child(text("No matching presets").font(theme.ui_font(12.0, 500.0)).color(theme.modal_text_muted())),
        );
    }

    let search_box = row()
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(icon_el(&s.assets, "ui-search", 13.0, theme.modal_text_muted()))
        .child(
            text_input(&s.preset_search, theme.ui_font(12.0, 400.0))
                .label("Search presets")
                .placeholder("Search presets...", theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.preset_search),
        );

    let card = col()
        .key("preset-chooser/card")
        .w(500.0)
        .h((s.viewport[1] - 120.0).clamp(320.0, 540.0))
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(12.0, 32.0, argb(0x99000000))
        .on_press(|_: &mut AppState| {})
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(format!("Presets ({})", filtered.len()))
                        .font(theme.title_font(14.0))
                        .color(theme.modal_text()),
                )
                .child(spacer())
                .child(skinned_button(
                    "pc/close",
                    theme,
                    &s.assets,
                    ButtonLook::Tool,
                    Some("ui-close"),
                    None,
                    Some(24.0),
                    24.0,
                    13.0,
                    false,
                    |s| s.preset_chooser_open = false,
                )),
        )
        .child(search_box)
        .child(
            row()
                .gap(6.0)
                .child(chip("All", PresetFilter::All))
                .child(chip("Favourites", PresetFilter::Favorites))
                .child(chip("Factory", PresetFilter::Factory))
                .child(chip("User", PresetFilter::User)),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(list),
        );

    let x = ((s.viewport[0] - 500.0) * 0.5).max(12.0);
    el().key("preset-chooser/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x55000000))
        .on_press(|s: &mut AppState| s.preset_chooser_open = false)
        .child(card.absolute(x, 60.0))
}

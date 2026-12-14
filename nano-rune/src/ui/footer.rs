#![allow(dead_code)]

use crate::app_state::{AppState, PendingPresetAction, PresetFilter};
use crate::model::{DensityMode, Page};
use crate::theme::{THEMES, Theme, argb, set_alpha};
use crate::ui::widgets::{ButtonLook, dressed, icon_el, skinned_button};
use rune::{Color, Cursor, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};
use serde_json::json;

/// Full WebView footer bar (`footer-bar.html`):
/// Chain History | Demo Audio | Tools (Setlists, Tuner, MIDI, Rec, Loop) | Tempo (BPM, TAP, Metronome, Click) | Theme
pub fn build_wide_footer(s: &AppState, theme: &Theme) -> El {
    let clip_name: String = if let Some(tid) = s.client.active_demo_clip_id.strip_prefix("riff:") {
        s.client
            .ext
            .riffs
            .riffs
            .iter()
            .find(|r| r.take_id == tid)
            .map(|r| format!("★ {}", r.title))
            .unwrap_or_else(|| "★ Riff".to_string())
    } else {
        s.client
            .demo_clips
            .iter()
            .find(|c| c.id == s.client.active_demo_clip_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Guitar Riff 01".to_string())
    };

    let vdiv = || el().w(1.0).h(16.0).fill(set_alpha(theme.text(), 0.14));

    let history_group = row()
        .center_y()
        .gap(4.0)
        .child(
            skinned_button("ft/undo", theme, &s.assets, ButtonLook::Tool, Some("ui-undo"), None, Some(24.0), 24.0, 12.0, s.client.chain_history.undo_stack.is_empty(), |s| s.undo_chain())
                .help("Undo signal chain change")
                .help_keys(["Ctrl", "Z"]),
        )
        .child(
            skinned_button("ft/redo", theme, &s.assets, ButtonLook::Tool, Some("ui-redo"), None, Some(24.0), 24.0, 12.0, s.client.chain_history.redo_stack.is_empty(), |s| s.redo_chain())
                .help("Redo signal chain change")
                .help_keys(["Ctrl", "Y"]),
        )
        .child(
            skinned_button(
                "ft/ab",
                theme,
                &s.assets,
                if s.client.chain_history.active_slot_b { ButtonLook::Active } else { ButtonLook::Edged },
                None,
                Some(if s.client.chain_history.active_slot_b { "B" } else { "A" }),
                Some(26.0),
                24.0,
                11.0,
                false,
                |s| s.toggle_ab(),
            )
            .help("Compare A/B chain slots"),
        )
        .child(
            skinned_button("ft/ab-copy", theme, &s.assets, ButtonLook::Tool, Some("ui-swap"), None, Some(24.0), 24.0, 11.5, false, |s| {
                s.copy_a_to_b();
                s.client.set_toast(if s.client.chain_history.active_slot_b { "Copied B → A" } else { "Copied A → B" });
            })
            .help(if s.client.chain_history.active_slot_b { "Copy B → A" } else { "Copy A → B" }),
        );

    let demo_group = row()
        .center_y()
        .gap(5.0)
        .child(
            row()
                .key("ft/demo-clip")
                .h(24.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .hover_border(theme.accent())
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    let open = !s.demo_clip_menu_open;
                    s.close_all_popovers();
                    s.demo_clip_menu_open = open;
                })
                .child(text(clip_name).font(theme.ui_font(10.5, 500.0)).color(theme.text()).truncate().max_w(120.0))
                .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_muted())),
        )
        .child(skinned_button(
            "ft/demo-play",
            theme,
            &s.assets,
            if s.client.demo_playing { ButtonLook::Active } else { ButtonLook::Tool },
            Some(if s.client.demo_playing { "ui-stop" } else { "ui-play" }),
            None,
            Some(24.0),
            24.0,
            11.5,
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
            Some(24.0),
            24.0,
            11.5,
            false,
            |s| {
                s.client.demo_repeat = !s.client.demo_repeat;
            },
        )
        .help("Loop demo audio playback"));

    // Tools group: Setlists, Tuner, MIDI, Rec, Loop (WebView footer-bar.html)
    let tools_group = row()
        .center_y()
        .gap(4.0)
        .child(skinned_button(
            "ft/setlists",
            theme,
            &s.assets,
            if s.page == Page::Setlist { ButtonLook::Active } else { ButtonLook::Edged },
            Some("ui-pads"),
            Some("Setlists"),
            None,
            24.0,
            10.5,
            false,
            |s| {
                s.close_all_popovers();
                s.page = if s.page == Page::Setlist { Page::Chain } else { Page::Setlist };
            },
        ))
        .child(skinned_button(
            "ft/tuner",
            theme,
            &s.assets,
            if s.tuner_modal_open { ButtonLook::Active } else { ButtonLook::Edged },
            Some("ui-tuner"),
            Some("Tuner"),
            None,
            24.0,
            10.5,
            false,
            |s| {
                let open = !s.tuner_modal_open;
                s.close_all_popovers();
                s.tuner_modal_open = open;
                s.proto.tuner_action(if open { "start" } else { "stop" }, json!({}));
            },
        ))
        .child(skinned_button(
            "ft/midi",
            theme,
            &s.assets,
            if s.midi_modal_open { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some("MIDI"),
            None,
            24.0,
            10.5,
            false,
            |s| {
                let open = !s.midi_modal_open;
                s.close_all_popovers();
                s.midi_modal_open = open;
            },
        ))
        .child(if s.client.ext.feature_enabled("riffLibrary") {
            skinned_button(
                "ft/rec",
                theme,
                &s.assets,
                if s.jam_riff_capture_open { ButtonLook::Unsaved } else { ButtonLook::Edged },
                None,
                Some("● Rec"),
                None,
                24.0,
                10.5,
                false,
                |s| {
                    let open = !s.jam_riff_capture_open;
                    s.close_all_popovers();
                    s.jam_riff_capture_open = open;
                },
            )
        } else {
            el()
        })
        .child(if s.client.ext.feature_enabled("looper") && s.client.ext.looper.available {
            skinned_button(
                "ft/loop",
                theme,
                &s.assets,
                if s.looper_strip_open { ButtonLook::Active } else { ButtonLook::Edged },
                Some("ui-loop"),
                Some("Loop"),
                None,
                24.0,
                10.5,
                false,
                |s| {
                    s.looper_strip_open = !s.looper_strip_open;
                    if s.looper_strip_open {
                        s.proto.set_looper(json!({ "enabled": true }));
                        s.proto.send("getLooperState", json!({}));
                    }
                },
            )
        } else {
            el()
        })
        .child(if s.client.ext.feature_enabled("debugStateCapture") {
            skinned_button(
                "ft/debug-snap",
                theme,
                &s.assets,
                ButtonLook::Tool,
                None,
                Some("Snap"),
                None,
                24.0,
                9.5,
                false,
                |s| {
                    s.proto.send("captureDebugSnapshot", json!({ "source": "footer-button" }));
                    s.client.set_toast("Capturing debug snapshot…".to_string());
                },
            )
        } else {
            el()
        });

    // Tempo & View group
    let right_group = row()
        .center_y()
        .gap(5.0)
        .child(skinned_button(
            "ft/bpm",
            theme,
            &s.assets,
            if s.bpm_popover_open { ButtonLook::Active } else { ButtonLook::Tool },
            None,
            Some(&format!("{:.1} BPM", s.client.ext.metronome.bpm)),
            None,
            24.0,
            10.5,
            false,
            |s| {
                let open = !s.bpm_popover_open;
                s.close_all_popovers();
                s.bpm_popover_open = open;
            },
        ))
        .child(skinned_button(
            "ft/tap",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some("TAP"),
            None,
            24.0,
            10.0,
            false,
            |s| {
                if let Some(bpm) = s.client.ext.metronome.record_tap() {
                    s.proto.set_metronome_bpm(&mut s.client, bpm);
                }
            },
        ))
        .child(skinned_button(
            "ft/metro-modal",
            theme,
            &s.assets,
            if s.metronome_modal_open { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-metronome"),
            None,
            Some(24.0),
            24.0,
            12.0,
            false,
            |s| {
                let open = !s.metronome_modal_open;
                s.close_all_popovers();
                s.metronome_modal_open = open;
            },
        ))
        .child(skinned_button(
            "ft/metro-click",
            theme,
            &s.assets,
            if s.client.metronome_enabled { ButtonLook::Active } else { ButtonLook::Tool },
            Some(if s.client.metronome_enabled { "ui-stop" } else { "ui-play" }),
            None,
            Some(24.0),
            24.0,
            11.0,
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
            11.5,
            false,
            |s| {
                let open = !s.theme_flyout_open;
                s.close_all_popovers();
                s.theme_flyout_open = open;
            },
        ));

    let bar = row()
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .child(history_group)
        .child(vdiv())
        .child(demo_group)
        .child(vdiv())
        .child(tools_group)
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
    .h(36.0)
}

/// Compact 36 px footer.
pub fn build_compact_footer(s: &AppState, theme: &Theme) -> El {
    let clip_name: String = if let Some(tid) = s.client.active_demo_clip_id.strip_prefix("riff:") {
        s.client
            .ext
            .riffs
            .riffs
            .iter()
            .find(|r| r.take_id == tid)
            .map(|r| format!("★ {}", r.title))
            .unwrap_or_else(|| "★ Riff".to_string())
    } else {
        s.client
            .demo_clips
            .iter()
            .find(|c| c.id == s.client.active_demo_clip_id)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Guitar Riff 01".to_string())
    };

    let bar = row()
        .w_full()
        .h(36.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(
            row()
                .key("cft/demo-clip")
                .h(24.0)
                .px(8.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(theme.input())
                .border(1.0, theme.border())
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut AppState| {
                    if s.client.demo_clips.len() > 1 {
                        let cur = s.client.demo_clips.iter().position(|c| c.id == s.client.active_demo_clip_id).unwrap_or(0);
                        let next = s.client.demo_clips[(cur + 1) % s.client.demo_clips.len()].id.clone();
                        s.client.active_demo_clip_id = next.clone();
                        // Saved as the full footer's menu saves it, so the choice survives a restart.
                        s.proto.set_app_setting(&mut s.client, "demoAudio.selectedId", json!(next));
                    }
                })
                .child(text(clip_name).font(theme.ui_font(10.5, 500.0)).color(theme.text()).truncate().max_w(104.0))
                .child(icon_el(&s.assets, "ui-chevron-down", 9.0, theme.text_muted())),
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
            11.5,
            false,
            |s| s.proto.toggle_demo_play(&mut s.client),
        ))
        .child(skinned_button("cft/undo", theme, &s.assets, ButtonLook::Tool, Some("ui-undo"), None, Some(24.0), 24.0, 11.5, s.client.chain_history.undo_stack.is_empty(), |s| s.undo_chain()))
        // Riff capture is part of the Riff Library, so it goes when that feature is off (as the full footer).
        .child(if s.client.ext.feature_enabled("riffLibrary") {
            skinned_button(
                "cft/rec",
                theme,
                &s.assets,
                if s.jam_riff_capture_open { ButtonLook::Unsaved } else { ButtonLook::Tool },
                None,
                Some("●"),
                Some(24.0),
                24.0,
                11.0,
                false,
                |s| {
                    s.close_all_popovers();
                    s.jam_riff_capture_open = true;
                },
            )
        } else {
            el()
        })
        .child(spacer())
        .child(skinned_button(
            "cft/bpm",
            theme,
            &s.assets,
            ButtonLook::Tool,
            None,
            Some(&format!("{:.0} BPM", s.client.ext.metronome.bpm)),
            None,
            24.0,
            10.5,
            false,
            |s| {
                s.close_all_popovers();
                s.metronome_modal_open = true;
            },
        ))
        .child(skinned_button(
            "cft/metronome",
            theme,
            &s.assets,
            if s.client.metronome_enabled { ButtonLook::Active } else { ButtonLook::Tool },
            Some("ui-metronome"),
            None,
            Some(24.0),
            24.0,
            12.0,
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
            11.0,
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
    .h(36.0)
}

/// Inline BPM quick popover above the footer.
pub fn build_bpm_popover_overlay(s: &AppState, theme: &Theme) -> El {
    let bpm = s.client.ext.metronome.bpm;
    let card = col()
        .key("bpm-pop/card")
        .w(240.0)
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
                .child(text("TEMPO").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(spacer())
                .child(text(format!("{bpm:.1} BPM")).font(theme.title_font(15.0)).color(theme.accent())),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .gap(4.0)
                .child(skinned_button("bpm/-10", theme, &s.assets, ButtonLook::Tool, None, Some("-10"), None, 24.0, 10.5, false, |s| {
                    let b = s.client.ext.metronome.bpm - 10.0;
                    s.proto.set_metronome_bpm(&mut s.client, b);
                }))
                .child(skinned_button("bpm/-1", theme, &s.assets, ButtonLook::Tool, None, Some("-1"), None, 24.0, 10.5, false, |s| {
                    let b = s.client.ext.metronome.bpm - 1.0;
                    s.proto.set_metronome_bpm(&mut s.client, b);
                }))
                .child(skinned_button("bpm/+1", theme, &s.assets, ButtonLook::Tool, None, Some("+1"), None, 24.0, 10.5, false, |s| {
                    let b = s.client.ext.metronome.bpm + 1.0;
                    s.proto.set_metronome_bpm(&mut s.client, b);
                }))
                .child(skinned_button("bpm/+10", theme, &s.assets, ButtonLook::Tool, None, Some("+10"), None, 24.0, 10.5, false, |s| {
                    let b = s.client.ext.metronome.bpm + 10.0;
                    s.proto.set_metronome_bpm(&mut s.client, b);
                })),
        )
        .child(skinned_button("bpm/open-metro", theme, &s.assets, ButtonLook::Edged, Some("ui-metronome"), Some("Metronome Settings…"), None, 26.0, 11.0, false, |s| {
            s.bpm_popover_open = false;
            s.metronome_modal_open = true;
        }));

    let x = (s.viewport[0] - 360.0).max(16.0);
    let y = (s.viewport[1] - 156.0).max(40.0);
    el().key("bpm-pop/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.bpm_popover_open = false)
        .child(card.absolute(x, y))
}

/// Theme Flyout (`themeFlyout.ts`): Zoom selector + 4×2 visual theme tiles + Layout density selector.
pub fn build_theme_flyout_overlay(s: &AppState, theme: &Theme) -> El {
    let make_tile = |tinfo: &'static crate::theme::ThemeInfo| {
        let active = s.client.theme == tinfo.id;
        let tid = tinfo.id;
        let thumb_rel = format!("images/themes/thumbnails/{tid}.jpg");
        let mut preview = el().w(122.0).h(58.0).fill(argb(tinfo.tokens.bg_primary));
        if let Some(px) = s.assets.image_sized(&thumb_rel, 144.0, 1.5) {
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

    let density_chip = |label: &'static str, mode: DensityMode, wire: &'static str| {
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
            10.5,
            false,
            move |s| {
                s.client.density = mode;
                s.proto.set_app_setting(&mut s.client, "ui.density", json!(wire));
            },
        )
    };

    let zoom_chip = |label: &'static str, z: f32| {
        let active = (s.client.zoom - z).abs() < 0.02;
        skinned_button(
            &format!("flyout/zoom/{label}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.proto.set_ui_zoom(&mut s.client, z);
            },
        )
    };

    let show_app_ui = s.client.ext.environment.native_editor && !s.client.ext.environment.native_editor_only;
    let is_native = s.client.ext.setting_bool("ui.nativeEditor", true);

    let card_w = 540.0_f32.min((s.viewport[0] - 24.0).max(320.0));
    let mut card = col()
        .key("theme-flyout/card")
        .w(card_w)
        .padding(14.0)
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
                .gap(6.0)
                .child(text("THEME").font(theme.ui_font(10.0, 700.0).tracking(1.0)).color(theme.modal_text_secondary()))
                .child(spacer())
                .child(text("LAYOUT").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(density_chip("Auto", DensityMode::Auto, "auto"))
                .child(density_chip("Full", DensityMode::Full, "full"))
                .child(density_chip("Compact", DensityMode::Compact, "compact")),
        )
        .child(grid)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(4.0)
                .child(text("ZOOM").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(zoom_chip("75%", 0.75))
                .child(zoom_chip("90%", 0.90))
                .child(zoom_chip("100%", 1.0))
                .child(zoom_chip("110%", 1.10))
                .child(zoom_chip("125%", 1.25))
                .child(zoom_chip("150%", 1.50))
                .child(zoom_chip("175%", 1.75))
                .child(zoom_chip("200%", 2.0)),
        );

    if show_app_ui {
        card = card.child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .pt(4.0)
                .child(text("APP UI").font(theme.ui_font(9.0, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(skinned_button(
                    "flyout/ui-std",
                    theme,
                    &s.assets,
                    if !is_native { ButtonLook::Active } else { ButtonLook::Edged },
                    None,
                    Some("Standard (WebView)"),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.theme_flyout_open = false;
                        s.proto.set_app_setting(&mut s.client, "ui.nativeEditor", json!(false));
                    },
                ))
                .child(skinned_button(
                    "flyout/ui-native",
                    theme,
                    &s.assets,
                    if is_native { ButtonLook::Active } else { ButtonLook::Edged },
                    None,
                    Some("Native (Nano)"),
                    None,
                    24.0,
                    10.5,
                    false,
                    |s| {
                        s.proto.set_app_setting(&mut s.client, "ui.nativeEditor", json!(true));
                    },
                )),
        );
    }

    let x = (s.viewport[0] - 556.0).max(12.0);
    let y = (s.viewport[1] - if show_app_ui { 348.0 } else { 310.0 }).max(40.0);

    el().key("theme-flyout/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.theme_flyout_open = false)
        .child(card.absolute(x, y))
}

/// Demo Audio Clip + Favourite Riffs + Render WAV popover (`demoAudio.ts`).
pub fn build_demo_clip_menu_overlay(s: &AppState, theme: &Theme) -> El {
    let mut list = col().w_full().gap(2.0);
    for clip in &s.client.demo_clips {
        let active = s.client.active_demo_clip_id == clip.id;
        let cid = clip.id.clone();
        list = list.child(
            row()
                .key(format!("demo-menu/clip/{}", clip.id))
                .w_full()
                .h(28.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
                .hover_fill(set_alpha(theme.text(), 0.07))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.client.active_demo_clip_id = cid.clone();
                    s.proto.set_app_setting(&mut s.client, "demoAudio.selectedId", json!(cid));
                    s.demo_clip_menu_open = false;
                    if s.client.demo_playing {
                        s.proto.send("stopDemoAudio", json!({}));
                        s.proto.play_demo_source(&mut s.client);
                    }
                })
                .child(text(clip.name.as_str()).font(theme.ui_font(11.0, if active { 700.0 } else { 500.0 })).color(if active { theme.accent() } else { theme.modal_text() })),
        );
    }
    let fav_riffs: Vec<_> = s.client.ext.riffs.riffs.iter().filter(|r| r.favorite && !r.take_id.is_empty()).collect();
    if !fav_riffs.is_empty() {
        list = list.child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()));
        for r in fav_riffs {
            let sel_id = format!("riff:{}", r.take_id);
            let active = s.client.active_demo_clip_id == sel_id;
            list = list.child(
                row()
                    .key(format!("demo-menu/riff/{}", r.id))
                    .w_full()
                    .h(28.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
                    .hover_fill(set_alpha(theme.text(), 0.07))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut AppState| {
                        s.client.active_demo_clip_id = sel_id.clone();
                        s.proto.set_app_setting(&mut s.client, "demoAudio.selectedId", json!(sel_id));
                        s.demo_clip_menu_open = false;
                        if s.client.demo_playing {
                            s.proto.send("stopDemoAudio", json!({}));
                            s.proto.play_demo_source(&mut s.client);
                        }
                    })
                    .child(text(format!("★ {}", r.title)).font(theme.ui_font(11.0, if active { 700.0 } else { 500.0 })).color(if active { theme.accent() } else { theme.modal_text() })),
            );
        }
    }

    let mut sr_row = row().w_full().gap(4.0).center_y().wrap();
    for (sr, lbl) in [(0, "Auto"), (44100, "44.1k"), (48000, "48k"), (88200, "88.2k"), (96000, "96k"), (176400, "176.4k"), (192000, "192k")] {
        let active = s.client.demo_render_sample_rate == sr;
        sr_row = sr_row.child(skinned_button(
            &format!("demo-menu/sr/{sr}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(lbl),
            None,
            22.0,
            9.5,
            false,
            move |s| {
                s.client.demo_render_sample_rate = sr;
                s.proto.set_app_setting(&mut s.client, "demoAudio.renderSampleRate", json!(sr));
            },
        ));
    }

    let card = col()
        .key("demo-menu/card")
        .w(280.0)
        .padding(10.0)
        .gap(8.0)
        .radius(10.0)
        .fill(theme.modal_bg())
        .border(1.0, theme.modal_border())
        .shadow(10.0, 28.0, argb(0x88000000))
        .on_press(|_: &mut AppState| {})
        .child(text("DEMO AUDIO CLIPS").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
        .child(col().w_full().max_h(220.0).scroll(ScrollSpec::default()).child(list))
        .child(el().w_full().h(1.0).fill(theme.modal_border()))
        .child(text("RENDER SAMPLE RATE").font(theme.ui_font(9.0, 700.0).tracking(0.7)).color(theme.modal_text_muted()))
        .child(sr_row)
        .child(skinned_button(
            "demo-menu/render",
            theme,
            &s.assets,
            ButtonLook::Primary,
            None,
            Some("Render WAV…"),
            None,
            26.0,
            10.5,
            false,
            |s| {
                s.proto.render_demo_audio(&s.client);
                s.demo_clip_menu_open = false;
            },
        ));

    el().key("demo-menu/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_press(|s: &mut AppState| s.demo_clip_menu_open = false)
        .child(card.absolute(110.0, (s.viewport[1] - 340.0).max(40.0)))
}

/// Compact Options sheet.
pub fn build_options_sheet_overlay(s: &AppState, theme: &Theme) -> El {
    let card = col()
        .key("options/card")
        .w(360.0)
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
                .child(skinned_button("options/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(26.0), 26.0, 13.0, false, |s| s.options_sheet_open = false)),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button("opt/undo", theme, &s.assets, ButtonLook::Edged, Some("ui-undo"), Some("Undo"), None, 28.0, 11.0, s.client.chain_history.undo_stack.is_empty(), |s| s.undo_chain()))
                .child(skinned_button("opt/redo", theme, &s.assets, ButtonLook::Edged, Some("ui-redo"), Some("Redo"), None, 28.0, 11.0, s.client.chain_history.redo_stack.is_empty(), |s| s.redo_chain()))
                .child(skinned_button("opt/ab", theme, &s.assets, if s.client.chain_history.active_slot_b { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(if s.client.chain_history.active_slot_b { "Slot B" } else { "Slot A" }), None, 28.0, 11.0, false, |s| s.toggle_ab())),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button("opt/tuner", theme, &s.assets, ButtonLook::Edged, Some("ui-tuner"), Some("Tuner"), None, 28.0, 11.0, false, |s| {
                    s.options_sheet_open = false;
                    s.tuner_modal_open = true;
                    s.proto.tuner_action("start", json!({}));
                }))
                .child(skinned_button("opt/midi", theme, &s.assets, ButtonLook::Edged, None, Some("MIDI"), None, 28.0, 11.0, false, |s| {
                    s.options_sheet_open = false;
                    s.midi_modal_open = true;
                }))
                // Gated as the full footer's Loop button: the feature on and the host able to loop.
                .child(if s.client.ext.feature_enabled("looper") && s.client.ext.looper.available {
                    skinned_button("opt/looper", theme, &s.assets, if s.looper_strip_open { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-loop"), Some("Looper"), None, 28.0, 11.0, false, |s| {
                        s.options_sheet_open = false;
                        s.looper_strip_open = !s.looper_strip_open;
                        if s.looper_strip_open {
                            s.proto.send("setLooper", json!({ "enabled": true }));
                            s.proto.send("getLooperState", json!({}));
                        }
                    })
                } else {
                    el()
                }),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(skinned_button("opt/metro", theme, &s.assets, ButtonLook::Edged, Some("ui-metronome"), Some("Metronome"), None, 28.0, 11.0, false, |s| {
                    s.options_sheet_open = false;
                    s.metronome_modal_open = true;
                }))
                .child(skinned_button("opt/render", theme, &s.assets, ButtonLook::Edged, None, Some("Render WAV…"), None, 28.0, 11.0, false, |s| {
                    s.options_sheet_open = false;
                    s.proto.render_demo_audio(&s.client);
                })),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(skinned_button("opt/theme", theme, &s.assets, ButtonLook::Primary, Some("ui-theme"), Some(&format!("Theme: {}", theme.label())), None, 30.0, 11.5, false, |s| {
                    s.options_sheet_open = false;
                    s.theme_flyout_open = true;
                }))
                .child(skinned_button("opt/wrap", theme, &s.assets, if s.chain_wrap { ButtonLook::Active } else { ButtonLook::Edged }, Some("ui-wrap"), Some("Wrap"), None, 30.0, 11.5, false, |s| s.chain_wrap = !s.chain_wrap)),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(text("LAYOUT").font(theme.ui_font(9.5, 700.0).tracking(0.8)).color(theme.modal_text_muted()))
                .child(spacer())
                .child(skinned_button("opt/d-auto", theme, &s.assets, if s.client.density == DensityMode::Auto { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Auto"), None, 26.0, 11.0, false, |s| {
                    s.client.density = DensityMode::Auto;
                    s.proto.set_app_setting(&mut s.client, "ui.density", json!("auto"));
                }))
                .child(skinned_button("opt/d-full", theme, &s.assets, if s.client.density == DensityMode::Full { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Full"), None, 26.0, 11.0, false, |s| {
                    s.client.density = DensityMode::Full;
                    s.proto.set_app_setting(&mut s.client, "ui.density", json!("full"));
                }))
                .child(skinned_button("opt/d-cmp", theme, &s.assets, if s.client.density == DensityMode::Compact { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Compact"), None, 26.0, 11.0, false, |s| {
                    s.client.density = DensityMode::Compact;
                    s.proto.set_app_setting(&mut s.client, "ui.density", json!("compact"));
                })),
        );

    let x = (s.viewport[0] - 376.0).max(12.0);
    let y = (s.viewport[1] - 270.0).max(40.0);

    el().key("options/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x44000000))
        .on_press(|s: &mut AppState| s.options_sheet_open = false)
        .child(card.absolute(x, y))
}

/// WebView Preset Library Popover (`preset-library-popover.html`):
/// Presets / Multi-Rig tabs, left Folder Tree (`Recents`, `Favourites`, `All Presets`, nested folders),
/// Search + All/User/Factory, 5-star ratings, `+ Mixer`, Details modal trigger.
pub fn build_preset_chooser_overlay(s: &AppState, theme: &Theme) -> El {
    let query = s.preset_search.text.to_lowercase();
    let folder = s.preset_chooser_folder.as_str();

    fn find_folder_recursive<'a>(
        folders: &'a [crate::model_ext::PresetFolder],
        id: &str,
    ) -> Option<&'a crate::model_ext::PresetFolder> {
        for f in folders {
            if f.id == id {
                return Some(f);
            }
            if let Some(child) = find_folder_recursive(&f.children, id) {
                return Some(child);
            }
        }
        None
    }

    let folder_preset_set: Option<std::collections::HashSet<String>> = if folder == "__recents__" {
        Some(s.client.ext.preset_recents.iter().cloned().collect())
    } else if folder == "__favorites__" {
        Some(s.client.favorite_preset_ids.iter().cloned().collect())
    } else if !folder.is_empty() {
        find_folder_recursive(&s.client.ext.preset_folders, folder).map(|f| {
            let mut set = std::collections::HashSet::new();
            f.collect_all_preset_ids(&mut set);
            set
        })
    } else {
        None
    };

    // The source filter is the shared presets.sourceFilter setting (WebView, Your Presets, Nano Q);
    // Favourites is this chooser's own. Factory presets are hidden when the packs feature is off.
    let factory_on = s.client.ext.feature_enabled("factoryPresetPacks");
    let effective = s.effective_preset_filter(s.preset_filter);
    let filtered: Vec<_> = s
        .client
        .preset_list
        .iter()
        .filter(|p| s.client.preset_passes_source(p) || effective == PresetFilter::Favorites && (factory_on || p.source != "factory"))
        .filter(|p| {
            if let Some(set) = &folder_preset_set {
                if !set.contains(p.id.as_str()) {
                    return false;
                }
            }
            match effective {
                PresetFilter::All => true,
                PresetFilter::Favorites => s.client.favorite_preset_ids.contains(&p.id),
                PresetFilter::Factory => p.source == "factory",
                PresetFilter::User => p.source != "factory",
            }
        })
        .filter(|p| {
            query.is_empty()
                || p.name.to_lowercase().contains(&query)
                || p.category.to_lowercase().contains(&query)
                || p.description.to_lowercase().contains(&query)
                || p.tags.iter().any(|t| t.to_lowercase().contains(&query))
        })
        .collect();

    let chip = |label: &'static str, f: PresetFilter| {
        let active = effective == f;
        skinned_button(
            &format!("pc/f/{label}"),
            theme,
            &s.assets,
            if active { ButtonLook::Active } else { ButtonLook::Edged },
            None,
            Some(label),
            None,
            24.0,
            10.5,
            false,
            move |s| {
                s.preset_filter = s.choose_preset_filter(f);
                s.preset_chooser_page = 0;
            },
        )
    };

    // Left folder tree sidebar (recursive with nested subfolders & total counts)
    let mut folder_tree = col().w(176.0).gap(3.0);
    let make_folder_row = |id: String, name: String, count: usize, depth: usize| {
        let active = s.preset_chooser_folder == id;
        let id_click = id.clone();
        row()
            .key(format!("pc/fld/{id}"))
            .w_full()
            .h(25.0)
            .pl(8.0 + (depth as f32) * 12.0)
            .pr(8.0)
            .gap(6.0)
            .center_y()
            .radius(5.0)
            .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
            .border(1.0, if active { set_alpha(theme.accent(), 0.45) } else { Color::TRANSPARENT })
            .hover_fill(set_alpha(theme.modal_text(), 0.06))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut AppState| {
                s.preset_chooser_folder = id_click.clone();
                s.preset_chooser_page = 0;
            })
            .child(
                text(name)
                    .font(theme.ui_font(11.0, if active { 600.0 } else { 500.0 }))
                    .color(if active { theme.accent() } else { theme.modal_text() })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(text(format!("{count}")).font(theme.ui_font(9.5, 600.0)).color(theme.modal_text_muted()))
    };

    folder_tree = folder_tree
        .child(make_folder_row("".into(), "All Presets".into(), s.client.preset_list.len(), 0))
        .child(make_folder_row("__recents__".into(), "Recents".into(), s.client.ext.preset_recents.len(), 0))
        .child(make_folder_row("__favorites__".into(), "Favourites".into(), s.client.favorite_preset_ids.len(), 0));

    fn append_folder_tree_rows(
        folders: &[crate::model_ext::PresetFolder],
        depth: usize,
        out: &mut Vec<(String, String, usize, usize)>,
    ) {
        let mut sorted: Vec<&crate::model_ext::PresetFolder> = folders.iter().collect();
        sorted.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        for f in sorted {
            out.push((f.id.clone(), f.name.clone(), f.total_preset_count(), depth));
            append_folder_tree_rows(&f.children, depth + 1, out);
        }
    }

    if !s.client.ext.preset_folders.is_empty() {
        folder_tree = folder_tree.child(el().w_full().h(1.0).my(3.0).fill(theme.modal_border()));
        let mut flat = Vec::new();
        append_folder_tree_rows(&s.client.ext.preset_folders, 0, &mut flat);
        for (fid, fname, fcount, fdepth) in flat {
            folder_tree = folder_tree.child(make_folder_row(fid, fname, fcount, fdepth));
        }
    }

    // New folder mini row
    let new_folder_bar = row()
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
                .border(1.0, theme.modal_border())
                .child(
                    text_input(&s.preset_new_folder_name, theme.ui_font(10.5, 400.0))
                        .label("New folder name")
                        .placeholder("New folder…", theme.modal_text_muted())
                        .color(theme.modal_text())
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut AppState| &mut s.preset_new_folder_name)
                        .on_submit(|s: &mut AppState, _tx| {
                            let name = s.preset_new_folder_name.text.trim().to_string();
                            if !name.is_empty() {
                                s.proto.create_preset_folder(&name, "");
                                s.preset_new_folder_name = rune::TextEdit::new("");
                            }
                        }),
                ),
        )
        .child(skinned_button("pc/add-fld", theme, &s.assets, ButtonLook::Tool, Some("ui-plus"), None, Some(24.0), 24.0, 11.0, s.preset_new_folder_name.text.trim().is_empty(), |s| {
            let name = s.preset_new_folder_name.text.trim().to_string();
            if !name.is_empty() {
                s.proto.create_preset_folder(&name, "");
                s.preset_new_folder_name = rune::TextEdit::new("");
            }
        }));

    let body = if s.preset_chooser_tab == 1 {
        // Multi-Rig Composite Presets tab
        let mut mr_list = col().w_full().gap(6.0);
        if s.client.ext.mixer.active_preset_ids.len() >= 2 {
            mr_list = mr_list.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .pb(4.0)
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(0.0)
                            .h(28.0)
                            .px(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(theme.input())
                            .border(1.0, theme.modal_border())
                            .child(
                                text_input(&s.multi_rig_save_name, theme.ui_font(11.5, 500.0))
                                    .placeholder("Multi-Rig mix name…", theme.modal_text_muted())
                                    .color(theme.modal_text())
                                    .grow(1.0)
                                    .on_edit(|s: &mut AppState| &mut s.multi_rig_save_name),
                            ),
                    )
                    .child(skinned_button("pc/mr-save", theme, &s.assets, ButtonLook::Primary, Some("ui-save"), Some("Save Current Mix"), None, 28.0, 10.5, s.multi_rig_save_name.text.trim().is_empty(), |s| {
                        let name = s.multi_rig_save_name.text.trim().to_string();
                        if !name.is_empty() {
                            s.proto.save_composite_preset(&name, "");
                            s.client.set_toast(format!("Saved Multi-Rig mix '{name}'"));
                        }
                    })),
            );
        }
        for (cid, cname) in &s.client.ext.mixer.composite_presets {
            let cid1 = cid.clone();
            let cid2 = cid.clone();
            mr_list = mr_list.child(
                row()
                    .key(format!("pc/mr/{cid}"))
                    .w_full()
                    .h(36.0)
                    .px(10.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(theme.modal_bg_raised())
                    .border(1.0, theme.modal_border())
                    .child(text(cname.as_str()).font(theme.ui_font(12.0, 600.0)).color(theme.modal_text()).grow(1.0))
                    .child(skinned_button(&format!("pc/mr-load/{cid}"), theme, &s.assets, ButtonLook::Primary, None, Some("Load"), None, 24.0, 10.5, false, move |s| {
                        s.preset_chooser_open = false;
                        s.request_preset_action(PendingPresetAction::LoadComposite(cid1.clone()));
                    }))
                    .child(skinned_button(&format!("pc/mr-del/{cid}"), theme, &s.assets, ButtonLook::Tool, Some("ui-trash"), None, Some(24.0), 24.0, 11.0, false, move |s| {
                        s.proto.send("removeCompositePreset", json!({ "id": cid2 }));
                    })),
            );
        }
        if s.client.ext.mixer.composite_presets.is_empty() {
            mr_list = mr_list.child(
                el().w_full().py(32.0).center().child(
                    text("No saved Multi-Rig mixes yet. Click '+ Mix' on any preset to layer rigs together.")
                        .font(theme.ui_font(11.5, 500.0))
                        .color(theme.modal_text_muted()),
                ),
            );
        }
        col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(mr_list)
    } else {
        const PC_PAGE_SIZE: usize = 40;
        let total_pages = (filtered.len() + PC_PAGE_SIZE - 1) / PC_PAGE_SIZE;
        let page = if total_pages == 0 { 0 } else { s.preset_chooser_page.min(total_pages - 1) };
        let start_i = page * PC_PAGE_SIZE;

        let mut list = col().w_full().gap(2.0);
        for p in filtered.iter().skip(start_i).take(PC_PAGE_SIZE) {
            let active = p.id == s.client.active_preset_id;
            let fav = s.client.favorite_preset_ids.contains(&p.id);
            let rating = s.client.ext.preset_ratings.get(&p.id).copied().unwrap_or(0);
            let pid_load = p.id.clone();
            let pid_fav = p.id.clone();
            let pid_mix = p.id.clone();
            let pid_det = p.id.clone();

            let mut stars = row().center_y().gap(1.0);
            for st in 1..=5 {
                let pid_r = p.id.clone();
                let filled = st <= rating;
                stars = stars.child(
                    el().key(format!("pc/st/{}/{st}", p.id))
                        .size(13.0, 16.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            let new_r = if rating == st { 0 } else { st };
                            s.proto.set_preset_rating(&mut s.client, &pid_r, new_r);
                        })
                        .child(
                            text(if filled { "★" } else { "☆" })
                                .font(theme.ui_font(10.5, 600.0))
                                .color(if filled { theme.warning() } else { set_alpha(theme.modal_text_muted(), 0.45) }),
                        ),
                );
            }

            let row_el = row()
                .key(format!("pc/row/{}", p.id))
                .role("button")
                .focusable(true)
                .w_full()
                .h(34.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(if active { theme.accent_tint() } else { Color::TRANSPARENT })
                .border(1.0, if active { set_alpha(theme.accent(), 0.5) } else { Color::TRANSPARENT })
                .hover_fill(if active { theme.accent_tint() } else { set_alpha(theme.modal_text(), 0.06) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut AppState| {
                    s.preset_chooser_open = false;
                    s.request_preset_action(PendingPresetAction::LoadPreset(pid_load.clone()));
                })
                .child(
                    el().size(18.0, 18.0)
                        .center()
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut AppState| {
                            s.proto.set_preset_favorite(&mut s.client, &pid_fav, !fav);
                        })
                        .child(icon_el(
                            &s.assets,
                            if fav { "ui-heart-filled" } else { "ui-heart" },
                            11.5,
                            if fav { theme.preset_favorite() } else { theme.modal_text_muted() },
                        )),
                )
                .child(
                    text(p.name.as_str())
                        .font(theme.ui_font(11.5, if active { 600.0 } else { 500.0 }))
                        .color(if active { theme.accent() } else { theme.modal_text() })
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(stars)
                .child(
                    el().px(5.0)
                        .py(2.0)
                        .radius(4.0)
                        .fill(set_alpha(theme.modal_text(), 0.07))
                        .child(
                            text(if p.source == "factory" { "Factory" } else { "User" })
                                .font(theme.ui_font(8.5, 600.0))
                                .color(theme.modal_text_secondary()),
                        ),
                )
                .child(if s.client.ext.feature_enabled("multiRig") {
                    skinned_button(&format!("pc/mix/{}", p.id), theme, &s.assets, ButtonLook::Tool, None, Some("+Mix"), None, 20.0, 9.0, false, move |s| {
                        s.proto.add_active_preset_to_mixer(&pid_mix);
                        s.preset_chooser_open = false;
                    })
                } else {
                    el()
                })
                .child(skinned_button(&format!("pc/det/{}", p.id), theme, &s.assets, ButtonLook::Tool, Some("ui-more"), None, Some(20.0), 20.0, 10.0, false, move |s| {
                    s.preset_chooser_open = false;
                    s.open_preset_details(&pid_det);
                }));
            list = list.child(row_el);
        }
        if total_pages > 1 {
            list = list.child(
                row()
                    .w_full()
                    .pt(6.0)
                    .justify_center()
                    .center_y()
                    .gap(8.0)
                    .child(skinned_button("pc/prev-p", theme, &s.assets, ButtonLook::Edged, Some("ui-prev"), Some("Prev"), None, 22.0, 10.0, page == 0, |s| {
                        s.preset_chooser_page = s.preset_chooser_page.saturating_sub(1);
                    }))
                    .child(text(format!("Page {} / {}", page + 1, total_pages)).font(theme.ui_font(10.5, 600.0)).color(theme.modal_text_secondary()))
                    .child(skinned_button("pc/next-p", theme, &s.assets, ButtonLook::Edged, Some("ui-next"), Some("Next"), None, 22.0, 10.0, page + 1 >= total_pages, |s| {
                        s.preset_chooser_page += 1;
                    })),
            );
        }
        if filtered.is_empty() {
            list = list.child(
                el().w_full().py(24.0).center().child(
                    text("No matching presets").font(theme.ui_font(12.0, 500.0)).color(theme.modal_text_muted()),
                ),
            );
        }

        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .child(
                col()
                    .w(172.0)
                    .h_full()
                    .min_h(0.0)
                    .gap(6.0)
                    .child(col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(folder_tree))
                    .child(new_folder_bar),
            )
            .child(el().w(1.0).h_full().fill(theme.modal_border()))
            .child(col().grow(1.0).min_w(0.0).h_full().min_h(0.0).scroll(ScrollSpec::default()).child(list))
    };

    let search_box = row()
        .w_full()
        .h(30.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(theme.input())
        .border(1.0, theme.modal_border())
        .child(icon_el(&s.assets, "ui-search", 12.5, theme.modal_text_muted()))
        .child(
            text_input(&s.preset_search, theme.ui_font(11.5, 400.0))
                .label("Search presets")
                .placeholder("Search presets…", theme.modal_text_muted())
                .color(theme.modal_text())
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut AppState| &mut s.preset_search),
        );

    let card_w = (s.viewport[0] - 80.0).clamp(560.0, 720.0);
    let card = col()
        .key("preset-chooser/card")
        .w(card_w)
        .h((s.viewport[1] - 110.0).clamp(360.0, 560.0))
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
                .gap(8.0)
                .child(skinned_button("pc/tab-p", theme, &s.assets, if s.preset_chooser_tab == 0 { ButtonLook::Active } else { ButtonLook::Edged }, None, Some(&format!("Presets ({})", filtered.len())), None, 26.0, 11.0, false, |s| s.preset_chooser_tab = 0))
                .child(skinned_button("pc/tab-mr", theme, &s.assets, if s.preset_chooser_tab == 1 { ButtonLook::Active } else { ButtonLook::Edged }, None, Some("Multi-Rig"), None, 26.0, 11.0, false, |s| s.preset_chooser_tab = 1))
                .child(spacer())
                .child(skinned_button("pc/close", theme, &s.assets, ButtonLook::Tool, Some("ui-close"), None, Some(24.0), 24.0, 12.5, false, |s| s.preset_chooser_open = false)),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(search_box.grow(1.0).min_w(0.0))
                .child(chip("All", PresetFilter::All))
                .child(chip("User", PresetFilter::User))
                .child(if factory_on { chip("Factory", PresetFilter::Factory) } else { el() }),
        )
        .child(body);

    let x = ((s.viewport[0] - card_w) * 0.5).max(12.0);
    el().key("preset-chooser/backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(argb(0x55000000))
        .on_press(|s: &mut AppState| s.preset_chooser_open = false)
        .child(card.absolute(x, 56.0))
}
